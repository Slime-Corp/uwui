//! The times that tasks wait for, on the host's clock or on a root's.

use std::collections::{BTreeMap, BTreeSet};
use std::task::Waker;
use std::time::Duration;

use crate::time::{Instant, RootClock};
use crate::tree::ElementId;

#[derive(Clone, Copy, Debug)]
enum Due {
    Host(Instant),
    /// On the clock that the host gave the timer's root, in nanoseconds.
    Root(i128),
    /// Its time came.
    Past,
}

struct Waiting {
    due: Due,
    /// The root whose clock it follows; none for the host's, always.
    root: Option<ElementId>,
    waker: Waker,
}

/// A root's clock as its host last gave it, and when it shows that time, which may be ahead: a frame's.
struct Pace {
    root: ElementId,
    clock: RootClock,
    given: Instant,
    /// Its speed until `given`.
    before: f64,
}

impl Pace {
    /// What the clock shows at `now`, in nanoseconds: below zero where its zero is ahead.
    fn time(&self, now: Instant) -> i128 {
        let ahead = nanos(self.given - now) as f64 * self.before;
        let gone = nanos(now - self.given) as f64 * self.clock.speed;
        i128::from(self.clock.time.as_nanos())
            .saturating_sub(ahead as i128)
            .saturating_add(gone as i128)
    }

    /// How long until it shows `at`, on the host's clock; none while it is paused short of it.
    fn until(&self, at: i128, now: Instant) -> Option<Duration> {
        let left = at.saturating_sub(self.time(now));
        if left <= 0 {
            return Some(Duration::ZERO);
        }
        let turn = now.max(self.given);
        let after = at.saturating_sub(self.time(turn));
        let left = if after <= 0 {
            on_host(left, self.before)?
        } else {
            (turn - now).saturating_add(on_host(after, self.clock.speed)?)
        };
        // Never a wake before its time, which would ask for another at once.
        Some(left.saturating_add(Duration::from_nanos(1)))
    }

    /// When it showed `at`, a time that it reached by `now`, on the host's clock.
    fn reached(&self, at: i128, now: Instant) -> Instant {
        let speed = if now < self.given {
            self.before
        } else {
            self.clock.speed
        };
        // Paused, it was set there: now.
        let since = on_host(self.time(now).saturating_sub(at), speed).unwrap_or(Duration::ZERO);
        Instant::ZERO + (now - Instant::ZERO).saturating_sub(since)
    }
}

/// How long `time`, in nanoseconds of a clock that goes at `speed`, lasts on the host's; none on one paused.
fn on_host(time: i128, speed: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(time as f64 / 1e9 / speed).ok()
}

fn nanos(time: Duration) -> i128 {
    time.as_nanos().cast_signed()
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
            Some(pace) => Due::Root(pace.time(now).saturating_add(nanos(time))),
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
        // Paused still, given again at each frame: that puts off no time which the clock is about to show.
        if clock.speed == 0.0 && before.is_some_and(|at| self.paces[at].clock == clock) {
            return;
        }
        let goes_on = before.is_some_and(|at| self.paces[at].clock.time <= clock.time);
        let left = if goes_on {
            Vec::new()
        } else {
            self.left_on(root, now)
        };
        let speed = match before.map(|at| &self.paces[at]) {
            // Without one, it went as the host's.
            None => 1.0,
            // From what it shows now to what it is given, in the time between: the frame may be the first at
            // another speed, or the last one given may not show yet.
            Some(pace) if goes_on && now < shows => {
                let gone = i128::from(clock.time.as_nanos()).saturating_sub(pace.time(now));
                gone.max(0) as f64 / nanos(shows - now) as f64
            }
            Some(pace) => pace.clock.speed,
        };
        let given = Pace {
            root,
            clock,
            given: shows,
            before: speed,
        };
        let time = given.time(now);
        match before {
            Some(at) => self.paces[at] = given,
            None => self.paces.push(given),
        }
        self.replace(left, |left| Due::Root(time.saturating_add(nanos(left))));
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
                Due::Root(at) => {
                    let left = u64::try_from(at.saturating_sub(pace?.time(now)).max(0))
                        .unwrap_or(u64::MAX);
                    Some((id, Duration::from_nanos(left)))
                }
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
