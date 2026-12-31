//! An interface on a screen, as the stand-in host keeps it: its images, and when the next is due.

use std::collections::VecDeque;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use uwui_types::time::Instant;

use super::Pace;
use super::StandInDoor;
use crate::cases::{Screen, Shown};
use crate::door::Submission;
use crate::guest::{Next, Target};
use crate::image::{Contents, ImageSet};
use crate::standing::Standing;

/// An interface on a screen.
#[derive(Debug)]
pub(super) struct Interface {
    pub(super) target: Target,
    pub(super) screen: Screen,
    pub(super) opened: bool,
    /// Whether it is prepared on the device lent.
    pub(super) ready: bool,
    pub(super) wants: Next,
    pub(super) set: ImageSet,
    /// Whether its images are to be made, or made again.
    pub(super) stale: bool,
    /// Whether there was a fault since its last frame: it is drawn again, asked or not.
    pub(super) owed: bool,
    pub(super) free: Vec<Image>,
    /// Drawn, in order, and not shown yet.
    pub(super) flying: VecDeque<Flying>,
    pub(super) showing: Option<Showing>,
    /// The images of the set before, which the guest drops in its first draw into the new one.
    pub(super) leaving: Vec<u64>,
    /// The last submission of a call about it.
    pub(super) last: Submission,
    /// The image of the screen's for which it was last drawn.
    pub(super) drawn_for: Option<Instant>,
    /// Its failures in a row, no frame shown between, each of the weight that the host gives it.
    pub(super) failed: u32,
    pub(super) pace: Pace,
    pub(super) measured: Option<Duration>,
    pub(super) standing: Standing,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Image {
    pub(super) image: u64,
    pub(super) set: ImageSet,
    pub(super) screen: Screen,
    pub(super) contents: Contents,
}

#[derive(Debug)]
pub(super) struct Flying {
    pub(super) image: Image,
    /// The door that it was submitted by, which may be closed since.
    pub(super) door: Arc<StandInDoor>,
    pub(super) after: Submission,
    pub(super) submission: Submission,
    /// What it is once it shows, at the time that its draw was told at the earliest.
    pub(super) shown: Shown,
}

#[derive(Debug)]
pub(super) struct Showing {
    pub(super) image: Image,
    pub(super) shown: Shown,
}

/// The first image of a screen's at `at` or after it.
pub(super) fn image_from(at: Instant, period: Duration) -> Instant {
    let period = period.as_nanos().max(1);
    let image = u128::from(at.as_nanos()).div_ceil(period) * period;
    Instant::from_nanos(u64::try_from(image).unwrap_or(u64::MAX))
}

/// The first image of a screen's after `at`.
pub(super) fn image_after(at: Instant, period: Duration) -> Instant {
    image_from(at + Duration::from_nanos(1), period)
}

impl Interface {
    pub(super) fn new(target: Target, screen: Screen, budget: Duration) -> Self {
        Self {
            target,
            screen,
            opened: false,
            ready: false,
            wants: Next::Never,
            set: ImageSet(0),
            stale: true,
            owed: false,
            free: Vec::new(),
            flying: VecDeque::new(),
            showing: None,
            leaving: Vec::new(),
            last: Submission::default(),
            drawn_for: None,
            failed: 0,
            pace: Pace::new(budget),
            measured: None,
            standing: Standing::default(),
        }
    }

    /// Takes all its images from it.
    pub(super) fn take_images(&mut self) -> Vec<u64> {
        let mut images = mem::take(&mut self.leaving);
        images.extend(self.free.drain(..).map(|image| image.image));
        images.extend(self.flying.drain(..).map(|flying| flying.image.image));
        images.extend(self.showing.take().map(|showing| showing.image.image));
        images
    }

    /// No image holds anything that the guest may count on.
    pub(super) fn forget_contents(&mut self) {
        let flying = self.flying.iter_mut().map(|flying| &mut flying.image);
        let showing = self.showing.iter_mut().map(|showing| &mut showing.image);
        for image in self.free.iter_mut().chain(flying).chain(showing) {
            image.contents = Contents::Undefined;
        }
    }

    /// When the next image drawn reaches the screen's loop, at `now` at the earliest.
    pub(super) fn draws_from(&self, now: Instant, door: &StandInDoor) -> Option<Instant> {
        let period = self.screen.period;
        // Drawn at one image of the screen's, it shows at the next.
        let spaced = self
            .drawn_for
            .map(|at| at + period * (self.pace.division - 1));
        let earliest = image_from(spaced.map_or(now, |at| at.max(now)), period);
        if self.stale {
            // The guest drops what it holds of the images before: the GPU is done with them first.
            return Some(earliest.max(door.done_at(self.last)?));
        }
        if self.free.is_empty() {
            return None;
        }
        match self.wants {
            _ if self.owed => Some(earliest),
            Next::Now => Some(earliest),
            Next::At(at) => {
                let before = at.saturating_duration_since(Instant::ZERO + period);
                Some(earliest.max(image_from(Instant::ZERO + before, period)))
            }
            Next::Never => None,
        }
    }

    /// When its next image shows: when it was to, or at the first of the screen's once the GPU has drawn
    /// it.
    pub(super) fn shows_from(&self) -> Option<Instant> {
        let flying = self.flying.front()?;
        let done = flying.door.done_at(flying.submission)?;
        Some(image_from(done.max(flying.shown.since), self.screen.period))
    }
}
