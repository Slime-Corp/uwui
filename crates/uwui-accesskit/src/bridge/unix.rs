//! A window's screen readers on Linux: AccessKit's adapter, which serves AT-SPI on D-Bus from one
//! thread of its own for the whole program, whatever the windows. That thread asks nothing where no
//! session bus answers, or while AT-SPI is off, and wakes for neither.
//!
//! Every call into the adapter goes through one door ([`Served::call`]): should AccessKit panic, its
//! locks are poisoned, and each later call would panic too. The panic is caught and told, and the
//! window's adapter let go: the program goes on, and no screen reader reads it until it starts
//! again.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use accesskit::TreeUpdate;
use accesskit_unix::Adapter;
use uwui::Rect;

use crate::asked::{Kept, lone_window};
use crate::tree::rect;

/// The adapter of a window.
#[derive(Default)]
pub(super) struct Served {
    /// None before the window opens, once it closed, and once AccessKit panicked.
    adapter: RefCell<Option<Adapter>>,
}

impl Served {
    pub(super) fn opens(&self, _window: Option<isize>, kept: &Kept) {
        let made = catch_unwind(AssertUnwindSafe(|| {
            Adapter::new(kept.clone(), kept.clone(), kept.clone())
        }));
        match made {
            Ok(adapter) => *self.adapter.borrow_mut() = Some(adapter),
            Err(_) => lost(kept),
        }
    }

    /// Calls the adapter by `call`.
    fn call(&self, kept: &Kept, call: impl FnOnce(&mut Adapter)) {
        let mut held = self.adapter.borrow_mut();
        let Some(adapter) = &mut *held else {
            return;
        };
        let called = catch_unwind(AssertUnwindSafe(|| call(adapter)));
        if called.is_err() {
            // Its end reads the tree that a panic of another window's may have poisoned.
            let adapter = held.take();
            let _ = catch_unwind(AssertUnwindSafe(|| drop(adapter)));
            lost(kept);
        }
    }

    pub(super) fn update(&self, kept: &Kept, update: TreeUpdate) {
        self.call(kept, |adapter| {
            adapter.update_if_active(|| kept.due(update));
        });
    }

    pub(super) fn focus(&self, kept: &Kept, focused: bool) {
        self.call(kept, |adapter| adapter.update_window_focus_state(focused));
    }

    pub(super) fn place(&self, kept: &Kept, place: Rect) {
        let place = rect(place);
        self.call(kept, |adapter| adapter.set_root_window_bounds(place, place));
    }

    pub(super) fn object(&self, _kept: &Kept, _wparam: usize, _lparam: isize) -> Option<isize> {
        None
    }

    /// The window's tree goes down to its own node first: the adapter that drops while it is read
    /// leaves what it holds on the bus, and in memory (<https://github.com/AccessKit/accesskit/issues/877>).
    pub(super) fn closes(&self, kept: &Kept) {
        self.call(kept, |adapter| adapter.update_if_active(lone_window));
        drop(self.adapter.take());
    }
}

/// AccessKit panicked: told once for a window, whose adapter goes, and which nothing reads now.
fn lost(kept: &Kept) {
    kept.closes();
    tracing::error!("AccessKit panicked: no screen reader reads the program until it starts again");
}
