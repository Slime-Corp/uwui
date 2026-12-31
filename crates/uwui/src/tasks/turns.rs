//! In what order the tasks are polled, and how much of a frame's time they take.
//!
//! Tasks take their turns in *rounds*, each polled once in a round at most. A frame starts one, unless one
//! started since that window's last frame; without frames, as in a window that no one sees, one starts
//! [`ROUND`] after the last at the soonest. So a task that is always woken again costs a share of the
//! time, whatever sends to it, and never a whole processor.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::task::{Poll, Waker};
use std::time::Duration;

use super::timers::Timers;
use super::woken::Woken;
use crate::clock::Civil;
use crate::signals::graph::Id;
use crate::time::{Instant, RootClock};
use crate::tree::ElementId;

/// The least time between two rounds where no frame asks one: a frame at 240 Hz.
const ROUND: Duration = Duration::from_millis(4);

/// How much of a round the tasks take together before those left wait for the next: half a frame at
/// 240 Hz.
const SHARE: Duration = Duration::from_millis(2);

/// How many messages one poll takes at most where the host gives no clock to measure its share by, as in
/// a test.
const MOST_MESSAGES: u32 = 16_384;

type Clock = Rc<dyn Fn() -> Instant>;

/// The poll under way.
#[derive(Clone, Copy)]
struct Polling {
    task: Id,
    /// The element that what started the task belongs to; none for the interface's own scope.
    place: Option<ElementId>,
    /// The root whose clock the task follows; none for the host's.
    root: Option<ElementId>,
    /// When it has taken its share, where the host gives a clock.
    until: Option<Instant>,
    /// The messages that it took.
    taken: u32,
}

/// A wait for a frame.
struct Frame {
    id: u64,
    task: Id,
    place: Option<ElementId>,
    waker: Waker,
    /// When the frame shows, once it came.
    shows: Option<Instant>,
}

/// The waits of the tasks, which the tasks' futures hold too: apart from the tasks, which they must not
/// hold.
#[derive(Default)]
struct Waits {
    timers: RefCell<Timers>,
    frames: RefCell<Vec<Frame>>,
    next: Cell<u64>,
}

/// What an interface keeps of its tasks beside the tasks themselves, which its graph holds.
pub(crate) struct Tasks {
    pub(crate) woken: Arc<Woken>,
    ready: mpsc::Receiver<Id>,
    /// Those that wait for a poll.
    queue: RefCell<VecDeque<Id>>,
    /// Those polled in this round already, which wait for the next.
    later: RefCell<Vec<Id>>,
    round: Cell<u32>,
    /// When the round began; none before the first.
    began: Cell<Option<Instant>>,
    /// The time that the polls of this round took.
    spent: Cell<Duration>,
    /// Whether a task was polled since the interface began to settle: one started since waits for the
    /// next round, or tasks that start others would never let a frame go.
    ran: Cell<bool>,
    polling: Cell<Option<Polling>>,
    waits: Rc<Waits>,
    clock: RefCell<Option<Clock>>,
    /// The latest time that the host gave.
    given: Cell<Instant>,
    /// The present time as the interface last settled.
    settled: Cell<Instant>,
    pub(crate) civil: Civil,
}

impl Tasks {
    pub(crate) fn new() -> Self {
        let (woken, ready) = Woken::new();
        Self {
            woken,
            ready,
            queue: RefCell::default(),
            later: RefCell::default(),
            round: Cell::new(0),
            began: Cell::new(None),
            spent: Cell::default(),
            ran: Cell::default(),
            polling: Cell::default(),
            waits: Rc::default(),
            clock: RefCell::default(),
            given: Cell::default(),
            settled: Cell::default(),
            civil: Civil::default(),
        }
    }

    // The time.

    pub(crate) fn set_clock(&self, clock: Clock) {
        *self.clock.borrow_mut() = Some(clock);
    }

    /// Notes the latest time that the host gave.
    pub(crate) fn set_given(&self, now: Instant) {
        self.given.set(self.given.get().max(now));
    }

    fn read_clock(&self) -> Option<Instant> {
        let clock = self.clock.borrow().clone();
        clock.map(|clock| clock())
    }

    /// The host's present time: its clock's, or, where it gives none, the latest that it gave. The latest
    /// given may be ahead of the clock: a frame's time is when it will show.
    pub(crate) fn now(&self) -> Instant {
        let given = self.given.get();
        self.read_clock().unwrap_or(given)
    }

