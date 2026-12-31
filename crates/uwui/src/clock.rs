//! What a program reads of the time: the host's present time ([`now`]), and the time of day
//! ([`time_of_day`]), which a clock on screen follows.
//!
//! ```
//! use uwui::clock::{Every, time_of_day};
//! use uwui::tree::{Children, Element};
//!
//! fn clock(children: &mut Children<'_>) {
//!     let time = || {
//!         let now = time_of_day(Every::Minute);
//!         format!("{:02}:{:02}", now.hour(), now.minute())
//!     };
//!     children.add("time", Element::label(time), |_| {});
//! }
//! # let mut ui = uwui::tree::Ui::new(uwui::text::Fonts::new());
//! # ui.set_time_of_day(|| uwui::time::TimeOfDay::new(std::time::Duration::ZERO, "UTC", 0));
//! # let on = uwui::tree::RootSettings::on(uwui::host::TargetId::MAIN);
//! # let root = ui.add_root("main", on, |s| s);
//! # ui.view(root, clock);
//! ```
//!
//! When a window's frame shows is [`Ui::shown_at`](crate::tree::Ui::shown_at), or what
//! [`next_frame`](crate::tasks::next_frame) gives.

use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::rc::Rc;
use std::time::Duration;

use crate::action::Origin;
use crate::signals::graph::{self, Graph};
use crate::signals::{Signal, making};
use crate::time::{Instant, TimeOfDay};

/// The host's present time, on its own clock, which goes on while the machine sleeps: to know later how long
/// something took. Nothing follows it: a closure that reads it does not run again. A test's stays until the
/// test moves it.
///
/// # Panics
///
/// Outside a view, a handler, an effect, a task and [`Ui::in_scope`](crate::tree::Ui::in_scope).
#[track_caller]
pub fn now() -> Instant {
    making("the present time", Location::caller()).tasks.now()
}

/// How often what reads the [time of day](time_of_day) runs again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Every {
    /// As each second starts.
    Second,
    /// As each minute starts.
    Minute,
}

impl Every {
    fn length(self) -> Duration {
        Duration::from_secs(match self {
            Self::Second => 1,
            Self::Minute => 60,
        })
    }

    fn index(self) -> usize {
        match self {
            Self::Second => 0,
            Self::Minute => 1,
        }
    }
}

/// The time of day where the person is, at the start of the second or of the minute under way, as `every`
/// says. The closure that runs now follows it, and runs again as the next one starts; not while no one sees
/// the window that shows it.
///
/// It is read again from the system each time, which mends by itself a clock set or a zone changed.
///
/// # Panics
///
/// Outside a view, a handler, an effect, a task and [`Ui::in_scope`](crate::tree::Ui::in_scope), and where
/// the host gives no time of day ([`Ui::set_time_of_day`](crate::tree::Ui::set_time_of_day)).
#[track_caller]
pub fn time_of_day(every: Every) -> TimeOfDay {
    let at = Location::caller();
    let graph = making("the time of day", at);
    let Some(time) = graph.tasks.civil.signal(&graph, every) else {
        panic!(
            "the time of day is read at {at}, and the host gives none\n  fix: have the host call \
             `Ui::set_time_of_day` before the program starts"
        )
    };
    let settled = time.get();
    if graph.follows() {
        return settled;
    }
    // What follows nothing is not told as the interface settles: it reads the present one now.
    graph.tasks.civil.since(&graph, every).unwrap_or(settled)
}

type Read = Rc<dyn Fn() -> TimeOfDay>;

/// The time of day as its signal holds it, and when it is to be read again, on the host's clock.
#[derive(Clone, Copy)]
struct Tick {
    time: Signal<TimeOfDay>,
    due: Instant,
}

/// The time of day of an interface.
#[derive(Default)]
pub(crate) struct Civil {
    read: RefCell<Option<Read>>,
    /// One for each [`Every`], from its first reader on.
    ticks: [Cell<Option<Tick>>; 2],
}

const ALL: [Every; 2] = [Every::Second, Every::Minute];

impl Civil {
    pub(crate) fn set_read(&self, read: Read) {
        *self.read.borrow_mut() = Some(read);
    }

    /// The time of day read now, cut to `every`, and when the next one starts.
    fn read(&self, now: Instant, every: Every) -> Option<(TimeOfDay, Instant)> {
        let read = self.read.borrow().clone()?;
        let mut time = read();
        let length = every.length().as_nanos();
        // Zones differ from UTC by whole minutes today, and by seconds long ago.
        let offset = i128::from(time.offset) * 1_000_000_000;
        let since = (time.utc.as_nanos().cast_signed() + offset).rem_euclid(length.cast_signed());
        let since = Duration::from_nanos(u64::try_from(since).expect("less than a minute"));
        time.utc = time.utc.saturating_sub(since);
        // A little late: the system's clock, set by the network, may go slower than the host's, and a wake
        // just before the minute would only ask for another.
        let left = every.length() - since + Duration::from_millis(1);
        Some((time, now + left))
    }

    /// The signal that holds the time of day at each `every`, up to date; none where the host gives none.
    fn signal(&self, graph: &Rc<Graph>, every: Every) -> Option<Signal<TimeOfDay>> {
        let held = &self.ticks[every.index()];
        let now = graph.tasks.now();
        match held.get() {
            // One that something follows is read again as the interface settles, never here: what runs now may
            // follow it already, and a memo must not write what it reads.
            Some(tick) if now < tick.due || graph.is_read(tick.time.handle()) => Some(tick.time),
            Some(_) => {
                self.tick(graph, now, every);
                held.get().map(|tick| tick.time)
            }
            None => {
                let (time, due) = self.read(now, every)?;
                let time = graph.within_root(|| Signal::new(time));
                held.set(Some(Tick { time, due }));
                Some(time)
            }
        }
    }

    /// The time of day read now, where that of the signal is over.
    fn since(&self, graph: &Rc<Graph>, every: Every) -> Option<TimeOfDay> {
        let tick = self.ticks[every.index()].get()?;
        let now = graph.tasks.now();
        if now < tick.due {
            return None;
        }
        self.read(now, every).map(|(time, _)| time)
    }

    fn tick(&self, graph: &Rc<Graph>, now: Instant, every: Every) {
        let held = &self.ticks[every.index()];
        let Some(tick) = held.get() else {
            return;
        };
        if let Some((time, due)) = self.read(now, every) {
            held.set(Some(Tick { due, ..tick }));
            // The time's own, whatever the interface last heard.
            let _acts = graph.acts(Origin::Program);
            graph.within_root(|| tick.time.set(time));
        }
    }

    /// Reads the time of day again where what follows it is due.
    pub(crate) fn settle(&self, graph: &Rc<Graph>, now: Instant) {
        for every in ALL {
            let due = self.ticks[every.index()].get();
            if due.is_some_and(|tick| tick.due <= now && graph.is_read(tick.time.handle())) {
                self.tick(graph, now, every);
            }
        }
    }

    /// The system resumed, or its clock was set: it is read again at once.
    pub(crate) fn read_again(&self) {
        for held in &self.ticks {
            if let Some(tick) = held.get() {
                let due = Instant::ZERO;
                held.set(Some(Tick { due, ..tick }));
            }
        }
    }

    /// What the signals that something may follow are due at.
    pub(crate) fn dues(&self) -> impl Iterator<Item = (graph::Handle, Instant)> {
        let ticks = self.ticks.iter().filter_map(Cell::get);
        ticks.map(|tick| (tick.time.handle(), tick.due))
    }
}
