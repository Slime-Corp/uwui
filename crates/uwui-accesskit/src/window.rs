//! What screen readers read of one window, and ask of it: the host's side.
//!
//! An update is made only while one reads: after a frame of the interface, which alone lays its
//! elements out, once one asks for the tree, or once the window's own node changed.

use std::rc::Rc;

use accesskit::{Affine, Node, Rect, Role, TreeUpdate, Vec2};
use uwui::host::TargetId;
use uwui::time::Instant;
use uwui::tree::Ui;

use crate::asked::{Asked, Reads};
use crate::bridge::Bridge;
use crate::tree::ScreenReaderTree;

/// What screen readers read of one window, and ask of it: the part of the interface that one
/// target shows, below the window's own node.
///
/// It holds a reader of the interface's meaning ([`Ui::add_meaning_reader`]) while a screen reader
/// reads the window, so that the interface keeps no changes for it otherwise. A host that gives
/// another interface leaves the window's reader in the one it left, which keeps it until that
/// interface goes: an interface holds at most 64.
#[derive(Debug)]
pub struct ScreenReaders {
    /// What the platform's screen readers speak to.
    bridge: Rc<Bridge>,
    /// The tree of the target that the window shows.
    tree: ScreenReaderTree,
    /// Whether one reads the window, as the host last told it.
    reads: bool,
    /// Whether the interface had a frame for the window: before its first, nothing is laid out.
    framed: bool,
    /// Whether an update is due whatever the window's node says: a frame ran, or the tree was
    /// asked, since the last one.
    due: bool,
    /// The window's node, as the last update left it.
    told: Option<WindowNode>,
}

/// What the window's node, the root of its tree, says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct WindowNode {
    /// The window's title.
    pub title: String,
    /// The top left corner of the window's box in its image's pixels, the margins of a frame that
    /// uwui draws left out. In `f64`, as `end`: AT-SPI's whole pixels are cut from the box once
    /// scaled, where an `f32` would lose a pixel at more sizes.
    pub start: [f64; 2],
    /// The bottom right corner of that box.
    pub end: [f64; 2],
    /// What a pixel of the image measures as the system's screen readers count: 1 where they count
    /// pixels.
    pub scale: f64,
    /// Where the corner that they count from lies in the image, as they count: the image's own
    /// corner by default.
    pub corner: [f64; 2],
}

impl WindowNode {
    /// A window titled `title`, which lies from `start` to `end` of its image, whose pixels screen
    /// readers count from its corner.
    pub fn new(title: impl Into<String>, start: [f64; 2], end: [f64; 2]) -> Self {
        Self {
            title: title.into(),
            start,
            end,
            scale: 1.0,
            corner: [0.0; 2],
        }
    }

    fn node(&self) -> Node {
        let mut node = Node::new(Role::Window);
        node.set_label(self.title.as_str());
        let ([x0, y0], [x1, y1]) = (self.start, self.end);
        node.set_bounds(Rect::new(x0, y0, x1, y1));
        let [x, y] = self.corner;
        let space = Affine::translate(-Vec2::new(x, y)) * Affine::scale(self.scale);
        if space != Affine::IDENTITY {
            node.set_transform(space);
        }
        node
    }
}

impl ScreenReaders {
    /// No screen reader reads yet the window that shows `target`.
    pub fn new(target: TargetId) -> Self {
        Self {
            bridge: Rc::new(Bridge::new()),
            tree: ScreenReaderTree::new(target),
            reads: false,
            framed: false,
            due: false,
            told: None,
        }
    }

    /// What the layer that holds the window tells the platform's news to.
    pub fn bridge(&self) -> Rc<Bridge> {
        Rc::clone(&self.bridge)
    }

    /// What screen readers asked since the last call, if anything: at each turn of the host, which
    /// gives it back to [`told`](Self::told), then, after the person's own input, to
    /// [`act`](Self::act).
    pub fn take(&self) -> Option<Asked> {
        self.bridge.take()
    }

