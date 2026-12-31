//! What the stand-in host owes its guest, and the call in progress.

use uwui_types::time::Instant;

use super::interface::Image;
use crate::cases::Choice;
use crate::door::Submission;
use crate::guest::Target;

/// A call of the guest's own API.
pub(super) type Told<G> = Box<dyn FnOnce(&mut G) + Send>;

/// A call owed to the guest.
pub(super) enum Todo<G> {
    Release,
    Lend,
    Open(Target, Told<G>),
    Prepare(Target),
    Ask(Target),
    Tell(Target, Told<G>),
    Press(Target, Instant, Box<dyn FnOnce(&mut G) -> Choice + Send>),
    Close(Target),
}

/// The call in progress.
#[derive(Debug)]
pub(super) struct Busy {
    pub(super) what: Doing,
    pub(super) since: Instant,
}

#[derive(Debug)]
pub(super) enum Doing {
    Release,
    Lend,
    Open(Target),
    Prepare(Target),
    Ask(Target),
    Tell(Target),
    Press(Target, Instant),
    Close(Target),
    Draw(Target, Drawing),
}

/// A draw in progress.
#[derive(Debug)]
pub(super) struct Drawing {
    pub(super) image: Image,
    pub(super) shows_at: Instant,
    /// The door's last number before it.
    pub(super) before: Submission,
}

impl<G> Todo<G> {
    pub(super) fn target(&self) -> Option<Target> {
        match self {
            Self::Release | Self::Lend => None,
            Self::Open(target, _)
            | Self::Prepare(target)
            | Self::Ask(target)
            | Self::Tell(target, _)
            | Self::Press(target, ..)
            | Self::Close(target) => Some(*target),
        }
    }
}

impl Doing {
    pub(super) fn target(&self) -> Option<Target> {
        match self {
            Self::Release | Self::Lend => None,
            Self::Open(target)
            | Self::Prepare(target)
            | Self::Ask(target)
            | Self::Tell(target)
            | Self::Press(target, _)
            | Self::Close(target)
            | Self::Draw(target, _) => Some(*target),
        }
    }
}
