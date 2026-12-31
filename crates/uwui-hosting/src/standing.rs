//! Which presses may grant something.

use std::time::Duration;

use uwui_types::time::Instant;

use crate::guest::Layout;

/// How long a layout stands on the screen before a press that begins on it may grant something: longer
/// than a click or a key already on its way. uwui's own prompts wait as long,
/// `uwui::tree::PERSON_ROOT_DELAY`.
pub const GRANT_DELAY: Duration = Duration::from_millis(500);

/// How long what the person sees of a target has stood, which says whether a press may grant something.
///
/// The host tells it each layout that shows. It judges what grants alone: refusing works at once.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// The layout on the screen, and since when.
    shown: Option<(Layout, Instant)>,
}

impl Standing {
    /// An image of `layout` shows, `at` that time. One of the layout that showed before starts nothing
    /// again.
    pub fn showed(&mut self, layout: Layout, at: Instant) {
        if self.shown.is_none_or(|(shown, _)| shown != layout) {
            self.shown = Some((layout, at));
        }
    }

    /// Nothing shows any more: the interface closed, or its device was lost.
    pub fn hid(&mut self) {
        self.shown = None;
    }

    /// Whether a press that began at `began`, a button or a key going down, may grant something as it
    /// ends now: the layout on the screen had stood [`GRANT_DELAY`] when the press began, and is
    /// `answered`, the interface's own as the press reached it, before the press changed anything. A box
    /// that moved since the last image thus grants nothing, drawn or not.
    #[must_use]
    pub fn grants(&self, began: Instant, answered: Layout) -> bool {
        self.shown
            .is_some_and(|(shown, since)| shown == answered && began >= since + GRANT_DELAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Instant {
        Instant::from_nanos(millis * 1_000_000)
    }

    #[test]
    fn a_press_grants_once_its_layout_has_stood() {
        let mut standing = Standing::default();
        assert!(!standing.grants(at(10_000), Layout(1)));
        standing.showed(Layout(1), at(100));
        assert!(!standing.grants(at(599), Layout(1)));
        assert!(standing.grants(at(600), Layout(1)));
        // The same layout shown again, for a color that changed, starts nothing again.
        standing.showed(Layout(1), at(590));
        assert!(standing.grants(at(600), Layout(1)));
        standing.hid();
        assert!(!standing.grants(at(5000), Layout(1)));
    }

    #[test]
    fn a_box_that_moves_starts_the_delay_again_at_once() {
        let mut standing = Standing::default();
        standing.showed(Layout(1), at(0));
        assert!(
            !standing.grants(at(1000), Layout(2)),
            "it moved, and does not show it"
        );
        standing.showed(Layout(2), at(1016));
        assert!(!standing.grants(at(1000), Layout(2)));
        assert!(standing.grants(at(1516), Layout(2)));
    }
}
