//! The platform layer and `uwui-accesskit` joined: the layer, which knows no interface, tells a
//! window's screen readers what the platform does through the bridge that this gives it.

use std::rc::Rc;
use std::task::Waker;

use uwui::Rect;
use uwui_accesskit::{Bridge, ScreenReaders};
use uwui_windowing::ReaderBridge;

/// What the layer tells the platform's news of the window that `readers` serves to.
pub(crate) fn bridge(readers: &ScreenReaders) -> Rc<dyn ReaderBridge> {
    Rc::new(Joined(readers.bridge()))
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
