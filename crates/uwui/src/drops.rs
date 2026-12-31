//! Drops of what a program gave, each in a catch of its own: one that panics as it goes keeps no other from
//! going, and never meets a second panic, at which the process would end (`docs/rules/crashes.md`).

use std::any::Any;
use std::mem;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

/// What went, and what of it panicked.
#[derive(Default)]
pub(crate) struct Drops {
    panicked: usize,
    /// What the first one threw.
    first: Option<Box<dyn Any + Send>>,
}

impl Drops {
    /// Drops `value`, which holds one thing of the program's at most.
    pub(crate) fn let_go<T>(&mut self, value: T) {
        if !mem::needs_drop::<T>() {
            return;
        }
        // Nothing is read after a panic but that it came.
        if let Err(thrown) = catch_unwind(AssertUnwindSafe(|| drop(value))) {
            self.panicked += 1;
            if self.first.is_none() {
                self.first = Some(thrown);
            } else {
                // What was thrown is the program's too, and may panic as it goes: it never does.
                mem::forget(thrown);
            }
        }
    }

    /// Drops each of `values`.
    pub(crate) fn let_each_go<T>(&mut self, values: impl IntoIterator<Item = T>) {
        for value in values {
            self.let_go(value);
        }
    }

    /// How many panicked, which goes no further.
    pub(crate) fn contained(self) -> usize {
        self.panicked
    }

    /// Goes on with the first panic, if there was one, now that all went.
    pub(crate) fn rethrow(mut self) {
        if let Some(first) = self.first.take() {
            resume_unwind(first);
        }
    }
}

impl Drop for Drops {
    fn drop(&mut self) {
        mem::forget(self.first.take());
    }
}