    pub(crate) fn set_pace(&self, root: ElementId, clock: RootClock) {
        // The time that a frame shows on the root's clock is when it shows.
        let now = self.now();
        let shows = now.max(self.given.get());
        let mut timers = self.waits.timers.borrow_mut();
        timers.set_pace(root, clock, now, shows);
    }

    pub(crate) fn forget_pace(&self, root: ElementId) {
        let now = self.now();
        self.waits.timers.borrow_mut().forget_pace(root, now);
    }

    // The rounds.

    /// The interface settles: the timers whose time came wake their tasks, and a round starts where the
    /// last is old enough.
    pub(crate) fn settle(&self) {
        self.woken.settles();
        self.ran.set(false);
        let now = self.now();
        self.settled.set(now);
        let ended = self.waits.timers.borrow_mut().end(now);
        for waker in ended {
            waker.wake();
        }
        if self.began.get().is_none_or(|began| now - began >= ROUND) {
            self.begin(now);
        }
    }

    fn begin(&self, now: Instant) {
        self.round.set(self.round.get().wrapping_add(1));
        self.began.set(Some(now));
        self.spent.set(Duration::ZERO);
        let mut later = self.later.borrow_mut();
        self.queue.borrow_mut().extend(later.drain(..));
    }

    /// A frame of a window starts, whose last one was in the round `last`: a round of its own, unless one
    /// began since.
    pub(crate) fn begin_for_frame(&self, last: u32) {
        if self.round.get() == last {
            self.begin(self.now());
        }
    }

    pub(crate) fn round(&self) -> u32 {
        self.round.get()
    }

    /// The interface settled.
    pub(crate) fn rest(&self) {
        self.woken.rests();
        self.gather();
    }

    fn gather(&self) {
        self.queue.borrow_mut().extend(self.ready.try_iter());
    }

    /// The round that a task started now counts as polled in: this one, for it to wait for the next; the
    /// one before, for it to be polled in this.
    pub(crate) fn round_of_a_new_one(&self) -> u32 {
        let round = self.round.get();
        if self.ran.get() {
            round
        } else {
            round.wrapping_sub(1)
        }
    }

    pub(crate) fn queue(&self, task: Id) {
        self.queue.borrow_mut().push_back(task);
    }

    /// The next task woken; none once the round's share is spent.
    pub(crate) fn next(&self) -> Option<Id> {
        self.gather();
        if self.ran.get() && self.spent.get() >= SHARE {
            return None;
        }
        self.queue.borrow_mut().pop_front()
    }

    /// `task`, which may wait for the next round, is polled in this one.
    pub(crate) fn hasten(&self, task: Id) {
        let mut later = self.later.borrow_mut();
        if let Some(at) = later.iter().position(|&each| each == task) {
            later.remove(at);
            self.queue(task);
        }
    }

    /// `task`, polled in this round, waits for the next.
    pub(crate) fn wait_for_the_next(&self, task: Id) {
        self.later.borrow_mut().push(task);
    }

    /// When the interface wants a wake of its host, though no other thread asks one: a round for the tasks
    /// that wait for it, or the end of the first timer.
    pub(crate) fn next_wake(&self) -> Option<Instant> {
        let waits = !self.queue.borrow().is_empty() || !self.later.borrow().is_empty();
        // Not the clock's time: what a host asks twice in a turn has one answer.
        let settled = self.settled.get();
        let next = || self.began.get().map_or(settled, |began| began + ROUND);
        let timer = self.waits.timers.borrow().next(settled);
        waits.then(next).into_iter().chain(timer).min()
    }

    // A poll.

    pub(crate) fn is_polling(&self) -> bool {
        self.polling.get().is_some()
    }

    /// Runs `poll`, the poll of `task`, which belongs to `place` and follows the clock of `root`.
    pub(crate) fn during<R>(
        &self,
        task: Id,
        place: Option<ElementId>,
        root: Option<ElementId>,
        poll: impl FnOnce() -> R,
    ) -> R {
        self.ran.set(true);
        let start = self.read_clock();
        // What is left is shared among those that wait: one that much is sent to leaves the others theirs.
        let left = SHARE.saturating_sub(self.spent.get());
        let among = u32::try_from(self.queue.borrow().len() + 1).unwrap_or(u32::MAX);
        let polling = Polling {
            task,
            place,
            root,
            until: start.map(|start| start + left / among),
            taken: 0,
        };
        let ended = Ended {
            tasks: self,
            before: self.polling.replace(Some(polling)),
        };
        let given = poll();
        drop(ended);
        if let (Some(start), Some(end)) = (start, self.read_clock()) {
            self.spent.set(self.spent.get() + (end - start));
        }
        given
    }

