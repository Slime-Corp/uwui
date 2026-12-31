//! The times that tasks wait for, on the host's clock or on a root's.

use std::collections::{BTreeMap, BTreeSet};
use std::task::Waker;
use std::time::Duration;

use crate::time::{Instant, RootClock, RootTime};
use crate::tree::ElementId;

#[derive(Clone, Copy, Debug)]
enum Due {
    Host(Instant),
    /// On the clock that the host gave the timer's root.
    Root(RootTime),
    /// Its time came.
    Past,
}

struct Waiting {
    due: Due,
    /// The root whose clock it follows; none for the host's, always.
    root: Option<ElementId>,
    waker: Waker,
}

/// A root's clock as its host last gave it, and when it shows that time, which may be ahead: a frame's. It
/// goes at its speed before then and after.
struct Pace {
    root: ElementId,
    clock: RootClock,
    given: Instant,
}

impl Pace {
    /// What the clock shows at `now`.
    fn time(&self, now: Instant) -> RootTime {
        if now < self.given {
            let ahead = (self.given - now).as_secs_f64() * self.clock.speed;
            let ahead = Duration::try_from_secs_f64(ahead).unwrap_or(Duration::MAX);
            return RootTime::ZERO + (self.clock.time - RootTime::ZERO).saturating_sub(ahead);
        }
        let gone = (now - self.given).as_secs_f64() * self.clock.speed;
        self.clock.time + Duration::try_from_secs_f64(gone).unwrap_or(Duration::MAX)
    }

    /// How long until it shows `at`, on the host's clock; none while it is paused short of it.
    fn until(&self, at: RootTime, now: Instant) -> Option<Duration> {
        let left = at - self.time(now);
        if left.is_zero() {
            return Some(Duration::ZERO);
        }
        let left = Duration::try_from_secs_f64(left.as_secs_f64() / self.clock.speed).ok()?;
        // Never a wake before its time, which would ask for another at once.
        Some(left + Duration::from_nanos(1))
    }

    /// When it showed `at`, a time that it reached by `now`, on the host's clock.
    fn reached(&self, at: RootTime, now: Instant) -> Instant {
        let since = (self.time(now) - at).as_secs_f64() / self.clock.speed;
        // Paused, it was set there: now.
        let since = Duration::try_from_secs_f64(since).unwrap_or(Duration::ZERO);
        Instant::ZERO + (now - Instant::ZERO).saturating_sub(since)
    }
}

/// The timers that wait.
#[derive(Default)]
pub(super) struct Timers {
    waiting: BTreeMap<u64, Waiting>,
    /// Those due on the host's clock, the first first.
    by_time: BTreeSet<(Instant, u64)>,
    /// Those due on a root's: few, and looked at one by one.
    on_roots: Vec<u64>,
    paces: Vec<Pace>,
    next: u64,
}

impl Timers {
    /// A timer that ends `time` after `now` on the clock of `root`, and wakes `waker`.
    pub(super) fn add(
        &mut self,
        now: Instant,
        time: Duration,
        root: Option<ElementId>,
        waker: Waker,
    ) -> u64 {
        let id = self.next;
        self.next += 1;
        let pace = root.and_then(|root| self.pace(root));
        let due = match pace {
            Some(pace) => Due::Root(pace.time(now) + time),
            None => Due::Host(now + time),
        };
        self.waiting.insert(id, Waiting { due, root, waker });
        self.place(id, due);
        id
    }

    fn pace(&self, root: ElementId) -> Option<&Pace> {
        self.paces.iter().find(|pace| pace.root == root)
    }

    fn place(&mut self, id: u64, due: Due) {
        match due {
            Due::Host(at) => {
                self.by_time.insert((at, id));
            }
            Due::Root(_) => self.on_roots.push(id),
            Due::Past => {}
        }
    }

    fn unplace(&mut self, id: u64, due: Due) {
        match due {
            Due::Host(at) => {
                self.by_time.remove(&(at, id));
            }
            Due::Root(_) => self.on_roots.retain(|&each| each != id),
            Due::Past => {}
        }
    }

    /// Whether the time of `id` came; it wakes `waker` otherwise.
    pub(super) fn ended(&mut self, id: u64, waker: &Waker) -> bool {
        let Some(waiting) = self.waiting.get_mut(&id) else {
            return true;
        };
        if matches!(waiting.due, Due::Past) {
            return true;
        }
        waiting.waker.clone_from(waker);
        false
    }

