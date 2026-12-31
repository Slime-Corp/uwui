//! The cases that try the contract, each written once: for a stand-in of each side, for a real side
//! against the other's stand-in, and for the two real ones together.
//!
//! A side takes part by a trait that says how a case drives it, [`HostInCase`] or [`GuestInCase`], and
//! runs them all by one line in a test, [`contract_cases!`](crate::contract_cases): a case added here
//! reaches every side. No case is judged by a duration: each reads the host's clock, moved by hand but
//! in those where a call does not return at once.
//!
//! Between the two sides stands a [`Watched`] guest: beside what a case looks at, each checks at its end
//! that no rule of the contract was broken at any call, that the [door](crate::Door) was the only way to
//! the queue, and that nothing is left.
//!
//! # What waits for a real side
//!
//! These ask for a driver, or for uwui's drawing, and come with the side that has it:
//!
//! - a stand-in that a real side can be tried against: today's know a simulated device alone, on which a
//!   guest that draws, or a door that submits, has nothing to call;
//! - a device lost by a function of Vulkan's put in the place of its own;
//! - the device made with the guest's names, and every case here, draw no message of Vulkan's validation
//!   layer;
//! - a control: with the door's lock taken away, that layer reports a queue used by two threads;
//! - the image lent equals, to the byte, the one that uwui draws alone;
//! - a panic inline, under the compositor's own hook;
//! - the tree of meaning names what is shown, and nothing of it is computed while nobody reads it;
//! - by a person, on a GPU: work without end, the driver's reset, the interface back.

#![expect(
    clippy::missing_panics_doc,
    reason = "a case is a test: it panics where a side does not do what the case says"
)]

mod bed;
mod failures;
mod frames;
mod grants;
mod lending;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use uwui_types::time::Instant;

use crate::device::{Lacking, TurnedOn};
use crate::door::Refusal;
use crate::guest::{Fault, Guest, Layout, Target};
use crate::image::Size;
#[cfg(doc)]
use crate::watch::Watched;

pub use failures::*;
pub use frames::*;
pub use grants::*;
pub use lending::*;

/// Declares a test for each case, on the host `$host` and the guest `$guest`, for the calls made inline
/// and on a task: `contract_cases!(MyHost<Watched<MyGuest>>, MyGuest);`.
#[macro_export]
macro_rules! contract_cases {
    ($host:ty, $guest:ty) => {
        $crate::contract_cases! { @tests $host, $guest;
            both {
                a_name_that_lacks_is_refused_by_its_name
                what_the_gpu_offers_is_turned_on
                a_closed_door_refuses_a_thread_that_comes_back
                an_image_shows_once_the_gpu_has_drawn_it
                nothing_is_drawn_while_no_image_is_free
                nothing_runs_at_rest
                a_frame_that_changes_nothing_leaves_the_one_before
                times_are_kept_and_the_time_asleep_counts
                a_new_size_and_scale_wait_for_the_image_in_flight
                two_screens_keep_their_own_rate_and_scale
                too_costly_an_interface_loses_effects_then_its_rate
                the_guests_work_is_timed_without_the_hosts
                a_panic_closes_its_interface_alone
                a_panic_while_dropping_is_counted
                a_fault_on_the_first_image_leaves_the_next_whole
                a_frame_said_drawn_that_was_not_submitted_is_a_fault
                a_submission_refused_makes_the_gpu_half_again
                a_gpu_that_always_refuses_closes_the_interface
                a_device_lost_at_rest_is_replaced
                a_device_lost_in_a_draw_is_replaced
                a_device_lost_with_an_image_in_flight_is_replaced
                a_drawing_that_hangs_the_gpu_twice_closes_its_interface
                a_loss_told_while_the_gpu_works_for_another_counts_too
                memory_refused_once_anywhere_closes_nothing
                a_second_refusal_in_a_row_closes_the_interface
                a_device_found_lacking_closes_every_interface_at_once
                a_question_refused_by_a_failure_is_told
                a_lending_refused_twice_in_a_row_closes_every_interface
                an_interface_closes_with_an_image_in_flight
                a_press_begun_too_early_grants_nothing
                a_press_grants_the_item_that_was_chosen_though_the_list_moves
                nothing_but_a_press_grants
            }
            on_a_task {
                a_call_past_its_limit_that_returns_lets_interfaces_open_again
                a_call_that_never_returns_leaves_the_host_running
                a_device_lost_as_an_interface_prepares_is_no_refusal
                a_question_asked_after_a_loss_stays_open
                a_question_refused_by_a_lending_is_told
                a_fault_of_an_interface_closed_meanwhile_is_answered
            }
        }
    };
    (@tests $host:ty, $guest:ty; both { $($both:ident)* } on_a_task { $($task:ident)* }) => {
        mod inline {
            #[allow(unused_imports, reason = "the types may be named by their paths")]
            use super::*;
            $(#[test]
            fn $both() {
                $crate::cases::$both::<$host, $guest>($crate::cases::Way::Inline);
            })*
        }
        mod on_a_task {
            #[allow(unused_imports, reason = "the types may be named by their paths")]
            use super::*;
            $(#[test]
            fn $both() {
                $crate::cases::$both::<$host, $guest>($crate::cases::Way::OnATask);
            })*
            $(#[test]
            fn $task() {
                $crate::cases::$task::<$host, $guest>();
            })*
        }
    };
}