    /// Whether a screen reader reads the window from now on, whose whole tree it waits for, or none
    /// does any more, as `asked` says. `ui` is the interface, where the host has one.
    pub fn told(&mut self, ui: Option<&mut Ui>, asked: &Asked) {
        match asked.reads {
            Some(Reads::Tree) => {
                self.reads = true;
                self.due = true;
                self.tree.tree_requested();
            }
            Some(Reads::Gone) => {
                self.reads = false;
                self.tree.deactivated(ui);
            }
            None => {}
        }
    }

    /// Does what `asked` holds in `ui`, through the interface's calls, as the person's own act at
    /// `now`, the time of the host's clock, which the interface's moves to ([`Ui::set_now`]): what
    /// waits half a second for the person counts to it, at rest too.
    ///
    /// What names an element that the window's target does not draw, or no element, or asks what
    /// the element does not take now, is left out: a screen reader may ask on a tree older than the
    /// window's last, whose element has moved since to another window.
    pub fn act(&self, ui: &mut Ui, asked: &Asked, now: Instant) {
        for request in &asked.actions {
            self.tree.act(ui, request, now);
        }
    }

    /// A frame of the interface ran for the window.
    pub fn framed(&mut self) {
        self.framed = true;
        self.due = true;
    }

    /// Whether a screen reader reads the window and its interface was laid out: what
    /// [`tell`](Self::tell) needs to give anything.
    pub fn ready(&self) -> bool {
        self.reads && self.framed
    }

    /// Gives those that read the window what changed in what `ui`, the interface, means since the
    /// last call, the window's node saying `window` now: nothing where none reads, or where nothing
    /// may have changed. After the turn's frames, which lay the interface out. Without an
    /// interface, the window is given alone.
    ///
    /// # Panics
    ///
    /// On Windows, should what `ui` tells make no tree, as a child never given: a fault of uwui's
    /// own. On Linux, it is told as an error, and no screen reader reads the program any more.
    pub fn tell(&mut self, ui: Option<&mut Ui>, window: WindowNode) {
        if let Some(update) = self.update(ui, window) {
            self.bridge.update(update);
        }
    }

    /// The window closes: nothing more is told of it, and `ui`, the interface, keeps no change for
    /// it.
    pub fn closes(&mut self, ui: Option<&mut Ui>) {
        self.reads = false;
        self.tree.deactivated(ui);
    }

    /// The update that [`tell`](Self::tell) gives. It must reach the adapter
    /// ([`ScreenReaderTree::update`]).
    fn update(&mut self, ui: Option<&mut Ui>, window: WindowNode) -> Option<TreeUpdate> {
        let changed = self.told.as_ref() != Some(&window);
        if !self.ready() || !(self.due || changed) {
            return None;
        }
        self.due = false;
        let update = self.tree.update(ui, changed, || window.node())?;
        self.told = Some(window);
        Some(update)
    }
}

#[cfg(test)]
mod tests {
    use uwui::host::TargetSize;
    use uwui::text::Fonts;
    use uwui::tree::{Element, ElementId, RootSettings};

    use super::*;