    /// Forgets `id`, whose waker it gives, to be dropped once nothing is borrowed.
    pub(super) fn remove(&mut self, id: u64) -> Option<Waker> {
        let waiting = self.waiting.remove(&id)?;
        self.unplace(id, waiting.due);
        Some(waiting.waker)
    }

    /// The wakers of the timers whose time came by `now`, the first due first.
    pub(super) fn end(&mut self, now: Instant) -> Vec<Waker> {
        let mut ended = Vec::new();
        while let Some(&(at, id)) = self.by_time.first()
            && at <= now
        {
            self.by_time.pop_first();
            ended.push((at, id));
        }
        if !self.on_roots.is_empty() {
            let on_roots = std::mem::take(&mut self.on_roots);
            let (over, waits) = on_roots
                .into_iter()
                .partition(|&id| self.left(id, now) == Some(Duration::ZERO));
            self.on_roots = waits;
            let over: Vec<u64> = over;
            ended.extend(over.into_iter().map(|id| (self.reached(id, now), id)));
            ended.sort_unstable();
        }
        let wakers = ended.into_iter().filter_map(|(_, id)| {
            let waiting = self.waiting.get_mut(&id)?;
            waiting.due = Due::Past;
            Some(waiting.waker.clone())
        });
        wakers.collect()
    }

    /// How long the timer `id`, on a root's clock, waits still; none while that clock is paused.
    fn left(&self, id: u64, now: Instant) -> Option<Duration> {
        let waiting = self.waiting.get(&id)?;
        let Due::Root(at) = waiting.due else {
            return None;
        };
        self.pace(waiting.root?)?.until(at, now)
    }

    /// When the timer `id`, on a root's clock, was due, on the host's; `now` where that is not known.
    fn reached(&self, id: u64, now: Instant) -> Instant {
        let reached = self.waiting.get(&id).and_then(|waiting| {
            let Due::Root(at) = waiting.due else {
                return None;
            };
            Some(self.pace(waiting.root?)?.reached(at, now))
        });
        reached.unwrap_or(now)
    }

    /// When the first timer ends, on the host's clock, as the clocks go at `now`.
    pub(super) fn next(&self, now: Instant) -> Option<Instant> {
        let on_host = self.by_time.first().map(|&(at, _)| at);
        let on_roots = self.on_roots.iter().filter_map(|&id| self.left(id, now));
        on_roots.map(|left| now + left).chain(on_host).min()
    }

    /// The host gives `root` its `clock`, as it will be at `shows`. Its first, or one that goes back, moves
    /// the timers with it: each keeps what it had left.
    pub(super) fn set_pace(
        &mut self,
        root: ElementId,
        clock: RootClock,
        now: Instant,
        shows: Instant,
    ) {
        let before = self.paces.iter().position(|pace| pace.root == root);
        let goes_on = before.is_some_and(|at| self.paces[at].clock.time <= clock.time);
        let left = if goes_on {
            Vec::new()
        } else {
            self.left_on(root, now)
        };
        let given = Pace {
            root,
            clock,
            given: shows,
        };
        let time = given.time(now);
        match before {
            Some(at) => self.paces[at] = given,
            None => self.paces.push(given),
        }
        self.replace(left, |left| Due::Root(time + left));
    }

    /// `root` is gone, and its clock: what still follows it, elsewhere, follows the host's.
    pub(super) fn forget_pace(&mut self, root: ElementId, now: Instant) {
        if self.pace(root).is_none() {
            return;
        }
        let left = self.left_on(root, now);
        self.paces.retain(|pace| pace.root != root);
        self.replace(left, |left| Due::Host(now + left));
    }

    /// What the timers that follow the clock of `root` have left, on it.
    fn left_on(&self, root: ElementId, now: Instant) -> Vec<(u64, Duration)> {
        let pace = self.pace(root);
        let on_it = self
            .waiting
            .iter()
            .filter(|(_, waiting)| waiting.root == Some(root));
        on_it
            .filter_map(|(&id, waiting)| match waiting.due {
                Due::Host(at) => Some((id, at - now)),
                Due::Root(at) => Some((id, at - pace?.time(now))),
                Due::Past => None,
            })
            .collect()
    }

    fn replace(&mut self, left: Vec<(u64, Duration)>, due: impl Fn(Duration) -> Due) {
        for (id, left) in left {
            let due = due(left);
            let waiting = self.waiting.get_mut(&id).expect("a timer that waits");
            let before = std::mem::replace(&mut waiting.due, due);
            self.unplace(id, before);
            self.place(id, due);
        }
    }
}
