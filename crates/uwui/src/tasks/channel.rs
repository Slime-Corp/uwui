//! The channel that keeps each message, up to a number.

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering, fence};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;

use super::receiving::{
    Closed, Receiving, Sent, cloned_by, handled, received, sent_by, share_is_spent,
};
use crate::action::Origin;
use crate::signals::graph;

/// A channel from any thread to a task of the interface's, which keeps each message until it is read, up to
/// `capacity`: what a program sends while its window is hidden, or faster than it reads, must stop
/// somewhere. For a value whose last alone counts, see [`latest`](super::latest).
///
/// The sender is cloned and sent to other threads. The [`Receiver`] stays, and a task awaits its
/// [`recv`](Receiver::recv).
///
/// # Panics
///
/// If `capacity` is 0.
#[track_caller]
pub fn channel<T>(capacity: usize) -> (Sender<T>, Receiver<T>) {
    assert!(
        capacity > 0,
        "a channel that keeps no message never takes one\n  fix: give the number of messages that may \
         wait, 1 at least"
    );
    let (values, messages) = mpsc::channel();
    let shared = Arc::new(Shared {
        receiving: Receiving::new(),
        capacity,
        held: AtomicUsize::new(0),
        closed: AtomicBool::new(false),
        waiting: Waiting::default(),
    });
    let sender = Sender {
        values: Some(values),
        shared: Arc::clone(&shared),
        by: sent_by(Origin::Program),
    };
    let values = messages;
    (sender, Receiver { values, shared })
}

struct Shared {
    receiving: Receiving,
    capacity: usize,
    /// The messages that wait, those being sent among them.
    held: AtomicUsize,
    /// Whether the receiver is gone.
    closed: AtomicBool,
    waiting: Waiting,
}

impl Shared {
    /// Takes the place of one message; whether there was one.
    fn reserve(&self) -> bool {
        let one_more = |held| (held < self.capacity).then_some(held + 1);
        self.held
            .try_update(Ordering::SeqCst, Ordering::SeqCst, one_more)
            .is_ok()
    }

    /// A message was read. The sends that wait are told once half the room is free: told at each message,
    /// they would all wake for one place.
    fn read_one(&self) {
        let held = self.held.fetch_sub(1, Ordering::SeqCst) - 1;
        if held <= self.capacity / 2 {
            self.waiting.wake_all();
        }
    }
}

/// The sends that wait for room.
#[derive(Default)]
struct Waiting {
    wakers: Mutex<Vec<(u64, Waker)>>,
    /// How many: the receiver looks no further where there is none.
    count: AtomicUsize,
    /// Whether they are to be woken: whoever holds the lock does it as it lets go, so that the interface's
    /// thread never waits for the lock.
    told: AtomicBool,
    next: AtomicUsize,
}

impl Waiting {
    fn lock(&self) -> MutexGuard<'_, Vec<(u64, Waker)>> {
        self.wakers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has `waker` woken once there is room, for the send `id`, numbered at its first wait.
    fn add(&self, id: &mut Option<u64>, waker: &Waker) {
        let id = *id.get_or_insert_with(|| self.next.fetch_add(1, Ordering::Relaxed) as u64);
        let mut wakers = self.lock();
        match wakers.iter_mut().find(|(each, _)| *each == id) {
            Some((_, held)) => held.clone_from(waker),
            None => wakers.push((id, waker.clone())),
        }
        self.count.store(wakers.len(), Ordering::SeqCst);
        drop(wakers);
        self.wake_told();
        // Paired with `wake_all`'s: either the send finds the room, or the receiver finds the send.
        fence(Ordering::SeqCst);
    }

    /// The send `id` waits no more.
    fn remove(&self, id: u64) {
        let mut wakers = self.lock();
        wakers.retain(|(each, _)| *each != id);
        self.count.store(wakers.len(), Ordering::SeqCst);
        drop(wakers);
        self.wake_told();
    }

    fn wake_all(&self) {
        fence(Ordering::SeqCst);
        if self.count.load(Ordering::SeqCst) > 0 {
            self.told.store(true, Ordering::SeqCst);
            self.wake_told();
        }
    }

