//! What a person chose, awaited.

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use crate::FileDialogError;

/// The files that were chosen, none where the person chose nothing.
pub(crate) type Chosen = Result<Option<Vec<PathBuf>>, FileDialogError>;

/// What the person chose, once they did: a future for a task of the program's, on any executor.
///
/// It gives none where they closed the window without choosing. The window is asked for from the call that gave this, whether or
/// not it is awaited yet; one [over](crate::FileDialog::over) a window of the program's, once the host has named that one. Dropped, it gives up the answer, and leaves the window to the person.
#[derive(Debug)]
#[must_use = "what the person chose is lost"]
pub struct Answer<T> {
    slot: Arc<Mutex<Slot>>,
    take: fn(Vec<PathBuf>) -> Option<T>,
}

#[derive(Debug, Default)]
struct Slot {
    chosen: Option<Chosen>,
    waker: Option<Waker>,
}

/// Gives an [`Answer`] what it awaits, as it is dropped: until it is told, the error that it was made with.
#[derive(Debug)]
pub(crate) struct Promise {
    slot: Arc<Mutex<Slot>>,
    chosen: Option<Chosen>,
}

/// An answer of which `take` keeps what was asked, and what gives it, which says `unless` if nothing else is told.
pub(crate) fn promise<T>(
    unless: FileDialogError,
    take: fn(Vec<PathBuf>) -> Option<T>,
) -> (Promise, Answer<T>) {
    let slot = Arc::new(Mutex::new(Slot::default()));
    let promise = Promise {
        slot: Arc::clone(&slot),
        chosen: Some(Err(unless)),
    };
    (promise, Answer { slot, take })
}

impl Promise {
    /// Sets what is given as this is dropped.
    pub(crate) fn tell(&mut self, chosen: Chosen) {
        self.chosen = Some(chosen);
    }
}

impl Drop for Promise {
    fn drop(&mut self) {
        let mut slot = lock(&self.slot);
        slot.chosen = self.chosen.take();
        let waker = slot.waker.take();
        drop(slot);
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Future for Answer<T> {
    /// What was chosen, or none where the person closed the window.
    type Output = Result<Option<T>, FileDialogError>;

    /// # Panics
    ///
    /// Once it gave the answer, as any future may.
    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut slot = lock(&self.slot);
        let Some(chosen) = slot.chosen.take() else {
            assert!(
                Arc::strong_count(&self.slot) > 1,
                "an answer awaited again once given"
            );
            slot.waker = Some(context.waker().clone());
            return Poll::Pending;
        };
        drop(slot);
        Poll::Ready(match chosen {
            Ok(Some(files)) => match (self.take)(files) {
                Some(files) => Ok(Some(files)),
                None => Err(FileDialogError::Unreadable),
            },
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        })
    }
}

/// A thread that panicked holding one leaves values that are whole.
fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_promise_dropped_wakes_who_waits_with_what_was_told_last() {
        let (mut promise, answer) =
            promise(FileDialogError::Unavailable, |files| Some(files.len()));
        promise.tell(Err(FileDialogError::Gone));
        promise.tell(Ok(Some(vec!["/a".into()])));
        let mut answer = std::pin::pin!(answer);
        let mut context = Context::from_waker(Waker::noop());
        assert!(answer.as_mut().poll(&mut context).is_pending());
        drop(promise);
        let given = answer.as_mut().poll(&mut context);
        assert!(matches!(given, Poll::Ready(Ok(Some(1)))), "{given:?}");
    }

    /// As in the thread that shows Windows' window.
    #[test]
    fn a_thread_that_panics_leaves_nobody_waiting() {
        let (promise, answer) = promise(FileDialogError::Gone, Some);
        let ended = std::thread::spawn(move || {
            let _promise = promise;
            // Unwinds without the message that a panic writes.
            std::panic::resume_unwind(Box::new(()));
        })
        .join();
        assert!(ended.is_err());
        let mut context = Context::from_waker(Waker::noop());
        let given = std::pin::pin!(answer).poll(&mut context);
        assert!(
            matches!(given, Poll::Ready(Err(FileDialogError::Gone))),
            "{given:?}"
        );
    }
}
