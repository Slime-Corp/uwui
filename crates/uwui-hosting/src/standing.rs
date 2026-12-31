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
/// The host tells it each layout that is drawn, then each that shows. It judges what grants alone:
/// refusing works at once.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    /// The layout of the last image drawn, which the guest answers a press from.
    drawn: Option<Layout>,
    /// The layout on the screen, and since when.
    shown: Option<(Layout, Instant)>,
}

impl Standing {
    /// An image of `layout` was drawn, and will show.
    pub fn drew(&mut self, layout: Layout) {
        self.drawn = Some(layout);
    }

    /// An image of `layout` shows, `at` that time. One of the layout that showed before starts nothing
    /// again.
    pub fn showed(&mut self, layout: Layout, at: Instant) {
        if self.shown.is_none_or(|(shown, _)| shown != layout) {
            self.shown = Some((layout, at));
        }
    }

    /// Nothing shows any more: the interface closed, or its device was lost.
    pub fn hid(&mut self) {
        *self = Self::default();
    }

    /// Whether a press that began at `began`, a button or a key going down, may grant something as it
    /// ends now: the layout on the screen is the one that the guest answers from, and had stood
    /// [`GRANT_DELAY`] when the press began.
    #[must_use]
    pub fn grants(&self, began: Instant) -> bool {
        self.shown
            .is_some_and(|(shown, since)| self.drawn == Some(shown) && began >= since + GRANT_DELAY)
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
        assert!(!standing.grants(at(10_000)));
        standing.drew(Layout(1));
        assert!(!standing.grants(at(10_000)), "drawn, but not shown yet");
        standing.showed(Layout(1), at(100));
        assert!(!standing.grants(at(599)));
        assert!(standing.grants(at(600)));
        // The same layout drawn again, for a color that changed, starts nothing again.
        standing.drew(Layout(1));
        standing.showed(Layout(1), at(590));
        assert!(standing.grants(at(600)));
    }

    #[test]
    fn a_layout_that_moves_starts_the_delay_again_from_the_moment_it_is_drawn() {
        let mut standing = Standing::default();
        standing.drew(Layout(1));
        standing.showed(Layout(1), at(0));
        assert!(standing.grants(at(1000)));
        standing.drew(Layout(2));
        assert!(
            !standing.grants(at(1000)),
            "what shows is no more what the guest answers from"
        );
        standing.showed(Layout(2), at(1016));
        assert!(!standing.grants(at(1000)));
        assert!(standing.grants(at(1516)));
        standing.hid();
        assert!(!standing.grants(at(5000)));
    }
}