    /// Wakes them where they were told to, unless another holds the lock, which then does.
    fn wake_told(&self) {
        loop {
            // Whoever tells them and finds the lock held leaves it to the holder: either that one reads here,
            // once it let go, that they were told, or the other finds the lock free.
            fence(Ordering::SeqCst);
            if !self.told.load(Ordering::SeqCst) {
                return;
            }
            let mut wakers = match self.wakers.try_lock() {
                Ok(wakers) => wakers,
                Err(TryLockError::Poisoned(error)) => error.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            if !self.told.swap(false, Ordering::SeqCst) {
                // Another woke them. This held the lock meanwhile: they may have been told since.
                continue;
            }
            let woken = std::mem::take(&mut *wakers);
            self.count.store(0, Ordering::SeqCst);
            drop(wakers);
            for (_, waker) in woken {
                waker.wake();
            }
        }
    }
}

/// Sends messages to the task that holds the [`Receiver`], from any thread. Its clones send to the same.
///
/// A message carries who [caused](crate::signals#who-caused-it) it: on the interface's thread, what sends it;
/// elsewhere, what made or cloned the sender. So a handler that has a thread work clones it there, and sends
/// the clone: what the thread sends back is that press's.
pub struct Sender<T> {
    /// Taken as it is dropped, before the receiver is told.
    values: Option<mpsc::Sender<Sent<T>>>,
    shared: Arc<Shared>,
    /// Who made it, or cloned it.
    by: Origin,
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        self.shared.receiving.add_sender();
        Self {
            values: self.values.clone(),
            shared: Arc::clone(&self.shared),
            by: cloned_by(self.by),
        }
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        drop(self.values.take());
        self.shared.receiving.remove_sender();
    }
}

impl<T> fmt::Debug for Sender<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Sender").finish_non_exhaustive()
    }
}

/// Why [`Sender::try_send`] did not take a message, which it gives back.
#[derive(Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrySendError<T> {
    /// As many messages wait as the channel keeps: a later try may pass.
    Full(T),
    /// The receiver is gone: none will.
    Closed(T),
}

impl<T> fmt::Debug for TrySendError<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Full(_) => "Full(..)",
            Self::Closed(_) => "Closed(..)",
        })
    }
}

impl<T> fmt::Display for TrySendError<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Full(_) => "the channel is full",
            Self::Closed(_) => "the channel's receiver is gone",
        })
    }
}

impl<T> std::error::Error for TrySendError<T> {}

impl<T> Sender<T> {
    /// Sends `message` where there is room, without ever waiting: for what must not, a browser's callback,
    /// a thread of sound, a handler.
    ///
    /// # Errors
    ///
    /// The message, where the channel is full or its receiver is gone.
    pub fn try_send(&self, message: T) -> Result<(), TrySendError<T>> {
        let closed = self.shared.closed.load(Ordering::SeqCst);
        // They are taken only as this is dropped.
        let Some(values) = self.values.as_ref().filter(|_| !closed) else {
            return Err(TrySendError::Closed(message));
        };
        if !self.shared.reserve() {
            return Err(TrySendError::Full(message));
        }
        values
            .send((sent_by(self.by), message))
            .map_err(|mpsc::SendError((_, message))| TrySendError::Closed(message))?;
        self.shared.receiving.notify();
        Ok(())
    }

    /// Sends `message` once there is room, awaited in a task of any executor's, a thread held by none.
    ///
    /// Awaited, it fails with [`Closed`], and the message, once the receiver is gone.
    pub fn send(&self, message: T) -> Sending<'_, T> {
        Sending {
            sender: self,
            message: Some(message),
            waits: None,
        }
    }

    /// Sends `message` once there is room, this thread waiting meanwhile: for a thread of the program's
    /// own that has nothing else to do.
    ///
    /// # Errors
    ///
    /// The message, once the receiver is gone.
    ///
    /// # Panics
    ///
    /// On a thread that holds an interface, in the program's own step too: it would wait for itself.
    #[track_caller]
    pub fn send_blocking(&self, message: T) -> Result<(), Closed<T>> {
        assert!(
            !graph::has_interface(),
            "`send_blocking` is called on the interface's thread, which would wait for itself\n  fix: in a \
             task, `send(message).await`; in a handler, `try_send`"
        );
        let mut send = pin!(self.send(message));
        let waker = Waker::from(Arc::new(Parked(std::thread::current())));
        loop {
            match send.as_mut().poll(&mut Context::from_waker(&waker)) {
                Poll::Ready(sent) => return sent,
                Poll::Pending => std::thread::park(),
            }
        }
    }
}