/// Where the host calls the guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "a call is made by the host's thread or by another"
)]
pub enum Way {
    /// On the host's own thread.
    Inline,
    /// On a task beside it.
    OnATask,
}

/// How a case's host is made.
#[derive(Clone, Debug)]
pub struct Setup {
    /// Where it calls the guest.
    pub way: Way,
    /// Whether its clock is the machine's, rather than one that [`HostInCase::run`] alone moves.
    pub real_clock: bool,
    /// What its GPU offers.
    pub offered: TurnedOn,
    /// How long a call may take before the guest is given up.
    pub limit: Duration,
    /// How long the GPU may work on one image.
    pub budget: Duration,
}

/// A screen, as an interface on it sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// The time between two of its images.
    pub period: Duration,
    /// The interface's size on it.
    pub size: Size,
    /// How many pixels make a logical one, each way.
    pub scale: f64,
}

/// What a target shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// The image.
    pub image: u64,
    /// Its layout.
    pub layout: Layout,
    /// Its size.
    pub size: Size,
    /// Its scale.
    pub scale: f64,
    /// The image of the screen's that it first showed at.
    pub since: Instant,
}

/// What a host did, counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// The images of its own screen that it composed for itself ([`HostInCase::draw_itself`]).
    pub own_frames: u64,
    /// The times that its loop woke.
    pub wakes: u64,
    /// The submissions of the guest's that reached the queue, counted below the door.
    pub submissions: u64,
    /// The guest's images that exist.
    pub images: usize,
    /// The images left behind with a lost device that a stuck guest still holds.
    pub leaked: usize,
    /// The times that it told the person that uwui was given up, that an interface closed after a
    /// failure, or that a failure refused a question. One message may tell of several at once, and tells
    /// of an interface that closes with its question.
    pub told: usize,
    /// The panics that it caught, those that the guest told as it dropped an interface included.
    pub panics: usize,
}

/// What became of a question asked to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "a question is open, granted or refused"
)]
pub enum Verdict {
    /// It waits for the person.
    Open,
    /// The person granted this item.
    Granted(u64),
    /// Nothing is granted, and the question is over.
    Refused,
}

/// Why no interface opened.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotOpened {
    /// The GPU lacks what the guest requires. The host goes on without hosted interfaces.
    Lacking(Lacking),
    /// The guest was given up, and has not come back.
    GivenUp,
}

