//! The calls that the host makes, and what the guest answers.

use std::fmt;

use uwui_types::time::Instant;

use crate::device::{GpuHalf, Lacking, LentGpu, Needs};
use crate::door::{Door, Refusal, Submission};
use crate::image::{Format, ImageNeeds, LentImage};

/// Which interface on one screen, by a number that the host chooses. It gives a closed one's to no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetId(pub u32);

/// An interface on one screen, and the GPU half that draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Target {
    /// Which one.
    pub id: TargetId,
    /// What draws it.
    pub gpu: GpuHalf,
}

/// When a target is to be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "a time, or one of the two ends of time"
)]
pub enum Next {
    /// For the next image that the screen can show.
    Now,
    /// For the first image that shows at this time or after it.
    At(Instant),
    /// Not before another call.
    Never,
}

/// How much of its effects, shadows or glows, a target is drawn with. What each level leaves out is the
/// guest's; the interface stays whole and readable at each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "the guest must draw at every level that a host may ask"
)]
pub enum Effects {
    /// None.
    None,
    /// Those that cost little.
    Fewer,
    /// All.
    #[default]
    Full,
}

/// What a target is drawn into, and for when.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The image.
    pub image: LentImage,
    /// When it will show, on the host's clock.
    pub shows_at: Instant,
    /// With how many effects.
    pub effects: Effects,
}

/// A number that changes when an interactive box of the target moves, comes, goes, is enabled or not, or
/// when a root or a layer comes over it or leaves it: what a press may land on is no more the same.
///
/// It changes with the interface, before any frame shows it. The host has it with each frame drawn, and,
/// from uwui's own API, with the answer to each press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout(pub u64);

/// What a draw did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::exhaustive_enums, reason = "an image is drawn, or it is not")]
pub enum Answer {
    /// The image is whole once `submission` is reached. The host shows it then, and the one before until
    /// then.
    Drawn {
        /// The last submission that draws into it.
        submission: Submission,
        /// What it shows of the interface's boxes.
        layout: Layout,
    },
    /// Nothing changed since the last frame of the same set: the image was not touched, and the one
    /// before stays. Never for the first frame of a set, nor for the first since the device was lent.
    Unchanged,
}

/// How far a target is prepared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::exhaustive_enums, reason = "a target is ready, or it is not")]
pub enum Prepared {
    /// A piece is done: call again.
    More,
    /// The target can be drawn.
    Ready,
}

/// What failed on the GPU. The host [releases](Guest::release) the GPU half, then lends it again: the
/// interfaces keep their state, which holds nothing of the GPU's. After [`Lacking`](Self::Lacking),
/// which would come back, it closes them all. A second [refusal](Self::is_refusal) in a row, no frame
/// drawn between, closes the interface that it was for. One in [`lend`](Guest::lend) was for every
/// interface open.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// The device is lost.
    DeviceLost,
    /// Memory lacks, the GPU's or the processor's.
    OutOfMemory,
    /// The device lent lacks what the guest requires.
    Lacking(Lacking),
    /// The driver took nothing of a frame said drawn: what [`check_answer`] finds.
    NotSubmitted,
    /// The door refused a submission, for a reason that no other fault names.
    Refused(Refusal),
    /// The driver refused something else, in words for the log.
    Driver(String),
}

impl Fault {
    /// Whether the GPU refused something, or the guest gave it nothing, which counts towards closing the
    /// interface. A lost device does not, nor the door that the host closed on the guest.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        !matches!(self, Self::DeviceLost | Self::Refused(Refusal::Closed))
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceLost => write!(f, "the GPU's device is lost"),
            Self::OutOfMemory => write!(f, "memory lacks to draw the interface"),
            Self::Lacking(lacking) => lacking.fmt(f),
            Self::NotSubmitted => {
                write!(f, "a frame was said drawn, and nothing of it was submitted")
            }
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Driver(what) => write!(f, "the GPU's driver refused: {what}"),
        }
    }
}

impl std::error::Error for Fault {}

