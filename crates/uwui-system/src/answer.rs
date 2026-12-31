//! What a system answers later, awaited: what the crates beside this one build their futures on.

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// What the system answers, once it does: a future for a task of the program's, on any executor.
#[derive(Debug)]
#[must_use = "what the system answers is lost"]
pub struct Answer<T> {
    slot: Arc<Mutex<Slot<T>>>,
}

#[derive(Debug)]
struct Slot<T> {
    given: Option<T>,
    waker: Option<Waker>,
}

/// Gives an [`Answer`] what it awaits, as it is dropped: until it is told, what it was made with. So who waits always hears
/// something, though a thread that held this panicked.
#[derive(Debug)]
pub struct Promise<T> {
    slot: Arc<Mutex<Slot<T>>>,
    given: Option<T>,
}

/// An answer, and what gives it, which says `unless` if nothing else is told.
pub fn promise<T>(unless: T) -> (Promise<T>, Answer<T>) {
    let slot = Arc::new(Mutex::new(Slot {
        given: None,
        waker: None,
    }));
    let promise = Promise {
        slot: Arc::clone(&slot),
        given: Some(unless),
    };
    (promise, Answer { slot })
}

impl<T> Promise<T> {
    /// Sets what is given as this is dropped.
    pub fn tell(&mut self, given: T) {
        self.given = Some(given);
    }

    /// Gives `given` now. Who waits is not woken, but returned: for a caller that holds what a waker may look at, and wakes it
    /// after.
    #[must_use = "who waits is to be woken"]
    pub fn keep(mut self, given: T) -> Option<Waker> {
        self.tell(given);
        self.give()
    }

    fn give(&mut self) -> Option<Waker> {
        let given = self.given.take()?;
        let mut slot = lock(&self.slot);
        slot.given = Some(given);
        slot.waker.take()
    }
}

impl<T> Drop for Promise<T> {
    fn drop(&mut self) {
        if let Some(waker) = self.give() {
            waker.wake();
        }
    }
}

impl<T> Future for Answer<T> {
    type Output = T;

    /// # Panics
    ///
    /// Once it gave the answer, as any future may.
    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        let mut slot = lock(&self.slot);
        if let Some(given) = slot.given.take() {
            return Poll::Ready(given);
        }
        assert!(
            Arc::strong_count(&self.slot) > 1,
            "an answer awaited again once given"
        );
        slot.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

/// A thread that panicked holding one leaves values that are whole.
fn lock<T>(slot: &Mutex<Slot<T>>) -> MutexGuard<'_, Slot<T>> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_promise_dropped_gives_what_was_told_last() {
        let (mut promise, answer) = promise(0);
        promise.tell(1);
        promise.tell(2);
        let mut answer = std::pin::pin!(answer);
        let mut context = Context::from_waker(Waker::noop());
        assert!(answer.as_mut().poll(&mut context).is_pending());
        drop(promise);
        assert_eq!(answer.as_mut().poll(&mut context), Poll::Ready(2));
    }

    #[test]
    fn a_promise_kept_leaves_who_waits_to_be_woken() {
        let (promise, answer) = promise(0);
        let mut answer = std::pin::pin!(answer);
        let mut context = Context::from_waker(Waker::noop());
        assert!(answer.as_mut().poll(&mut context).is_pending());
        assert!(promise.keep(1).is_some());
        assert_eq!(answer.as_mut().poll(&mut context), Poll::Ready(1));
    }

    /// As in the thread that shows a window of Windows'.
    #[test]
    fn a_thread_that_panics_leaves_nobody_waiting() {
        let (promise, answer) = promise("gone");
        let ended = std::thread::spawn(move || {
            let _promise = promise;
            // Unwinds without the message that a panic writes.
            std::panic::resume_unwind(Box::new(()));
        })
        .join();
        assert!(ended.is_err());
        let mut context = Context::from_waker(Waker::noop());
        assert_eq!(
            std::pin::pin!(answer).poll(&mut context),
            Poll::Ready("gone")
        );
    }
}
