//! What both kinds of channel share: how a send wakes the task that receives.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering, fence};
use std::sync::{Mutex, OnceLock, PoisonError, TryLockError};
use std::task::Waker;

use crate::signals::graph::{self, Stamp};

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

/// The receiver's waker, how many senders may still wake it, and who ended the channel.
pub(super) struct Receiving {
    waker: Mutex<Option<Waker>>,
    /// Whether a send woke the receiver since it last found nothing: a burst wakes it once.
    notified: AtomicBool,
    senders: AtomicUsize,
    /// Who let the last sender go, once it is gone.
    ended: OnceLock<Stamp>,
    /// Who let the receiver go, once it is gone.
    closed: OnceLock<Stamp>,
}

impl Receiving {
    /// With one sender.
    pub(super) fn new() -> Self {
        Self {
            waker: Mutex::default(),
            notified: AtomicBool::new(false),
            senders: AtomicUsize::new(1),
            ended: OnceLock::new(),
            closed: OnceLock::new(),
        }
    }

    pub(super) fn add_sender(&self) {
        self.senders.fetch_add(1, Ordering::Relaxed);
    }

    /// A sender that belongs to `by` goes, all that it sent already there; the receiver learns of the last.
    pub(super) fn remove_sender(&self, by: Stamp) {
        if self.senders.fetch_sub(1, Ordering::AcqRel) == 1 {
            // Set once: no sender is left to clone another.
            let _ = self.ended.set(graph::ends(by));
            self.notified.store(false, Ordering::SeqCst);
            self.notify();
        }
    }

    /// Who ended the channel, once every sender is gone: what they sent is there to be read after this.
    pub(super) fn ended(&self) -> Option<Stamp> {
        self.ended.get().copied()
    }

    /// The receiver goes.
    pub(super) fn close(&self) {
        // Set once: there is one receiver.
        let _ = self.closed.set(graph::ends(Stamp::PROGRAM));
    }

    /// Whether the receiver is gone, which the sender that asks learns, with who had it go.
    pub(super) fn is_closed(&self) -> bool {
        let closed = self.closed.get();
        if let Some(&closed) = closed {
            learned(closed);
        }
        closed.is_some()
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
pub(super) fn sent_by(by: Stamp) -> Stamp {
    graph::stamp().unwrap_or(by)
}

/// Whose a clone is, made now, of a sender that belongs to `by`: a thread that it is sent to works for both.
pub(super) fn cloned_by(by: Stamp) -> Stamp {
    by.least(sent_by(by))
}

/// A message, and who sent it.
pub(super) type Sent<T> = (Stamp, T);

/// What a receiver reads: a message, or the end, and who ended it.
pub(super) type Read<T> = Result<Sent<T>, Stamp>;

/// What runs now learned that `by` ended the channel: it goes on because of it.
fn learned(by: Stamp) {
    if let Some(graph) = graph::acting() {
        graph.read_end(by);
    }
}

/// The message `read`, whose cause the task that receives it now takes, where it is less trusted than its
/// own; none for the end, whose cause it takes too.
pub(super) fn received<T>(read: Read<T>) -> Option<T> {
    match read {
        Ok((by, message)) => {
            if let Some(graph) = graph::acting() {
                graph.meets(by);
            }
            Some(message)
        }
        Err(by) => {
            learned(by);
            None
        }
    }
}

/// Has `handle` take the message `read`: as the person's where they asked for it, else under its cause where that
/// is less trusted than what runs now. Whether it was one, and not the end.
pub(super) fn handled<T>(read: Read<T>, handle: impl FnOnce(T)) -> bool {
    match read {
        Ok((by, message)) => {
            let _acts = graph::acting().map(|graph| graph.handles(by));
            handle(message);
            true
        }
        Err(by) => {
            learned(by);
            false
        }
    }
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