impl From<Refusal> for Fault {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::DeviceLost => Self::DeviceLost,
            Refusal::OutOfMemory => Self::OutOfMemory,
            _ => Self::Refused(refusal),
        }
    }
}

impl From<Lacking> for Fault {
    fn from(lacking: Lacking) -> Self {
        Self::Lacking(lacking)
    }
}

/// uwui, as a compositor hosts it. The host calls, the guest answers.
///
/// **The guest is passive.** It has no thread and no clock, never waits, submits only within a call, and
/// reads no file but in [`prepare`](Self::prepare). The same calls run on a task of the host's or inline,
/// always from the thread that made the guest.
///
/// **What the interfaces are,** how one opens, its events, its questions and its meaning are no part of
/// this contract: the host has them from uwui's own API, on the type that implements this trait.
///
/// **After each call, those of uwui's API included, the host asks [`next`](Self::next) again** for the
/// targets that it may have changed.
///
/// **A call that panics** is caught by the host around that call alone. It then calls
/// [`close`](Self::close) for the target concerned, [`release`](Self::release), and lends again; the
/// other targets keep their state.
///
/// **What a call that drops something waits for.** `release`, `close`, and the first `draw` into a new
/// set of images come once the last submission of what they drop is [reached](Door::reached): the guest
/// drops it there and then, and keeps nothing to drop at a call that may never come.
///
/// **The guest is dropped once released:** what it holds on the device goes before the handles do.
///
/// Nothing here is `unsafe`, though the numbers that cross are handles, which safe code could make up. A
/// real guest and a real host are each made by an `unsafe` function, whose promise covers every later
/// call: what it gives is called by a side that keeps this contract, and by nothing else.
pub trait Guest {
    /// What the guest asks of the device, before there is a guest.
    fn needs() -> Needs
    where
        Self: Sized;

    /// What the guest asks of an image of `format`.
    fn image_needs(format: Format) -> ImageNeeds
    where
        Self: Sized;

    /// Takes the device, for the targets of `half`. Each target is prepared again before it is drawn.
    ///
    /// # Errors
    ///
    /// A [`Fault`]: the host releases `half` all the same.
    fn lend(&mut self, half: GpuHalf, gpu: LentGpu) -> Result<(), Fault>;

    /// Makes a piece of what the target's first frames need, its fonts read, its atlases and its
    /// pipelines, so that no frame waits for them. It may submit.
    ///
    /// # Errors
    ///
    /// A [`Fault`].
    fn prepare(&mut self, target: Target) -> Result<Prepared, Fault>;

    /// When to draw the target.
    ///
    /// The host draws without being asked where it alone knows that a frame is owed: for a new set of
    /// images, and after a fault in a call for the target or in [`lend`](Self::lend), once the device is
    /// lent again.
    fn next(&mut self, target: Target) -> Next;

    /// Draws the target into the image of `frame`, and submits it.
    ///
    /// # Errors
    ///
    /// A [`Fault`]: the image holds nothing to show.
    fn draw(&mut self, target: Target, frame: &Frame) -> Result<Answer, Fault>;

    /// Drops the interface, and what the GPU half holds for it alone. A target that the guest does not
    /// know, whose opening panicked, is nothing to drop.
    ///
    /// Returns how many of its parts panicked as they were dropped, the rest being dropped all the same.
    fn close(&mut self, target: Target) -> usize;

    /// Drops all that `half` holds on the device, without waiting. The interfaces keep their state.
    fn release(&mut self, half: GpuHalf);
}

/// What a host makes of a draw's answer: a frame said drawn whose submission the door never took is a
/// fault, whatever the guest said.
///
/// `before` is the last number of `door` before the call.
///
/// # Errors
///
/// The guest's own fault, or [`Fault::NotSubmitted`].
pub fn check_answer(
    before: Submission,
    door: &dyn Door,
    answer: Result<Answer, Fault>,
) -> Result<Answer, Fault> {
    match answer {
        Ok(Answer::Drawn { submission, .. })
            if submission <= before || submission > door.last() =>
        {
            Err(Fault::NotSubmitted)
        }
        answer => answer,
    }
}
