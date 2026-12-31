//! Where the stand-in host calls its guest: on its own thread, or on a task beside.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::guest::{Answer, Fault, Next, Prepared};

/// A call to the guest.
pub(super) type Job<G> = Box<dyn FnOnce(&mut G) -> Reply + Send>;

/// What a call answered.
#[derive(Debug)]
pub(super) enum Reply {
    Done,
    Lent(Result<(), Fault>),
    Prepared(Result<Prepared, Fault>),
    Asked(Next),
    Drew(Result<Answer, Fault>),
    /// How many parts of the interface panicked as they went.
    Closed(usize),
    /// The item that a press chose.
    Chose(u64),
}

/// How a call ended: its answer, or the message of its panic.
pub(super) type Ended = Result<Reply, String>;

pub(super) enum Runner<G> {
    Inline(G),
    Task {
        jobs: Sender<Job<G>>,
        ended: Receiver<Ended>,
        thread: JoinHandle<()>,
    },
}

/// Makes a call, whose panic ends there. The guest is only closed and released after one.
fn contained<G>(guest: &mut G, job: Job<G>) -> Ended {
    catch_unwind(AssertUnwindSafe(|| job(guest))).map_err(|panic| message(&*panic))
}

fn message(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("a panic without a message")
        .to_owned()
}

impl<G: 'static> Runner<G> {
    pub(super) fn inline(make: impl FnOnce() -> G) -> Self {
        Self::Inline(make())
    }

    /// The guest is made on the thread that calls it, which it never leaves.
    pub(super) fn task(make: impl FnOnce() -> G + Send + 'static) -> Self {
        let (jobs, to_do) = channel::<Job<G>>();
        let (ends, ended) = channel();
        let thread = thread::Builder::new()
            .name("stand-in guest".to_owned())
            .spawn(move || {
                let mut guest = make();
                for job in to_do {
                    if ends.send(contained(&mut guest, job)).is_err() {
                        break;
                    }
                }
            })
            .expect("a test's machine starts a thread");
        Self::Task {
            jobs,
            ended,
            thread,
        }
    }

    /// Makes a call. Its end, if it ended at once; else [`wait`](Self::wait) gives it.
    pub(super) fn call(&mut self, job: Job<G>) -> Option<Ended> {
        match self {
            Self::Inline(guest) => Some(contained(guest, job)),
            Self::Task { jobs, .. } => {
                jobs.send(job)
                    .expect("the guest's thread runs until its host drops it");
                None
            }
        }
    }

    /// The end of the call made, waited for within `within`, or for as long as it takes.
    pub(super) fn wait(&mut self, within: Option<Duration>) -> Option<Ended> {
        let Self::Task { ended, .. } = self else {
            return None;
        };
        let end = match within {
            Some(within) => ended.recv_timeout(within),
            None => ended.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match end {
            Ok(end) => Some(end),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => panic!("the guest's thread ended"),
        }
    }

    /// Drops the guest, on its own thread, and waits for it.
    pub(super) fn end(self) {
        if let Self::Task { jobs, thread, .. } = self {
            drop(jobs);
            thread.join().expect("the guest is dropped without a panic");
        }
    }
}
