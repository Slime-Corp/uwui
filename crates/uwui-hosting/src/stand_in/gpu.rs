//! A GPU that is simulated: one queue, which only counts how long its work takes, and the door to it.

use std::collections::BTreeSet;
use std::ffi::{c_char, c_void};
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use uwui_types::time::Instant;

use super::clock::Clock;
use crate::device::{LentGpu, TurnedOn};
use crate::door::{CommandBuffer, Door, Refusal, Submission};

/// The `VkDevice` of every stand-in's: a number that no driver gives, so that [`StandInGuest`](super::StandInGuest)
/// knows it from a real one.
pub const DEVICE: u64 = u64::MAX;

/// The simulated GPU. Its clones are one GPU.
#[derive(Clone, Debug)]
pub(super) struct Gpu {
    clock: Clock,
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    /// What the doors were given, in the order of the doors.
    doors: Vec<Lending>,
    /// How long each submission of the guest's takes.
    takes: Duration,
    /// Whether the guest's work is held back, as by a semaphore that nothing signals.
    held: bool,
    /// Whether the GPU is on work without end, which only the loss of its device stops.
    hung: bool,
    /// When the queue has done all that it was given.
    busy_until: Instant,
    /// What the driver answers to the guest's next submissions, in place of taking them, and to how many.
    refuses: Option<(Refusal, u32)>,
    /// The submissions of the guest's that the driver took.
    taken: u64,
    images: BTreeSet<u64>,
    next_image: u64,
}

/// What passed by one door.
#[derive(Debug, Default)]
struct Lending {
    closed: bool,
    /// Whether its device was lost.
    lost: bool,
    work: Vec<Work>,
}

/// A submission: how long it takes, and when it is done, if nothing holds it back.
#[derive(Clone, Copy, Debug)]
struct Work {
    takes: Duration,
    done: Option<Instant>,
}

impl State {
    /// When work that takes `takes`, given `now`, is done.
    fn run(&mut self, now: Instant, takes: Duration) -> Instant {
        self.busy_until = self.busy_until.max(now) + takes;
        self.busy_until
    }
}

impl Gpu {
    pub(super) fn new(clock: Clock) -> Self {
        Self {
            clock,
            state: Arc::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The device, lent with a door of its own.
    pub(super) fn lend(&self, turned_on: TurnedOn) -> (LentGpu, Arc<StandInDoor>) {
        let mut state = self.state();
        state.doors.push(Lending::default());
        let door = Arc::new(StandInDoor {
            gpu: self.clone(),
            lending: state.doors.len() - 1,
        });
        let gpu = LentGpu {
            get_instance_proc_addr: no_function,
            instance: DEVICE,
            physical_device: DEVICE,
            device: DEVICE,
            queue_family: 0,
            turned_on,
            door: door.clone(),
        };
        (gpu, door)
    }

    pub(super) fn make_image(&self) -> u64 {
        let mut state = self.state();
        state.next_image += 1;
        let image = state.next_image;
        state.images.insert(image);
        image
    }

    pub(super) fn destroy_image(&self, image: u64) {
        let there = self.state().images.remove(&image);
        assert!(there, "the image {image} was destroyed twice");
    }

    /// Leaves an image behind, with the lost device that it is on.
    pub(super) fn leave_image(&self, image: u64) {
        self.state().images.remove(&image);
    }

    /// How many images there are, but for those left behind.
    pub(super) fn images(&self) -> usize {
        self.state().images.len()
    }

    pub(super) fn taken(&self) -> u64 {
        self.state().taken
    }

    pub(super) fn takes(&self, takes: Duration) {
        self.state().takes = takes;
    }

    /// Runs work of the host's own, which takes `takes`.
    pub(super) fn own_work(&self, takes: Duration) {
        let now = self.clock.now();
        self.state().run(now, takes);
    }

    pub(super) fn refuse(&self, refusal: Refusal, times: u32) {
        self.state().refuses = Some((refusal, times));
    }

    /// The next work has no end. Gives whether the GPU was not on such work already.
    pub(super) fn hang(&self) -> bool {
        !mem::replace(&mut self.state().hung, true)
    }

    /// Holds the guest's work back, or lets it go on.
    pub(super) fn hold(&self, held: bool) {
        let now = self.clock.now();
        let mut state = self.state();
        state.held = held;
        if held || state.hung {
            return;
        }
        let mut busy_until = state.busy_until.max(now);
        for work in state.doors.iter_mut().flat_map(|lending| &mut lending.work) {
            if work.done.is_none() {
                busy_until += work.takes;
                work.done = Some(busy_until);
            }
        }
        state.busy_until = busy_until;
    }

    /// The device is lost: the GPU does nothing more of what it was given.
    pub(super) fn lose(&self) {
        let now = self.clock.now();
        let mut state = self.state();
        state.busy_until = now;
        state.hung = false;
        for lending in &mut state.doors {
            lending.lost = true;
        }
    }
}

/// The stand-in host's door to its simulated queue.
#[derive(Clone, Debug)]
pub struct StandInDoor {
    gpu: Gpu,
    /// Which of the simulated GPU's lendings it is of.
    lending: usize,
}

impl StandInDoor {
    pub(super) fn close(&self) {
        self.gpu.state().doors[self.lending].closed = true;
    }

    pub(super) fn is_closed(&self) -> bool {
        self.gpu.state().doors[self.lending].closed
    }

    /// When the work up to `number` is done: a time that may be past, or none while it is held back.
    pub(super) fn done_at(&self, number: Submission) -> Option<Instant> {
        let state = self.gpu.state();
        let lending = &state.doors[self.lending];
        if lending.lost || number.0 == 0 {
            return Some(Instant::ZERO);
        }
        lending.work.get(place(number))?.done
    }

    /// How long the GPU worked on what follows `after` up to `number`: neither what it did before nor
    /// what it was waiting for.
    pub(super) fn time_of(&self, after: Submission, number: Submission) -> Duration {
        let state = self.gpu.state();
        let work = &state.doors[self.lending].work;
        work[count(after)..count(number)]
            .iter()
            .map(|work| work.takes)
            .sum()
    }
}

/// How many submissions there are up to `number`.
fn count(number: Submission) -> usize {
    usize::try_from(number.0).expect("a number of submissions fits memory")
}

fn place(number: Submission) -> usize {
    count(number) - 1
}

impl Door for StandInDoor {
    fn submit(&self, _commands: &[CommandBuffer]) -> Result<Submission, Refusal> {
        let now = self.gpu.clock.now();
        let mut state = self.gpu.state();
        if state.doors[self.lending].closed {
            return Err(Refusal::Closed);
        }
        if state.doors[self.lending].lost {
            return Err(Refusal::DeviceLost);
        }
        if let Some((refusal, left)) = &mut state.refuses
            && *left > 0
        {
            *left -= 1;
            return Err(*refusal);
        }
        let takes = state.takes;
        let done = if state.held || state.hung {
            None
        } else {
            Some(state.run(now, takes))
        };
        state.taken += 1;
        let work = &mut state.doors[self.lending].work;
        work.push(Work { takes, done });
        Ok(Submission(work.len() as u64))
    }

    fn last(&self) -> Submission {
        Submission(self.gpu.state().doors[self.lending].work.len() as u64)
    }

    fn reached(&self, number: Submission) -> bool {
        let now = self.gpu.clock.now();
        self.done_at(number).is_some_and(|done| done <= now)
    }
}

/// A `vkGetInstanceProcAddr` that finds nothing.
extern "system" fn no_function(
    _instance: *mut c_void,
    _name: *const c_char,
) -> Option<unsafe extern "system" fn()> {
    None
}
