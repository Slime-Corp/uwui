//! What both kinds of channel share: how a send wakes the task that receives.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering, fence};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::task::Waker;

use crate::action::Origin;
use crate::signals::graph;

/// What a channel did not take, given back: its receiver is gone, and nobody will read it.
#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::exhaustive_structs,
    reason = "it gives back what was sent, alone"
)]
pub struct Closed<T>(pub T);

impl<T> fmt::Debug for Closed<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Closed(..)")
    }
}

impl<T> fmt::Display for Closed<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the channel's receiver is gone")
    }
}

impl<T> std::error::Error for Closed<T> {}

/// The receiver's waker, and how many senders may still wake it.
pub(super) struct Receiving {
    waker: Mutex<Option<Waker>>,
    /// Whether a send woke the receiver since it last found nothing: a burst wakes it once.
    notified: AtomicBool,
    senders: AtomicUsize,
}

impl Receiving {
    /// With one sender.
    pub(super) fn new() -> Self {
        Self {
            waker: Mutex::default(),
            notified: AtomicBool::new(false),
            senders: AtomicUsize::new(1),
        }
    }

    pub(super) fn add_sender(&self) {
        self.senders.fetch_add(1, Ordering::Relaxed);
    }

    /// A sender is gone, whatever it held let go; the receiver learns of the last.
    pub(super) fn remove_sender(&self) {
        if self.senders.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.notified.store(false, Ordering::SeqCst);
            self.notify();
        }
    }

    pub(super) fn has_senders(&self) -> bool {
        self.senders.load(Ordering::Acquire) > 0
    }

    /// Something was sent.
    pub(super) fn notify(&self) {
        // Paired with `wait`'s: either the receiver reads what was sent, or this reads that it waits.
        fence(Ordering::SeqCst);
        if self.notified.swap(true, Ordering::SeqCst) {
            return;
        }
        // Called once the lock is let go: it reaches the host's waker, which may do anything.
        let waker = self
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// The receiver found nothing: a send wakes `waker` from now on. What was sent just before is to be read
    /// after this. It never waits for a sender.
    pub(super) fn wait(&self, waker: &Waker) {
        match self.waker.try_lock() {
            Ok(mut held) => held.get_or_insert_with(|| waker.clone()).clone_from(waker),
            Err(TryLockError::Poisoned(error)) => *error.into_inner() = Some(waker.clone()),
            // A sender holds it, to read the waker before: this task looks again by itself.
            Err(TryLockError::WouldBlock) => waker.wake_by_ref(),
        }
        self.notified.store(false, Ordering::SeqCst);
        fence(Ordering::SeqCst);
    }
}

/// Who sends by a sender that belongs to `by`: what runs on the interface's thread, or else the sender's.
pub(super) fn sent_by(by: Origin) -> Origin {
    graph::current().map_or(by, |graph| graph.cause())
}

/// Whose a clone is, made now, of a sender that belongs to `by`: a thread that it is sent to works for both.
pub(super) fn cloned_by(by: Origin) -> Origin {
    by.least(sent_by(by))
}

/// A message, and who sent it.
pub(super) type Sent<T> = (Origin, T);

/// The message `sent`, whose cause the task that receives it now takes, where it is less trusted than its own.
pub(super) fn received<T>(sent: Option<Sent<T>>) -> Option<T> {
    let (by, message) = sent?;
    if let Some(graph) = graph::current() {
        graph.meets(by);
    }
    Some(message)
}

/// Has `handle` take the message `sent`, under its cause where that is less trusted than what runs now.
pub(super) fn handled<T>((by, message): Sent<T>, handle: impl FnOnce(T)) {
    let _acts = graph::current().map(|graph| graph.acts(graph.cause().least(by)));
    handle(message);
}

/// Whether the task that receives now took its share of the frame's time: it then waits for the next, which
/// this asks for.
pub(super) fn share_is_spent(waker: &Waker) -> bool {
    let spent = graph::current().is_some_and(|graph| !graph.tasks.may_take());
    if spent {
        waker.wake_by_ref();
    }
    spent
}