    /// An interface whose window holds one button, laid out by no frame yet, and its root.
    fn interface() -> (Ui, ElementId) {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([400, 300], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        ui.build(root, 0, |children| {
            children.add("go", Element::button("Go"), |_| {});
        });
        (ui, root)
    }

    fn window(title: &str) -> WindowNode {
        WindowNode::new(title, [0.0, 0.0], [400.0, 300.0])
    }

    /// What a turn takes as a screen reader begins to read, or goes.
    fn asked(reads: Reads) -> Asked {
        Asked {
            reads: Some(reads),
            actions: Vec::new(),
        }
    }

    /// The names that `update` gives.
    fn names(update: &TreeUpdate) -> Vec<&str> {
        let nodes = update.nodes.iter();
        nodes.filter_map(|(_, node)| node.label()).collect()
    }

    #[test]
    fn a_window_asked_before_its_first_frame_is_told_whole_after_it() {
        let (mut ui, _) = interface();
        let mut readers = ScreenReaders::new(TargetId::MAIN);
        // No one reads it: nothing is told, whatever is drawn.
        readers.framed();
        assert_eq!(readers.update(Some(&mut ui), window("one")), None);

        let mut readers = ScreenReaders::new(TargetId::MAIN);
        readers.told(Some(&mut ui), &asked(Reads::Tree));
        assert_eq!(readers.update(Some(&mut ui), window("one")), None);
        ui.frame(TargetId::MAIN);
        readers.framed();
        let whole = readers
            .update(Some(&mut ui), window("one"))
            .expect("the tree");
        assert!(whole.tree.is_some());
        assert_eq!(names(&whole), ["one", "Go"]);
        // Nothing ran since.
        assert_eq!(readers.update(Some(&mut ui), window("one")), None);
        // Asked again by another reader, at rest: whole again, without a frame.
        readers.told(Some(&mut ui), &asked(Reads::Tree));
        let again = readers
            .update(Some(&mut ui), window("one"))
            .expect("the tree");
        assert_eq!(names(&again), ["one", "Go"]);
    }

    #[test]
    fn a_window_whose_title_box_or_scale_changes_at_rest_is_told_again() {
        let (mut ui, _) = interface();
        let mut readers = ScreenReaders::new(TargetId::MAIN);
        readers.told(Some(&mut ui), &asked(Reads::Tree));
        ui.frame(TargetId::MAIN);
        readers.framed();
        assert!(readers.update(Some(&mut ui), window("one")).is_some());
        let mut now = window("two");
        let renamed = readers
            .update(Some(&mut ui), now.clone())
            .expect("its title");
        assert!(renamed.tree.is_none());
        assert_eq!(names(&renamed), ["two"]);
        assert_eq!(renamed.nodes[0].1.transform(), None, "pixels of the image");
        (now.start, now.end) = ([24.0, 24.0], [376.0, 276.0]);
        let moved = readers.update(Some(&mut ui), now.clone()).expect("its box");
        let shown = Rect::new(24.0, 24.0, 376.0, 276.0);
        assert_eq!(moved.nodes[0].1.bounds(), Some(shown));
        now.scale = 0.5;
        now.corner = [12.0, 10.0];
        let scaled = readers
            .update(Some(&mut ui), now.clone())
            .expect("its scale");
        let space = scaled.nodes[0].1.transform().expect("a transform");
        let corner = *space * accesskit::Point::new(24.0, 24.0);
        assert_eq!((corner.x, corner.y), (0.0, 2.0));
        assert_eq!(readers.update(Some(&mut ui), now), None);
    }

    /// A window 836 logical pixels wide at a scale of 1.2, its frame's margins of 22 around it: AT-SPI
    /// gives whole pixels, cut from the box scaled. Other scales still lose one (docs/debt.md).
    #[test]
    fn a_windows_box_is_not_rounded_to_an_f32() {
        let margin = 22.0 * 1.2;
        let mut window = WindowNode::new("one", [margin; 2], [1056.0 - margin; 2]);
        window.scale = 1.0 / 1.2;
        let node = window.node();
        let bounds = node.bounds().expect("a box");
        let scaled = node
            .transform()
            .expect("a scale")
            .transform_rect_bbox(bounds);
        assert_eq!(scaled.width() as i32, 836);
    }

    /// The interface holds 64 readers of its meaning at once: a window that closes, or that no one
    /// reads any more, leaves its own.
    #[test]
    fn what_reads_no_more_is_let_go_of_the_interface() {
        let (mut ui, _) = interface();
        ui.frame(TargetId::MAIN);
        for each in 0..200 {
            let mut readers = ScreenReaders::new(TargetId::MAIN);
            readers.framed();
            readers.told(Some(&mut ui), &asked(Reads::Tree));
            assert!(
                readers.update(Some(&mut ui), window("one")).is_some(),
                "the interface holds no more reader after {each}"
            );
            if each % 2 == 0 {
                readers.told(Some(&mut ui), &asked(Reads::Gone));
            } else {
                readers.closes(Some(&mut ui));
            }
            readers.framed();
            assert_eq!(readers.update(Some(&mut ui), window("two")), None);
        }
    }
}