/// A host, as a case drives it: its calls to the guest are its own, by the contract.
pub trait HostInCase<G: Guest>: Sized {
    /// A host that has called nothing yet, and makes its guest by `make` as the first interface opens,
    /// on the thread that will call it.
    fn new(setup: Setup, make: impl FnOnce() -> G + Send + 'static) -> Self;

    /// The host's clock.
    fn now(&self) -> Instant;
    /// Lets `span` pass, and does what is due meanwhile.
    fn run(&mut self, span: Duration);
    /// The machine sleeps for `span`: the clock counts it, and nothing runs.
    fn sleep(&mut self, span: Duration);
    /// Changes how long a call may take, the one in progress included ([`Setup::limit`]).
    fn set_limit(&mut self, limit: Duration);

    /// Opens an interface on `screen`, `open` being the guest's own call for it.
    ///
    /// # Errors
    ///
    /// [`NotOpened`]: nothing was called.
    fn open(
        &mut self,
        screen: Screen,
        open: impl FnOnce(&mut G, Target) + Send + 'static,
    ) -> Result<Target, NotOpened>;
    /// Makes a call of the guest's own API about `target`, as an event is given.
    fn tell(&mut self, target: Target, call: impl FnOnce(&mut G) + Send + 'static);
    /// Changes the screen of `target`.
    fn change_screen(&mut self, target: Target, screen: Screen);
    /// Closes `target`.
    fn close(&mut self, target: Target);
    /// Closes all, takes the device back and drops the guest: nothing of theirs is left.
    fn end(&mut self);

    /// What `target` shows, none before its first image and once it closed.
    fn shown(&self, target: Target) -> Option<Shown>;
    /// Whether `target` is open.
    fn is_open(&self, target: Target) -> bool;
    /// What the host did.
    fn counts(&self) -> Counts;
    /// What it measured the GPU to work on the last image of `target` that showed.
    fn measured(&self, target: Target) -> Option<Duration>;

    /// Has the host draw its own part of the screen at each image, or stop.
    fn draw_itself(&mut self, draws: bool);
    /// Gives the queue work of the host's own.
    fn work_itself(&mut self, takes: Duration);
    /// Has each of the guest's submissions take the GPU this long.
    fn gpu_takes(&mut self, takes: Duration);
    /// Holds the guest's work back on the queue, or lets it go on.
    fn hold_gpu(&mut self, held: bool);
    /// Has the GPU never finish the next frame of `target`, on this device and on the `devices - 1` that
    /// follow: nothing after it is done either, until the device is [lost](Self::lose_device).
    fn hang_gpu(&mut self, target: Target, devices: u32);
    /// Has the driver refuse the guest's next submissions, `times` of them.
    fn refuse_submissions(&mut self, refusal: Refusal, times: u32);
    /// The device is lost, and another takes its place.
    fn lose_device(&mut self);

    /// Asks the person something through `target`.
    fn ask(&mut self, target: Target);
    /// What became of the last question of `target`'s.
    fn verdict(&self, target: Target) -> Option<Verdict>;
    /// The person ends, now, a press that began at `began`, on what the guest answers to `choose`.
    fn press(
        &mut self,
        target: Target,
        began: Instant,
        choose: impl FnOnce(&mut G) -> Choice + Send + 'static,
    );
    /// The person refuses.
    fn refuse(&mut self, target: Target);
    /// The program that asked ends.
    fn asker_ends(&mut self, target: Target);
    /// The session locks.
    fn lock(&mut self);
}

/// A guest, as a case drives it. What it does is what a program's interface may do. It requires at least
/// one name, or a version, that a GPU may lack.
pub trait GuestInCase: Guest + 'static {
    /// A guest that counts in `held` the objects that it has on the device.
    fn new(held: Held) -> Self;
    /// Opens an interface: a list of items, one of which is chosen, that wants a frame.
    fn open(&mut self, target: Target);
    /// Has the interface do `act`.
    fn act(&mut self, target: Target, act: Act);
    /// The item that is chosen, and the interface's layout.
    fn chosen(&self, target: Target) -> Choice;
    /// Has the device lack memory, `skipped` allocations later, for `times` of them. The first allocation
    /// of a lending is made in [`Guest::lend`].
    fn refuse_memory(&mut self, skipped: u32, times: u32);
}

/// What a press chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The item, by a number that stays its own as the list moves.
    pub item: u64,
    /// The interface's layout as the press reaches it, before it changes anything. No frame may show it
    /// yet.
    pub layout: Layout,
}

