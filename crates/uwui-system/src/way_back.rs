//! What leads a person back to a program that has no window.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::Waker;
use std::time::{Duration, Instant};

use crate::System;

/// How long a way back that the system took away may take to return, as a bar that starts again does, before the program is to show
/// itself (owner).
const GRACE: Duration = Duration::from_secs(10);

/// Whether something leads a person back to a program without a window ([`System::leads_back`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    clippy::exhaustive_enums,
    reason = "a program's host must answer each: its last window may close, or not"
)]
pub enum LeadsBack {
    /// Something does, as an icon in the tray: the program may stay without a window.
    Yes,
    /// Something did, which the system took away this while ago or less, and may bring again: how long the program still waits
    /// for it.
    Lost(Duration),
    /// Nothing does: a program without a window would run unseen.
    No,
}

/// One of the ways back to a program, held by the crate that offers it: none once it is dropped.
#[derive(Debug)]
pub struct WayBack(Arc<Mutex<Way>>);

#[derive(Debug, Default)]
struct Way {
    state: State,
    /// Wakes the program's loop, which then counts how long it waits.
    waker: Option<Waker>,
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Closed,
    Open,
    Lost(Instant),
}

/// The ways back of a program, and what wakes its loop.
#[derive(Debug, Default)]
pub(crate) struct WaysBack {
    ways: RefCell<Vec<Weak<Mutex<Way>>>>,
    waker: RefCell<Option<Waker>>,
}

/// A thread that panicked holding one leaves values that are whole.
fn lock(way: &Mutex<Way>) -> MutexGuard<'_, Way> {
    way.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WayBack {
    /// The person sees it.
    pub fn open(&self) {
        lock(&self.0).state = State::Open;
    }

    /// The system took it away, if it was open, and may bring it again. The program's loop is woken, from any thread.
    pub fn lose(&self) {
        let waker = {
            let mut way = lock(&self.0);
            if !matches!(way.state, State::Open) {
                return;
            }
            way.state = State::Lost(Instant::now());
            way.waker.clone()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// The program closed it.
    pub fn close(&self) {
        lock(&self.0).state = State::Closed;
    }

    /// Whether the person sees it.
    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(lock(&self.0).state, State::Open)
    }
}

impl System {
    /// A way back to the program, closed yet, for the crate that offers one.
    #[must_use]
    pub fn way_back(&self) -> WayBack {
        let way = Arc::new(Mutex::new(Way {
            state: State::Closed,
            waker: self.0.back.waker.borrow().clone(),
        }));
        let mut ways = self.0.back.ways.borrow_mut();
        ways.retain(|each| each.strong_count() > 0);
        ways.push(Arc::downgrade(&way));
        WayBack(way)
    }

    /// Whether something leads a person back to the program once it has no window. Its host asks before it ends the program with its
    /// last window; while the answer is [`Lost`](LeadsBack::Lost), it asks again once that time has passed, and has the program show
    /// itself if it is then [`No`](LeadsBack::No).
    #[must_use]
    pub fn leads_back(&self) -> LeadsBack {
        let ways = self.0.back.ways.borrow();
        let mut best = LeadsBack::No;
        for way in ways.iter().filter_map(Weak::upgrade) {
            match lock(&way).state {
                State::Open => return LeadsBack::Yes,
                State::Lost(since) => {
                    let left = GRACE.saturating_sub(since.elapsed());
                    let longest = match best {
                        LeadsBack::Lost(other) => other.max(left),
                        _ => left,
                    };
                    if !longest.is_zero() {
                        best = LeadsBack::Lost(longest);
                    }
                }
                State::Closed => {}
            }
        }
        best
    }

    /// Has `waker` wake the program's loop as the system takes a way back away: its host gives it once.
    pub fn wake_by(&self, waker: &Waker) {
        *self.0.back.waker.borrow_mut() = Some(waker.clone());
        for way in self.0.back.ways.borrow().iter().filter_map(Weak::upgrade) {
            lock(&way).waker = Some(waker.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;

    use super::*;
    use crate::Identity;

    #[derive(Default)]
    struct Woken(AtomicUsize);

    impl Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn system() -> System {
        System::absent(Identity::new("org.example.Test").expect("an identity"))
    }

    #[test]
    fn a_way_back_counts_while_it_is_open_and_a_while_after_the_system_took_it() {
        let system = system();
        assert_eq!(system.leads_back(), LeadsBack::No);
        let way = system.way_back();
        // Never open, it is not lost.
        way.lose();
        assert_eq!(system.leads_back(), LeadsBack::No);
        way.open();
        assert_eq!(system.leads_back(), LeadsBack::Yes);
        way.lose();
        let LeadsBack::Lost(left) = system.leads_back() else {
            panic!("it may come again");
        };
        assert!(!left.is_zero() && left <= GRACE);
        // Lost again, it counts from the first time.
        way.lose();
        assert!(matches!(system.leads_back(), LeadsBack::Lost(again) if again <= left));
        lock(&way.0).state = State::Lost(Instant::now() - GRACE);
        assert_eq!(system.leads_back(), LeadsBack::No);
        way.open();
        assert_eq!(system.leads_back(), LeadsBack::Yes);
        way.close();
        assert_eq!(system.leads_back(), LeadsBack::No);
    }

    #[test]
    fn one_way_back_is_enough_and_a_dropped_one_is_none() {
        let system = system();
        let (one, other) = (system.way_back(), system.way_back());
        one.open();
        other.open();
        one.close();
        assert_eq!(system.leads_back(), LeadsBack::Yes);
        drop(other);
        assert_eq!(system.leads_back(), LeadsBack::No);
    }

    #[test]
    fn the_loop_is_woken_as_a_way_back_is_lost_and_only_then() {
        let system = system();
        let before = system.way_back();
        let woken = Arc::new(Woken::default());
        system.wake_by(&Waker::from(Arc::clone(&woken)));
        let after = system.way_back();
        for way in [&before, &after] {
            way.open();
            way.close();
            way.lose();
        }
        assert_eq!(woken.0.load(Ordering::Relaxed), 0);
        for (count, way) in [before, after].into_iter().enumerate() {
            way.open();
            std::thread::scope(|threads| {
                threads.spawn(|| way.lose());
            });
            assert_eq!(woken.0.load(Ordering::Relaxed), count + 1);
        }
    }
}
