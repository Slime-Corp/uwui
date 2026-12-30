//! The platform layer and `uwui-accesskit` joined, neither of which knows the other: the layer tells
//! a window's screen readers what the platform does through the bridge that this gives it, and they
//! are told where the window lies in the layer's terms.

use std::rc::Rc;
use std::task::Waker;

use uwui::Rect;
use uwui::window::Margins;
use uwui_accesskit::{Asked, Bridge, Reads, ScreenReaders, WindowNode};
use uwui_windowing::{Drawn, ReaderBridge, ReaderSpace};

use crate::pacing::Pacing;

/// What the layer tells the platform's news of the window that `readers` serves to.
pub(crate) fn bridge(readers: &ScreenReaders) -> Rc<dyn ReaderBridge> {
    Rc::new(Joined(readers.bridge()))
}

/// Tells `pacing`, a window's, what screen readers `asked` of the window: whether one reads it, and
/// that a frame is asked from outside, but by one that goes, which asks nothing.
pub(crate) fn pace(pacing: &mut Pacing, asked: &Asked) {
    if let Some(reads) = asked.reads() {
        pacing.read(reads == Reads::Tree);
    }
    if asked.reads() == Some(Reads::Tree) || asked.acts() {
        pacing.asked_from_outside();
    }
}

/// What screen readers are told of a window titled `title`, whose images are drawn at `drawn` and
/// whose points they count as `space` says: its box leaves out the `margins` of its frame, in
/// logical pixels.
pub(crate) fn window_node(
    title: &str,
    drawn: Drawn,
    margins: Margins,
    space: ReaderSpace,
) -> WindowNode {
    let [width, height] = drawn.pixels.map(f64::from);
    let pixels = |margin: u32| f64::from(margin) * drawn.scale;
    let start = [pixels(margins.left), pixels(margins.top)];
    let end = [
        width - pixels(margins.right),
        height - pixels(margins.bottom),
    ];
    let mut node = WindowNode::new(title, start, end);
    (node.scale, node.corner) = (space.scale, space.corner);
    node
}

struct Joined(Rc<Bridge>);

impl ReaderBridge for Joined {
    fn opens(&self, window: Option<isize>, waker: Waker) {
        self.0.opens(window, waker);
    }

    fn focus(&self, focused: bool) {
        self.0.focus(focused);
    }

    fn place(&self, at: [i32; 2], size: [u32; 2]) {
        let [x, y] = at.map(|side| side as f32);
        let [width, height] = size.map(|side| side as f32);
        self.0.place(Rect::new(x, y, width, height));
    }

    fn object(&self, wparam: usize, lparam: isize) -> Option<isize> {
        self.0.object(wparam, lparam)
    }

    fn asked(&self) -> bool {
        self.0.asked()
    }

    fn reads(&self) -> bool {
        self.0.reads()
    }

    fn closes(&self) {
        self.0.closes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What screen readers are told lies in the window that the person sees: neither the shadow
    /// around it, which its image holds, nor a pixel of another scale.
    #[test]
    fn a_windows_box_leaves_its_frames_margins_out_at_its_scale() {
        let drawn = Drawn {
            pixels: [1260, 945],
            scale: 1.5,
        };
        let margins = Margins {
            top: 20,
            bottom: 40,
            left: 30,
            right: 30,
        };
        let node = window_node("one", drawn, margins, ReaderSpace::PIXELS);
        assert_eq!((node.start, node.end), ([45.0, 30.0], [1215.0, 885.0]));
    }
}
