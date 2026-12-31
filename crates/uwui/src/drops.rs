//! Drops of what a program gave, each in a catch of its own: one that panics as it goes keeps no other from
//! going, and never meets a second panic, at which the process would end (`docs/rules/crashes.md`).

use std::any::Any;
use std::mem;
use std::ops::{Deref, DerefMut};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::thread;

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

/// Things of the program's which go apart wherever the list goes, replaced, dropped or unwound past by a panic:
/// a `Vec` would meet the second panic as it still unwinds for the first. The first panic goes on once all went,
/// unless another is under way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Apart<T>(Vec<T>);

impl<T> Default for Apart<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Deref for Apart<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> DerefMut for Apart<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

impl<'a, T> IntoIterator for &'a Apart<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<T> From<Vec<T>> for Apart<T> {
    fn from(values: Vec<T>) -> Self {
        Self(values)
    }
}

impl<T> Apart<T> {
    /// Lets them go by `drops`, with others.
    pub(crate) fn let_go(mut self, drops: &mut Drops) {
        drops.let_each_go(mem::take(&mut self.0));
    }
}

impl<T> Drop for Apart<T> {
    fn drop(&mut self) {
        let mut drops = Drops::default();
        drops.let_each_go(mem::take(&mut self.0));
        if !thread::panicking() {
            drops.rethrow();
        }
    }
}

/// One thing of the program's that may be dropped anywhere, unwound past by a panic too: what it throws then
/// goes no further.
#[derive(Clone)]
pub(crate) struct Contained<T>(Option<T>);

impl<T> Contained<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Some(value))
    }
}

impl<T> Deref for Contained<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0.as_ref().expect("there until it is dropped")
    }
}

impl<T> DerefMut for Contained<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.as_mut().expect("there until it is dropped")
    }
}

impl<T> Drop for Contained<T> {
    fn drop(&mut self) {
        if thread::panicking() {
            Drops::default().let_go(self.0.take());
        }
    }
}
