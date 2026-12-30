//! The bridge from a window to the system's screen readers, which the layer that holds the window
//! tells the platform's news to. One module serves each system, all with the same calls: AT-SPI on
//! Linux (`unix.rs`), UI Automation on Windows (`windows.rs`), none elsewhere yet (`none.rs`).

use std::fmt;
use std::task::Waker;

use accesskit::TreeUpdate;
use uwui::Rect;

use crate::asked::{Asked, Kept};

#[cfg(target_os = "linux")]
#[path = "unix.rs"]
mod served;
#[cfg(windows)]
#[path = "windows.rs"]
mod served;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "none.rs"]
mod served;

use served::Served;

/// What the system's screen readers read a window through ([`crate::ScreenReaders::bridge`]).
///
/// The layer that holds the window tells it what the platform does, on the window's thread. No call
/// here may be made while the layer holds a borrow that its window's procedure takes: on Windows,
/// an answer made or an event raised may send messages to the window.
///
/// On Linux, a panic of the library's that serves the readers does not end the program: the log
/// tells it, and no screen reader reads the program until it starts again. On Windows, that holds
/// for an event that the system refuses alone, which is left unsaid and told once; any other panic
/// reaches the caller.
pub struct Bridge {
    kept: Kept,
    served: Served,
}

impl fmt::Debug for Bridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bridge")
            .field("reads", &self.reads())
            .finish_non_exhaustive()
    }
}

impl Bridge {
    pub(crate) fn new() -> Self {
        Self {
            kept: Kept::default(),
            served: Served::default(),
        }
    }

    /// The window is made, and has not shown: screen readers may read it from now on, at any time;
    /// `waker` wakes the host as one asks something, from any thread. `window` is the window's
    /// handle on Windows, its `HWND`, without which none reads it there; the others need none.
    pub fn opens(&self, window: Option<isize>, waker: Waker) {
        self.kept.opens(waker);
        self.served.opens(window, &self.kept);
    }

    /// The window has the keyboard, or lost it.
    pub fn focus(&self, focused: bool) {
        self.served.focus(&self.kept, focused);
    }

    /// The window lies at `place` of the screen, in its pixels, without the frame that a window
    /// manager draws around it: on X11 alone, since no Wayland compositor tells it, and Windows is
    /// asked. What it last lay at holds between two readers.
    pub fn place(&self, place: Rect) {
        self.served.place(&self.kept, place);
    }

    /// The answer to Windows' `WM_GETOBJECT` of `wparam` and `lparam`; none where it asks for what
    /// Windows answers, and on another system.
    pub fn object(&self, wparam: usize, lparam: isize) -> Option<isize> {
        self.served.object(&self.kept, wparam, lparam)
    }

    /// Whether screen readers asked something that the host has not taken yet
    /// ([`crate::ScreenReaders::take`]).
    pub fn asked(&self) -> bool {
        self.kept.waits()
    }

    /// Whether a screen reader reads the window: its place on X11 is worth asking.
    pub fn reads(&self) -> bool {
        self.kept.reads()
    }

    /// The window is about to be destroyed, or another whose end gives it the keyboard: no screen
    /// reader hears anything more of it. Once closed, a call does nothing.
    pub fn closes(&self) {
        self.served.closes(&self.kept);
        self.kept.closes();
    }

    /// What screen readers asked since the last call, if anything was.
    pub(crate) fn take(&self) -> Option<Asked> {
        self.kept.take()
    }

    /// Gives `update` to those that read.
    pub(crate) fn update(&self, update: TreeUpdate) {
        self.served.update(&self.kept, update);
    }
}
