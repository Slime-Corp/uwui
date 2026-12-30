//! The window's side of its screen readers: the layer knows neither what serves them nor what they
//! read, and passes on what the platform alone tells it ([`ReaderBridge`]). The host gives each
//! window its own as it opens it ([`crate::Opening::readers`]); what screen readers ask turns the
//! loop, and the host reads it from its bridge at that turn.
//!
//! A bridge may send messages to its window on Windows: the layer holds no borrow as it calls one.

use std::rc::Rc;
use std::task::Waker;

/// What serves the system's screen readers in one window, which the layer tells what the platform
/// does, on the window's thread. On macOS, the layer calls none yet.
pub trait ReaderBridge {
    /// The window is made, and has not shown: screen readers may read it from now on. `waker` turns
    /// the loop, from any thread, as one asks something. `window` is the window's `HWND` on
    /// Windows; none elsewhere.
    fn opens(&self, window: Option<isize>, waker: Waker);

    /// The window has the keyboard, or lost it.
    fn focus(&self, focused: bool);

    /// The window, of `size`, lies at `at` on the screen, in its pixels, without the frame that a
    /// window manager draws around it: on X11 alone, once a screen reader reads the window
    /// ([`reads`](Self::reads)), then as it moves.
    fn place(&self, at: [i32; 2], size: [u32; 2]);

    /// The answer to Windows' `WM_GETOBJECT` of `wparam` and `lparam`; none where it asks for what
    /// Windows answers.
    fn object(&self, wparam: usize, lparam: isize) -> Option<isize>;

    /// Whether screen readers asked something that the host has not taken yet, which
    /// [`crate::WindowHappened::readers_asked`] tells it.
    fn asked(&self) -> bool;

    /// Whether a screen reader reads the window.
    fn reads(&self) -> bool;

    /// The window is about to be destroyed, or another whose end gives it the keyboard: no screen
    /// reader hears anything more of it. It may be told more than once.
    fn closes(&self);
}

/// How screen readers count the points of a window's image ([`crate::Layer::reader_space`]): a
/// point times `scale`, less `corner`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReaderSpace {
    /// What a pixel of the image measures.
    pub scale: f64,
    /// Where the corner that they count from lies.
    pub corner: [f64; 2],
}

impl ReaderSpace {
    /// The image's own pixels, from its corner.
    pub const PIXELS: Self = Self {
        scale: 1.0,
        corner: [0.0; 2],
    };
}

/// The bridge of an open window, if its host gave one: closed as the window goes, however it goes.
pub(crate) struct Readers(Option<Rc<dyn ReaderBridge>>);

impl Readers {
    /// Of a window that is made and has not shown.
    pub(crate) fn opened(
        bridge: Option<Rc<dyn ReaderBridge>>,
        window: Option<isize>,
        waker: Waker,
    ) -> Self {
        if let Some(bridge) = &bridge {
            bridge.opens(window, waker);
        }
        Self(bridge)
    }

    pub(crate) fn focus(&self, focused: bool) {
        if let Some(bridge) = &self.0 {
            bridge.focus(focused);
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn place(&self, at: [i32; 2], size: [u32; 2]) {
        if let Some(bridge) = &self.0 {
            bridge.place(at, size);
        }
    }

    #[cfg(windows)]
    pub(crate) fn object(&self, wparam: usize, lparam: isize) -> Option<isize> {
        self.0.as_ref()?.object(wparam, lparam)
    }

    pub(crate) fn asked(&self) -> bool {
        self.0.as_ref().is_some_and(|bridge| bridge.asked())
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn reads(&self) -> bool {
        self.0.as_ref().is_some_and(|bridge| bridge.reads())
    }

    pub(crate) fn closes(&self) {
        if let Some(bridge) = &self.0 {
            bridge.closes();
        }
    }
}

impl Drop for Readers {
    fn drop(&mut self) {
        self.closes();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A bridge that writes down what it is told.
    #[derive(Default)]
    struct Told(RefCell<Vec<String>>);

    impl ReaderBridge for Told {
        fn opens(&self, window: Option<isize>, _: Waker) {
            self.0.borrow_mut().push(format!("opens {window:?}"));
        }
        fn focus(&self, focused: bool) {
            self.0.borrow_mut().push(format!("focus {focused}"));
        }
        fn place(&self, at: [i32; 2], size: [u32; 2]) {
            self.0.borrow_mut().push(format!("place {at:?} {size:?}"));
        }
        fn object(&self, _: usize, _: isize) -> Option<isize> {
            None
        }
        fn asked(&self) -> bool {
            true
        }
        fn reads(&self) -> bool {
            true
        }
        fn closes(&self) {
            self.0.borrow_mut().push("closes".to_owned());
        }
    }

    #[test]
    fn a_bridge_opens_with_its_window_and_closes_as_it_goes() {
        let told = Rc::new(Told::default());
        let bridge: Rc<dyn ReaderBridge> = told.clone();
        let readers = Readers::opened(Some(bridge), Some(7), Waker::noop().clone());
        assert!(readers.asked());
        readers.focus(true);
        drop(readers);
        assert_eq!(*told.0.borrow(), ["opens Some(7)", "focus true", "closes"]);
    }

    #[test]
    fn a_window_whose_host_gave_no_bridge_is_asked_nothing() {
        let readers = Readers::opened(None, None, Waker::noop().clone());
        readers.focus(true);
        assert!(!readers.asked());
    }
}