/// What a case has an interface do.
#[derive(Clone, Debug)]
#[expect(
    clippy::exhaustive_enums,
    reason = "each guest does all that a case asks"
)]
pub enum Act {
    /// Something changes that moves no box: it wants a frame.
    Change,
    /// An interactive box moves.
    Move,
    /// An item comes above the others.
    AddItem,
    /// It wants a frame, at this time or after.
    DrawAt(Instant),
    /// It asks for a frame that changes nothing.
    AskForNothing,
    /// It moves at every image, or stops.
    KeepMoving(bool),
    /// It fails, once, at this moment.
    Fail(Failure, Moment),
}

/// How an interface fails.
#[derive(Clone, Debug)]
#[expect(
    clippy::exhaustive_enums,
    reason = "each guest fails in every way that a case asks"
)]
pub enum Failure {
    /// It panics.
    Panic,
    /// The GPU refuses it something.
    Fault(Fault),
    /// It leaves its submission out, and says that it drew.
    Swallow,
    /// It does not return before the gate opens.
    Stall(Gate),
}

/// When an interface fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "each guest fails at every moment that a case asks"
)]
pub enum Moment {
    /// In the event that says so.
    AtOnce,
    /// In its next preparation, before it submits.
    AsItPrepares,
    /// In its next draw, before it submits.
    BeforeSubmission,
    /// In its next draw, once it submitted.
    AfterSubmission,
    /// As it closes: a panic is one of its parts', which the guest counts; else it stalls.
    AsItCloses,
    /// In the next release of its GPU half, where it can only stall.
    AsItReleases,
}

/// How many objects a guest has on the device. Its clones are one count.
#[derive(Clone, Debug, Default)]
pub struct Held(Arc<AtomicUsize>);

impl Held {
    /// How many there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.0.load(Ordering::Acquire)
    }

    /// One more, until what is given back is dropped.
    #[must_use]
    pub fn one(&self) -> HeldObject {
        self.0.fetch_add(1, Ordering::AcqRel);
        HeldObject(self.clone())
    }
}

/// An object that a guest has on the device.
#[derive(Debug)]
pub struct HeldObject(Held);

impl Drop for HeldObject {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// What holds a call until a case lets it go. Its clones are one gate, closed at first.
#[derive(Clone, Debug, Default)]
pub struct Gate(Arc<(Mutex<GateState>, Condvar)>);

#[derive(Debug, Default)]
struct GateState {
    open: bool,
    reached: bool,
}

impl Gate {
    /// Waits, without end, until the gate opens.
    pub fn wait(&self) {
        let (state, changed) = &*self.0;
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        state.reached = true;
        while !state.open {
            state = changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether a call came to it.
    #[must_use]
    pub fn is_reached(&self) -> bool {
        self.0
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .reached
    }

    /// Opens after `span` of the machine's time, whatever becomes of the case: a host that waits for the
    /// call then fails, where it would hang.
    pub fn open_after(&self, span: Duration) {
        let gate = self.clone();
        thread::spawn(move || {
            thread::sleep(span);
            gate.open();
        });
    }

    /// Lets go what waits, and what comes.
    pub fn open(&self) {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner).open = true;
        self.0.1.notify_all();
    }
}
