//! A window's screen readers on Windows: AccessKit's adapter, which serves UI Automation.
//!
//! - A client asks for the window's object by `WM_GETOBJECT`, at any time: within the layer's own
//!   calls of Win32, within a loop that is not the layer's, before the host drew a frame. The
//!   adapter answers alone, by its own tree until the host gives one, and the host is woken, never
//!   turned from within that message, which the client waits on.
//! - The adapter is made before the window shows, since it may not be made within `WM_GETOBJECT`,
//!   and goes before the window is destroyed: an event raised as the thread ends can abort the
//!   process (<https://github.com/AccessKit/accesskit/issues/930>).
//! - An answer made, or an event raised, may send messages to the window, whose procedure may come
//!   back here: neither is while the adapter is borrowed.
//! - UI Automation tells no client that goes: a window read once is given its updates until it
//!   closes.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

use accesskit::TreeUpdate;
use accesskit_windows::{Adapter, HWND, LPARAM, LRESULT, QueuedEvents, WPARAM};
use uwui::Rect;

use crate::asked::Kept;

/// The adapter of a window.
#[derive(Default)]
pub(super) struct Served {
    /// None before the window opens, and once it closed.
    adapter: RefCell<Option<Adapter>>,
}

impl Served {
    pub(super) fn opens(&self, window: Option<isize>, kept: &Kept) {
        let Some(window) = window else {
            tracing::warn!("a window opened without its handle: no screen reader reads it");
            return;
        };
        // The window has not the keyboard yet: Windows tells it as it does.
        let adapter = Adapter::new(HWND(window as *mut _), false, kept.clone());
        *self.adapter.borrow_mut() = Some(adapter);
    }

    pub(super) fn update(&self, kept: &Kept, update: TreeUpdate) {
        self.raise(|adapter| adapter.update_if_active(|| kept.due(update)));
    }

    pub(super) fn focus(&self, _kept: &Kept, focused: bool) {
        self.raise(|adapter| adapter.update_window_focus_state(focused));
    }

    /// Windows is asked where the window lies.
    pub(super) fn place(&self, _kept: &Kept, _place: Rect) {}

    pub(super) fn object(&self, kept: &Kept, wparam: usize, lparam: isize) -> Option<isize> {
        let object = {
            let mut adapter = self.adapter.borrow_mut();
            let adapter = adapter.as_mut()?;
            adapter.handle_wm_getobject(WPARAM(wparam), LPARAM(lparam), &mut kept.clone())?
        };
        let answer: LRESULT = object.into();
        Some(answer.0)
    }

    pub(super) fn closes(&self, _kept: &Kept) {
        let adapter = self.adapter.take();
        drop(adapter);
    }

    /// Raises the events that `change` gives, the adapter not borrowed. AccessKit panics where
    /// Windows refuses one, as some do a description that changes
    /// (<https://github.com/AccessKit/accesskit/issues/912>): the tree holds the change already, and
    /// what is lost is that it is announced, with the events after it.
    fn raise(&self, change: impl FnOnce(&mut Adapter) -> Option<QueuedEvents>) {
        static REFUSED: Once = Once::new();
        let events = self.adapter.borrow_mut().as_mut().and_then(change);
        let Some(events) = events else {
            return;
        };
        if catch_unwind(AssertUnwindSafe(|| events.raise())).is_err() {
            REFUSED.call_once(|| {
                tracing::warn!("Windows refused to announce a change to screen readers");
            });
        }
    }
}