/// Wakes a thread that waits.
struct Parked(Thread);

impl Wake for Parked {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// The wait of [`Sender::send`].
#[must_use = "it sends only once it is awaited"]
pub struct Sending<'a, T> {
    sender: &'a Sender<T>,
    /// Until it is sent.
    message: Option<T>,
    /// Its number among the sends that wait.
    waits: Option<u64>,
}

// The message is moved, never pinned.
impl<T> Unpin for Sending<'_, T> {}

impl<T> fmt::Debug for Sending<'_, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Sending").finish_non_exhaustive()
    }
}

impl<T> Sending<'_, T> {
    /// Tries to send the message, which it keeps where the channel is full.
    fn attempt(&mut self) -> Poll<Result<(), Closed<T>>> {
        let message = self.message.take().expect("polled no more once it is sent");
        match self.sender.try_send(message) {
            Ok(()) => Poll::Ready(Ok(())),
            Err(TrySendError::Closed(message)) => Poll::Ready(Err(Closed(message))),
            Err(TrySendError::Full(message)) => {
                self.message = Some(message);
                Poll::Pending
            }
        }
    }
}

impl<T> Future for Sending<'_, T> {
    type Output = Result<(), Closed<T>>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let sent = self.attempt();
        if sent.is_ready() {
            return sent;
        }
        let waiting = &self.sender.shared.waiting;
        waiting.add(&mut self.waits, context.waker());
        // The room made before it waited told no one.
        self.attempt()
    }
}

impl<T> Drop for Sending<'_, T> {
    fn drop(&mut self) {
        if let Some(id) = self.waits {
            self.sender.shared.waiting.remove(id);
        }
    }
}

/// Receives, in a task of the interface's, what its [`Sender`]s send. Dropped, their sends fail.
///
/// One task receives at a time: a second would take the first's wakes. One made in a view goes with the task
/// that it is moved into; one that must outlive the view is made before it, in an
/// [`Rc`](std::rc::Rc) that the task holds.
pub struct Receiver<T> {
    values: mpsc::Receiver<Sent<T>>,
    shared: Arc<Shared>,
}

impl<T> fmt::Debug for Receiver<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Receiver").finish_non_exhaustive()
    }
}

impl<T> Receiver<T> {
    /// Waits for the next message, in the order that they were sent; none once every sender is gone and
    /// all were read.
    ///
    /// A task takes the messages that wait one after the other for a share of the frame's time, then waits
    /// for the next frame with the others. One taken and kept across another wait is lost where the task is
    /// cancelled there.
    ///
    /// The task takes the message's [cause](crate::signals#who-caused-it), and stays an agent's once it read
    /// one of an agent's: one that receives for several has [`each`](Self::each).
    pub fn recv(&self) -> Recv<'_, T> {
        Recv { receiver: self }
    }

    /// Has `handle` take each message as [`recv`](Self::recv) gives it, under the message's own
    /// [cause](crate::signals#who-caused-it), which the task does not keep. It ends once every sender is gone
    /// and all were read.
    ///
    /// ```
    /// # use uwui::signals::Signal;
    /// # use uwui::tasks::{Receiver, spawn};
    /// # fn listen(messages: Receiver<String>, last: Signal<String>) {
    /// spawn(async move { messages.each(|message| last.set(message)).await });
    /// # }
    /// ```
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

    /// What waits: a message, or the end; none where a message may still come.
    fn read(&self) -> Option<Option<Sent<T>>> {
        match self.values.try_recv() {
            Ok(message) => {
                self.shared.read_one();
                Some(Some(message))
            }
            Err(mpsc::TryRecvError::Disconnected) => Some(None),
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        self.shared.waiting.wake_all();
    }
}

/// The wait of [`Receiver::recv`].
#[derive(Debug)]
#[must_use = "it receives only once it is awaited"]
pub struct Recv<'a, T> {
    receiver: &'a Receiver<T>,
}

impl<T> Future for Recv<'_, T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<T>> {
        self.receiver.poll(context).map(received)
    }
}
