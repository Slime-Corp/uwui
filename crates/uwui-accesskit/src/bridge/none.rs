//! No screen reader reads a window on this system yet: macOS, Android and the web.

use accesskit::TreeUpdate;
use uwui::Rect;

use crate::asked::Kept;

/// Nothing.
#[derive(Default)]
pub(super) struct Served {}

impl Served {
    pub(super) fn opens(&self, _window: Option<isize>, _kept: &Kept) {}

    pub(super) fn update(&self, _kept: &Kept, _update: TreeUpdate) {}

    pub(super) fn focus(&self, _kept: &Kept, _focused: bool) {}

    pub(super) fn place(&self, _kept: &Kept, _place: Rect) {}

    pub(super) fn object(&self, _kept: &Kept, _wparam: usize, _lparam: isize) -> Option<isize> {
        None
    }

    pub(super) fn closes(&self, _kept: &Kept) {}
}
