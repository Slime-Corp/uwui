//! What wakes the interface from any thread: its tasks' wakers, its live values and the program's own
//! waker, each through the host's.

use std::sync::atomic::{AtomicBool, Ordering, fence};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::task::{Wake, Waker};

use crate::signals::graph::Id;

/// What every waker shares with the interface.
pub(crate) struct Woken {
    /// The tasks woken. The standard library's channel takes no lock; a read may spin for the few
    /// instructions of a send caught midway.
    ready: mpsc::Sender<Id>,
    /// Whether the interface settles now, or the host was asked for a step since it last did: what wakes
    /// it then asks no more.
    asked: AtomicBool,
    /// Whether the program's own waker was called since the host last asked.
    by_the_program: AtomicBool,
    host: Mutex<Waker>,
}

impl Woken {
    /// It, and the end by which the interface reads the tasks woken.
    pub(crate) fn new() -> (Arc<Self>, mpsc::Receiver<Id>) {
        let (ready, woken) = mpsc::channel();
        let shared = Self {
            ready,
            asked: AtomicBool::new(false),
            by_the_program: AtomicBool::new(false),
            host: Mutex::new(Waker::noop().clone()),
        };
        (Arc::new(shared), woken)
    }

    pub(crate) fn set_host(&self, waker: Waker) {
        let before = std::mem::replace(
            &mut *self.host.lock().unwrap_or_else(PoisonError::into_inner),
            waker,
        );
        drop(before);
    }

    fn wake_host(&self) {
        // Called once the lock is let go: a host's waker may do anything.
        let host = self
            .host
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        host.wake();
    }

    /// Asks the host for a step, unless one that will see what changed is under way or asked for.
    pub(crate) fn ask(&self) {
        // Paired with `rests`': either the interface reads what changed, or this reads that it rests.
        fence(Ordering::SeqCst);
        if !self.asked.swap(true, Ordering::SeqCst) {
            self.wake_host();
        }
    }

    /// The interface settles from now on.
    pub(crate) fn settles(&self) {
        self.asked.store(true, Ordering::SeqCst);
    }

    /// The interface settled: what wakes it from now on asks the host. What woke it just before is to be
    /// read after this.
    pub(crate) fn rests(&self) {
        self.asked.store(false, Ordering::SeqCst);
        fence(Ordering::SeqCst);
    }

    pub(crate) fn take_by_the_program(&self) -> bool {
        self.by_the_program.swap(false, Ordering::SeqCst)
    }
}

/// The waker that the program is handed ([`Ui::waker`](crate::tree::Ui::waker)).
pub(crate) struct ProgramWaker(pub(crate) Arc<Woken>);

impl Wake for ProgramWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.by_the_program.store(true, Ordering::SeqCst);
        self.0.wake_host();
    }
}

/// A task's waker. A task that went wakes no other: its id names it alone.
pub(crate) struct TaskWaker {
    id: Id,
    /// Whether the task waits to be polled already: woken a thousand times, it is told once.
    scheduled: AtomicBool,
    woken: Arc<Woken>,
}

impl TaskWaker {
    /// The waker of the task `id`, which waits to be polled already.
    pub(crate) fn new(id: Id, woken: Arc<Woken>) -> Arc<Self> {
        Arc::new(Self {
            id,
            scheduled: AtomicBool::new(true),
            woken,
        })
    }

    /// The task is polled now: woken from now on, it is polled again.
    pub(crate) fn polled(&self) {
        self.scheduled.store(false, Ordering::SeqCst);
    }
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if self.scheduled.swap(true, Ordering::SeqCst) {
            return;
        }
        // It fails once the interface is gone, and its tasks with it.
        if self.woken.ready.send(self.id).is_ok() {
            self.woken.ask();
        }
    }
}
