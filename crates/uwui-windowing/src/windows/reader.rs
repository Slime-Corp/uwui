//! A window's screen readers on Windows, whose bridge the host gives ([`crate::ReaderBridge`]).
//!
//! - A client asks for the window's object by `WM_GETOBJECT`, at any time: within the layer's own
//!   calls of Win32, within a loop that is not the layer's, before the host drew a frame. The bridge
//!   answers alone, and turns the host by the message that every wake posts, never from within that
//!   one, which the client waits on.
//! - The bridge opens before the window shows, and closes before the window is destroyed.
//! - It may send messages to the window: it is taken out of its cell before each call.

use std::rc::Rc;
use std::task::Waker;

use super::window::Window;
use crate::ReaderBridge;
use crate::readers::Readers;

impl Window {
    /// The window is made, and has not shown: screen readers may read it from now on through
    /// `bridge`; `waker` turns the loop as one asks something.
    pub(super) fn reader_opens(&self, bridge: &Option<Rc<dyn ReaderBridge>>, waker: Waker) {
        let readers = Readers::opened(bridge.clone(), Some(self.hwnd() as isize), waker);
        *self.readers.borrow_mut() = Some(Rc::new(readers));
    }

    /// The window is about to be destroyed, or another whose end gives it the keyboard: no screen
    /// reader hears anything more of it.
    pub(super) fn reader_closes(&self) {
        let readers = self.readers.borrow_mut().take();
        // Told now, though a call under way below may hold them still.
        if let Some(readers) = readers {
            readers.closes();
        }
    }

    fn opened_readers(&self) -> Option<Rc<Readers>> {
        self.readers.borrow().clone()
    }

    /// Whether screen readers asked something that the host has not taken yet.
    pub(super) fn readers_asked(&self) -> bool {
        self.opened_readers().is_some_and(|readers| readers.asked())
    }

    /// The answer to `WM_GETOBJECT`; none where it asks for what Windows answers.
    pub(super) fn reader_object(&self, wparam: usize, lparam: isize) -> Option<isize> {
        self.opened_readers()?.object(wparam, lparam)
    }

    /// The window has the keyboard, or lost it, to a loop of Windows' own among others.
    pub(super) fn reader_focus(&self, focused: bool) {
        if let Some(readers) = self.opened_readers() {
            readers.focus(focused);
        }
    }
}
