//! The channel that keeps the last value alone.

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::task::{Context, Poll};

use super::receiving::{
    Closed, Receiving, Sent, cloned_by, handled, received, sent_by, share_is_spent,
};
use crate::action::Origin;

/// A channel from any thread to a task of the interface's, which keeps the last value sent alone: one sent
/// before the task read the one before takes its place. For a state whose last alone counts, how far a
/// download went, the results of a search. For what must not miss any, see [`channel`](super::channel());
/// for a number that an element draws at each frame, a [`LiveValue`](crate::live::LiveValue).
pub fn latest<T>() -> (LatestSender<T>, LatestReceiver<T>) {
    let shared = Arc::new(Shared {
        value: Mutex::new(None),
        receiving: Receiving::new(),
        closed: AtomicBool::new(false),
    });
    let sender = LatestSender {
        shared: Arc::clone(&shared),
        by: sent_by(Origin::Program),
    };
    (sender, LatestReceiver { shared })
}

struct Shared<T> {
    /// Held for as long as it takes to put a value in, or to take it out.
    value: Mutex<Option<Sent<T>>>,
    receiving: Receiving,
    /// Whether the receiver is gone.
    closed: AtomicBool,
}

/// Sends values to the task that holds the [`LatestReceiver`], from any thread. Its clones send to the same,
/// and a value carries who caused it, as a [`Sender`](super::Sender)'s message does.
pub struct LatestSender<T> {
    shared: Arc<Shared<T>>,
    /// Who made it, or cloned it.
    by: Origin,
}

impl<T> LatestSender<T> {
    /// Sends `value`, which takes the place of the one before where that was not read yet. It never waits
    /// for the receiver.
    ///
    /// # Errors
    ///
    /// The value, once the receiver is gone.
    pub fn send(&self, value: T) -> Result<(), Closed<T>> {
        if self.shared.closed.load(Ordering::SeqCst) {
            return Err(Closed(value));
        }
        let before = {
            let held = &self.shared.value;
            let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
            held.replace((sent_by(self.by), value))
        };
        // It is the program's to end, once nothing is held.
        drop(before);
        self.shared.receiving.notify();
        Ok(())
    }
}

impl<T> Clone for LatestSender<T> {
    fn clone(&self) -> Self {
        self.shared.receiving.add_sender();
        Self {
            shared: Arc::clone(&self.shared),
            by: cloned_by(self.by),
        }
    }
}

impl<T> Drop for LatestSender<T> {
    fn drop(&mut self) {
        self.shared.receiving.remove_sender();
    }
}

impl<T> fmt::Debug for LatestSender<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LatestSender")
            .finish_non_exhaustive()
    }
}

/// Receives, in a task of the interface's, the last value that its [`LatestSender`]s sent. Dropped, their
/// sends fail. One task receives at a time, as from a [`Receiver`](super::Receiver).
pub struct LatestReceiver<T> {
    shared: Arc<Shared<T>>,
}

impl<T> fmt::Debug for LatestReceiver<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LatestReceiver")
            .finish_non_exhaustive()
    }
}

impl<T> LatestReceiver<T> {
    /// Waits for a value sent since the last one read, and gives the last; none once every sender is gone
    /// and the last value was read. The task takes the value's cause, as with a
    /// [`Receiver`](super::Receiver::recv).
    pub fn recv(&self) -> LatestRecv<'_, T> {
        LatestRecv { receiver: self }
    }

    /// Has `handle` take each value as [`recv`](Self::recv) gives it, under its own cause, as
    /// [`Receiver::each`](super::Receiver::each) does.
    pub async fn each(&self, mut handle: impl FnMut(T)) {
        while let Some(sent) = poll_fn(|context| self.poll(context)).await {
            handled(sent, &mut handle);
        }
    }

    fn poll(&self, context: &Context<'_>) -> Poll<Option<Sent<T>>> {
        if share_is_spent(context.waker()) {
            return Poll::Pending;
        }
        if let Some(read) = self.read() {
            return Poll::Ready(read);
        }
        self.shared.receiving.wait(context.waker());
        self.read().map_or(Poll::Pending, Poll::Ready)
    }

    /// What waits: a value, or the end; none where a value may still come, or where a sender puts one in
    /// now, which tells it then.
    fn read(&self) -> Option<Option<Sent<T>>> {
        // Before the value: the last sender may send, then go, between the two.
        let ends = !self.shared.receiving.has_senders();
        let value = match self.shared.value.try_lock() {
            Ok(mut held) => held.take(),
            Err(TryLockError::Poisoned(error)) => error.into_inner().take(),
            Err(TryLockError::WouldBlock) => return None,
        };
        match value {
            Some(value) => Some(Some(value)),
            None => ends.then_some(None),
        }
    }
}

impl<T> Drop for LatestReceiver<T> {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        // A sender that holds it puts in a value that goes with the last of them: this thread waits for none.
        let left = match self.shared.value.try_lock() {
            Ok(mut held) => held.take(),
            Err(TryLockError::Poisoned(error)) => error.into_inner().take(),
            Err(TryLockError::WouldBlock) => None,
        };
        drop(left);
    }
}

/// The wait of [`LatestReceiver::recv`].
#[derive(Debug)]
#[must_use = "it receives only once it is awaited"]
pub struct LatestRecv<'a, T> {
    receiver: &'a LatestReceiver<T>,
}

impl<T> Future for LatestRecv<'_, T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<T>> {
        self.receiver.poll(context).map(received)
    }
}
