//! Heavy work, a file read or an image decoded, done on the threads that the application chooses, its result
//! awaited by a task of the interface, which it never holds.
//!
//! ```
//! use uwui_work::{Lost, Workers};
//!
//! // Here a thread for each job; a program that has a pool gives the job to it.
//! let workers = Workers::new(|job| {
//!     std::thread::spawn(job);
//! });
//! let sum = async move {
//!     match workers.run(|| (1..=1_000_000_u64).sum::<u64>()).await {
//!         Ok(sum) => println!("{sum}"),
//!         Err(Lost) => println!("the work panicked"),
//!     }
//! };
//! # let _ = sum;
//! ```
//!
//! In a program on uwui, that future is given to `uwui::tasks::spawn`. It needs no executor of its own, and
//! runs in any.
#![warn(clippy::exhaustive_enums)]

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::task::{Context, Poll, Waker};

/// Work to run once, on any thread.
pub type Job = Box<dyn FnOnce() + Send>;

/// Where the application's heavy work is done. Its clones give their work to the same place.
#[derive(Clone)]
pub struct Workers {
    start: Arc<dyn Fn(Job) + Send + Sync>,
}

impl fmt::Debug for Workers {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Workers").finish_non_exhaustive()
    }
}

impl Workers {
    /// Work is done where `start` has it run, which must not run it itself, nor wait: it is called on the
    /// thread that asks the work, the interface's.
    pub fn new(start: impl Fn(Job) + Send + Sync + 'static) -> Self {
        Self {
            start: Arc::new(start),
        }
    }

    /// Has `work` done, at once, awaited or not: several asked together run side by side. Its result is
    /// awaited; dropped first, as the task that awaits it is cancelled, the work never begins if it had not.
    pub fn run<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> Running<T> {
        let shared = Arc::new(Shared {
            held: Mutex::new(Held {
                result: None,
                waker: None,
            }),
            wanted: AtomicBool::new(true),
        });
        // Made here, not as the job runs: a job that the threads drop is told lost too.
        let answer = Answer(Arc::clone(&shared));
        (self.start)(Box::new(move || {
            if answer.0.wanted.load(Ordering::Acquire) {
                let result = work();
                answer.0.give(Ok(result));
            }
        }));
        Running { shared }
    }
}

struct Shared<T> {
    /// Held for as long as it takes to move a result.
    held: Mutex<Held<T>>,
    /// Whether the result is still awaited.
    wanted: AtomicBool,
}

struct Held<T> {
    result: Option<Result<T, Lost>>,
    /// Whoever awaits the result.
    waker: Option<Waker>,
}

impl<T> Shared<T> {
    /// Gives the result, unless one was.
    fn give(&self, result: Result<T, Lost>) {
        let waker = {
            let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            held.result.get_or_insert(result);
            held.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// The work's side: gone without a result, by a panic or a job dropped, it tells it lost.
struct Answer<T>(Arc<Shared<T>>);

impl<T> Drop for Answer<T> {
    fn drop(&mut self) {
        self.0.give(Err(Lost));
    }
}

/// The work panicked, whose message the panic's hook told, or the threads that were to do it dropped it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    clippy::exhaustive_structs,
    reason = "it says one thing, and is matched by its name"
)]
pub struct Lost;

impl fmt::Display for Lost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the work was lost: it panicked, or its threads dropped it")
    }
}

impl std::error::Error for Lost {}

/// The result of [`Workers::run`], awaited.
#[must_use = "dropped, it has the work left undone if it has not begun"]
pub struct Running<T> {
    shared: Arc<Shared<T>>,
}

impl<T> fmt::Debug for Running<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Running").finish_non_exhaustive()
    }
}

impl<T> Future for Running<T> {
    type Output = Result<T, Lost>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut held = match self.shared.held.try_lock() {
            Ok(held) => held,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            // The result is being put in: the interface's thread waits for no other, and looks again.
            Err(TryLockError::WouldBlock) => {
                context.waker().wake_by_ref();
                return Poll::Pending;
            }
        };
        if let Some(result) = held.result.take() {
            return Poll::Ready(result);
        }
        held.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

impl<T> Drop for Running<T> {
    fn drop(&mut self) {
        self.shared.wanted.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::sync::mpsc;
    use std::task::Wake;
    use std::thread::Thread;

    use super::*;

    struct Parked(Thread);

    impl Wake for Parked {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    /// Awaits `future` on this thread.
    fn wait<T>(future: impl Future<Output = T>) -> T {
        let waker = Waker::from(Arc::new(Parked(std::thread::current())));
        let mut future = pin!(future);
        loop {
            match future.as_mut().poll(&mut Context::from_waker(&waker)) {
                Poll::Ready(result) => return result,
                Poll::Pending => std::thread::park(),
            }
        }
    }

    fn on_threads() -> Workers {
        Workers::new(|job| {
            std::thread::spawn(job);
        })
    }

    /// Workers whose jobs wait in the receiver given with them.
    fn held() -> (Workers, mpsc::Receiver<Job>) {
        let (send, jobs) = mpsc::channel();
        let workers = Workers::new(move |job| {
            // A job sent once the receiver is gone is dropped here.
            let _ = send.send(job);
        });
        (workers, jobs)
    }

    #[test]
    fn work_is_done_on_another_thread_and_its_result_given() {
        let here = std::thread::current().id();
        let there = wait(on_threads().run(|| std::thread::current().id()));
        assert_ne!(there.expect("done"), here);
    }

    #[test]
    fn work_that_panics_is_told_lost() {
        let result = wait(on_threads().run(|| -> u32 { panic!("the work's own fault") }));
        assert_eq!(result, Err(Lost));
    }

    #[test]
    fn work_that_the_threads_drop_is_told_lost() {
        let (workers, jobs) = held();
        let waiting = workers.run(|| 1);
        drop(jobs);
        assert_eq!(wait(waiting), Err(Lost));
        assert_eq!(wait(workers.run(|| 1)), Err(Lost), "dropped at once");
    }

    #[test]
    fn work_no_longer_awaited_never_begins() {
        let (workers, jobs) = held();
        let begun = Arc::new(AtomicBool::new(false));
        let tells = Arc::clone(&begun);
        drop(workers.run(move || tells.store(true, Ordering::SeqCst)));
        jobs.recv().expect("the job")();
        assert!(!begun.load(Ordering::SeqCst));
    }

    #[test]
    fn a_task_of_the_interface_awaits_work_and_shows_it() {
        use uwui::host::TargetId;
        use uwui::signals::Signal;
        use uwui::tree::{RootSettings, Ui};

        let mut ui = Ui::new(uwui::text::Fonts::new());
        ui.set_waker(Waker::from(Arc::new(Parked(std::thread::current()))));
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let shown = ui.in_scope(|| Signal::new(0));
        ui.view(root, |_| {
            let work = on_threads().run(|| 6 * 7);
            uwui::tasks::spawn(async move { shown.set(work.await.expect("done")) });
        });
        let mut now = uwui::time::Instant::ZERO;
        ui.settle();
        while shown.get_untracked() == 0 {
            if ui.next_wake().is_none() {
                std::thread::park();
            }
            now += std::time::Duration::from_millis(5);
            ui.set_now(now);
            ui.settle();
        }
        assert_eq!(shown.get_untracked(), 42);
    }
}