    /// Whether the task polled now may take one message more: always a first one, then for as long as its
    /// share lasts.
    pub(crate) fn may_take(&self) -> bool {
        let Some(mut polling) = self.polling.get() else {
            return true;
        };
        let may = match polling.until {
            _ if polling.taken == 0 => true,
            Some(until) => self.read_clock().is_none_or(|now| now < until),
            None => polling.taken < MOST_MESSAGES,
        };
        if may {
            polling.taken = polling.taken.saturating_add(1);
            self.polling.set(Some(polling));
        }
        may
    }

    // What a task waits for.

    /// A wait of `time` for the task polled now.
    pub(super) fn timer(&self, time: Duration, waker: &Waker) -> Timer {
        let root = self.polling.get().and_then(|polling| polling.root);
        let now = self.now();
        let mut timers = self.waits.timers.borrow_mut();
        Timer {
            id: timers.add(now, time, root, waker.clone()),
            waits: Rc::clone(&self.waits),
        }
    }

    /// A wait for the next frame of the window that shows what started the task polled now.
    pub(super) fn frame_wait(&self, waker: &Waker) -> FrameWait {
        let polling = self.polling.get().expect("a task polled now");
        let id = self.waits.next.get();
        self.waits.next.set(id + 1);
        self.waits.frames.borrow_mut().push(Frame {
            id,
            task: polling.task,
            place: polling.place,
            waker: waker.clone(),
            shows: None,
        });
        FrameWait {
            id,
            waits: Rc::clone(&self.waits),
        }
    }

    /// Whether a task waits for a frame of the window that shows the element that `on` names.
    pub(crate) fn awaits_frame(&self, on: impl Fn(Option<ElementId>) -> bool) -> bool {
        let frames = self.waits.frames.borrow();
        frames
            .iter()
            .any(|frame| frame.shows.is_none() && on(frame.place))
    }

    /// The frame that shows at `shows` starts in the window that `on` names: the tasks that waited for it,
    /// woken.
    pub(crate) fn frame_starts(
        &self,
        shows: Instant,
        on: impl Fn(Option<ElementId>) -> bool,
    ) -> Vec<Id> {
        let mut woken = Vec::new();
        for frame in self.waits.frames.borrow_mut().iter_mut() {
            if frame.shows.is_none() && on(frame.place) {
                frame.shows = Some(shows);
                woken.push((frame.task, frame.waker.clone()));
            }
        }
        let tasks = woken.into_iter().map(|(task, waker)| {
            waker.wake();
            task
        });
        tasks.collect()
    }
}

/// Puts back, as it goes, by a panic too, what was polled around a poll.
struct Ended<'a> {
    tasks: &'a Tasks,
    before: Option<Polling>,
}

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        self.tasks.polling.set(self.before);
    }
}

/// A timer that waits; dropped, it is forgotten, and the host does not wake for it.
pub(super) struct Timer {
    id: u64,
    waits: Rc<Waits>,
}

impl std::fmt::Debug for Timer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Timer({})", self.id)
    }
}

impl Timer {
    pub(super) fn poll(&self, waker: &Waker) -> Poll<()> {
        if self.waits.timers.borrow_mut().ended(self.id, waker) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        let waker = self.waits.timers.borrow_mut().remove(self.id);
        drop(waker);
    }
}

/// A wait for a frame; dropped, it asks for none.
pub(super) struct FrameWait {
    id: u64,
    waits: Rc<Waits>,
}

impl std::fmt::Debug for FrameWait {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "FrameWait({})", self.id)
    }
}

impl FrameWait {
    pub(super) fn poll(&self, waker: &Waker) -> Poll<Instant> {
        let mut frames = self.waits.frames.borrow_mut();
        let frame = frames
            .iter_mut()
            .find(|frame| frame.id == self.id)
            .expect("a wait is there until it is dropped");
        if let Some(shows) = frame.shows {
            return Poll::Ready(shows);
        }
        frame.waker.clone_from(waker);
        Poll::Pending
    }
}

impl Drop for FrameWait {
    fn drop(&mut self) {
        let mut frames = self.waits.frames.borrow_mut();
        let at = frames.iter().position(|frame| frame.id == self.id);
        let frame = at.map(|at| frames.swap_remove(at));
        drop(frames);
        drop(frame);
    }
}
