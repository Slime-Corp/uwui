//! What the stand-in host asks of an interface that costs too much.

use std::time::Duration;

use uwui_types::time::Instant;

use crate::guest::Effects;

/// How long a rate is kept at least, and how long an interface fits before it is asked for more again.
const KEPT: Duration = Duration::from_secs(1);
/// The least that the rate is divided to, a fourth of the screen's: the stand-in's choice, where the
/// contract sets none.
const MOST_DIVIDED: u32 = 4;

/// The effects and the rate that a target is asked for: too costly, it loses its effects first, then
/// its rate. It gets them back in the other order, once it has cost half of what it may.
#[derive(Clone, Debug)]
pub(super) struct Pace {
    /// How long the GPU may work on one image, at the screen's whole rate.
    budget: Duration,
    pub(super) effects: Effects,
    /// One image for this many of the screen's.
    pub(super) division: u32,
    /// The last change.
    since: Instant,
}

impl Pace {
    pub(super) fn new(budget: Duration) -> Self {
        Self {
            budget,
            effects: Effects::Full,
            division: 1,
            since: Instant::ZERO,
        }
    }

    /// The GPU worked `cost` on an image, known at `now`.
    pub(super) fn cost(&mut self, cost: Duration, now: Instant) {
        let before = (self.effects, self.division);
        let kept = now >= self.since + KEPT;
        if cost > self.budget * self.division {
            match self.effects {
                Effects::Full => self.effects = Effects::Fewer,
                Effects::Fewer => self.effects = Effects::None,
                Effects::None if self.division == 1 || kept => {
                    self.division = MOST_DIVIDED.min(self.division + 1);
                }
                Effects::None => {}
            }
        } else if kept {
            let fits = |division| cost * 2 <= self.budget * division;
            if self.division > 1 {
                if fits(self.division - 1) {
                    self.division -= 1;
                }
            } else if fits(1) {
                self.effects = match self.effects {
                    Effects::None => Effects::Fewer,
                    Effects::Fewer | Effects::Full => Effects::Full,
                };
            }
        }
        if (self.effects, self.division) != before {
            self.since = now;
        }
    }
}
