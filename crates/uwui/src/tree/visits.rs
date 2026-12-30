//! How many elements each walk of the tree reached: what a frame costs beside what it changes.

/// How many elements each walk of the tree reached, in one frame ([`FrameStats::visits`]). An element
/// counts each time that a walk comes to it, one that it then leaves alone too: walking costs even
/// where nothing changed. It counts the walks that go down a tree, not the few elements above one
/// that a question climbs.
///
/// It leaves out what an event starts and no frame repeats, as the marks put on a tree whose scale
/// changes; the marks put for the readers of what the interface means, below an element that moved;
/// and a prompt of the person's own ([`Ui::person_frame`](super::Ui::person_frame)), of a few
/// elements.
///
/// [`FrameStats::visits`]: super::FrameStats::visits
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Visits {
    /// By the layout of the target's roots, layers and lists: to convert the styles that changed, to
    /// measure each element, once for each size tried, to round its box to whole pixels, and to find
    /// the lists.
    pub layout: usize,
    /// By what gives each element its place on the target, after a layout or a scroll.
    pub places: usize,
    /// By what looks for the elements to draw again, and draws them.
    pub drawing: usize,
    /// By what gathers the display list from what each element draws: those shown, and the ones
    /// hidden, but not what these hold.
    pub gathering: usize,
    /// By the searches of the element at a point, the pointer's most often, since the last frame of
    /// any target, whichever target the point was on.
    pub pointer: usize,
    /// By the searches of all that can hold the focus below a root, since the last frame of any
    /// target: at each frame while a modal root open holds nothing that has it, and as a key moves
    /// it, but not the walk through a root's panes nor the search of a submenu's first item.
    pub focus: usize,
}
