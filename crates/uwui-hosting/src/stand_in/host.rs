//! The stand-in for the compositor.
//!
//! One loop, [`HostInCase::run`], goes from one thing due to the next: an image of a screen's, work that
//! the GPU ends, a limit that passes. It polls nothing, so that what wakes it can be counted. What it
//! owes the guest waits in a queue, [`Todo`], for the call before it to end and for the GPU.

mod calls;
mod driven;
mod interface;

use std::collections::{BTreeMap, VecDeque};
use std::mem;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use uwui_types::color::ColorDescription;
use uwui_types::time::Instant;

use super::clock::Clock;
use super::gpu::{Gpu, StandInDoor};
use super::pace::Pace;
use super::runner::{Ended, Job, Reply, Runner};
use crate::cases::{Choice, Counts, Setup, Shown, Verdict};
use crate::device::GpuHalf;
use crate::door::{Door, Submission};
use crate::guest::{Answer, Fault, Frame, Guest, Prepared, Target, TargetId, check_answer};
use crate::image::{Alpha, Contents, Format, LentImage};
use calls::{Busy, Doing, Drawing, Todo, Told};
use interface::{Flying, Image, Interface, Showing, image_after};

/// The images of a target: one on the screen, one that the guest draws into.
const IMAGES: usize = 2;
/// The time between two images of the host's own.
const OWN_PERIOD: Duration = Duration::from_millis(10);
/// What a failure counts for: a loss told to one while the GPU worked for another counts half.
pub(super) const FAILURE: u32 = 2;
const FORMAT: Format = Format::Bgra8;

/// A host that composes nothing, and keeps the contract as a compositor does.
pub struct StandInHost<G: Guest + 'static> {
    setup: Setup,
    clock: Clock,
    gpu: Gpu,
    guest: GuestState<G>,
    /// What is owed to the guest, in order.
    todo: VecDeque<Todo<G>>,
    /// The call in progress, on a task.
    busy: Option<Busy>,
    lending: Option<Lending>,
    /// Whether the device is lost, and not replaced yet.
    device_lost: bool,
    /// The images that go with the lost device.
    lost_images: Vec<u64>,
    interfaces: BTreeMap<TargetId, Interface>,
    /// The images of the interfaces that left the screen, until the guest drops them.
    closing: BTreeMap<TargetId, Vec<u64>>,
    questions: BTreeMap<TargetId, Verdict>,
    /// The interfaces whose next frame has no end on the GPU, and on how many devices.
    hangs: BTreeMap<TargetId, u32>,
    last_target: u32,
    /// The guest was given up, and has not come back.
    given_up: Option<GivenUp>,
    /// When it last drew its own part of the screen, if it does.
    draws_itself: Option<Instant>,
    counts: Counts,
}

/// The guest, made as the first interface opens.
enum GuestState<G> {
    ToMake(Box<dyn FnOnce() -> G + Send>),
    Made(Runner<G>),
    Ended,
}

/// The device lent, from the call that lends it to the one that takes it back.
#[derive(Debug)]
struct Lending {
    door: Arc<StandInDoor>,
    /// Whether the guest took it, and nothing failed since.
    works: bool,
    /// What the door took and the GPU may not have finished: for which interface, up to which number.
    given: Vec<(Target, Submission)>,
}

/// What a guest that was given up may still use, until it comes back.
#[derive(Debug, Default)]
struct GivenUp {
    /// Those that it still has open.
    targets: Vec<Target>,
    images: Vec<u64>,
}

impl<G: Guest + 'static> StandInHost<G> {
    /// Does all that is owed and can be done now.
    fn work(&mut self) {
        loop {
            if self.busy.is_some() {
                // Under a clock moved by hand, a call ends in the instant that it was made.
                let within = self.clock.is_real().then_some(Duration::ZERO);
                let GuestState::Made(runner) = &mut self.guest else {
                    return;
                };
                let Some(end) = runner.wait(within) else {
                    return;
                };
                self.ended(end);
            } else if self.todo.front().is_some_and(|todo| self.can_do(todo)) {
                let todo = self.todo.pop_front().expect("it was just seen");
                self.start(todo);
            } else {
                return;
            }
        }
    }

    /// Whether `todo` can be done now.
    fn can_do(&self, todo: &Todo<G>) -> bool {
        self.can_do_from(todo)
            .is_some_and(|at| at <= self.clock.now())
    }

    /// When `todo` can be done, if nothing holds it back: once the GPU is done with what it
    /// drops.
    fn can_do_from(&self, todo: &Todo<G>) -> Option<Instant> {
        match todo {
            Todo::Release | Todo::Close(_) => match &self.lending {
                Some(lending) => lending.door.done_at(lending.door.last()),
                None => Some(Instant::ZERO),
            },
            _ => Some(Instant::ZERO),
        }
    }

    fn start(&mut self, todo: Todo<G>) {
        match todo {
            Todo::Release => {
                if self.lending.is_some() {
                    self.call(Doing::Release, |guest| {
                        guest.release(GpuHalf::FIRST);
                        Reply::Done
                    });
                }
            }
            Todo::Lend => self.lend(),
            Todo::Open(target, open) => self.tell(Doing::Open(target), open),
            Todo::Tell(target, tell) if self.is_open_in_guest(target) => {
                self.tell(Doing::Tell(target), tell);
            }
            Todo::Prepare(target) if self.is_open_in_guest(target) && self.works() => {
                self.call(Doing::Prepare(target), move |guest| {
                    Reply::Prepared(guest.prepare(target))
                });
            }
            Todo::Ask(target) if self.is_open_in_guest(target) => {
                self.call(Doing::Ask(target), move |guest| {
                    Reply::Asked(guest.next(target))
                });
            }
            Todo::Press(target, began, choose) if self.is_open_in_guest(target) => {
                self.call(Doing::Press(target, began), |guest| {
                    Reply::Chose(choose(guest))
                });
            }
            Todo::Close(target) => self.call(Doing::Close(target), move |guest| {
                Reply::Closed(guest.close(target))
            }),
            // What is owed to an interface that closed meanwhile, or that the device lent again prepares.
            Todo::Tell(..) | Todo::Prepare(_) | Todo::Ask(_) | Todo::Press(..) => {}
        }
    }

    fn works(&self) -> bool {
        self.lending.as_ref().is_some_and(|lending| lending.works)
    }

    fn is_open_in_guest(&self, target: Target) -> bool {
        self.interfaces
            .get(&target.id)
            .is_some_and(|interface| interface.opened)
    }

    fn tell(&mut self, what: Doing, tell: Told<G>) {
        self.call(what, |guest| {
            tell(guest);
            Reply::Done
        });
    }

    fn lend(&mut self) {
        if self.lending.is_some() || self.interfaces.is_empty() {
            return;
        }
        let offered = &self.setup.offered;
        let turned_on = G::needs()
            .turned_on(offered)
            .expect("an interface opened, so that nothing lacks");
        let (gpu, door) = self.gpu.lend(turned_on);
        self.lending = Some(Lending {
            door,
            works: false,
            given: Vec::new(),
        });
        self.call(Doing::Lend, |guest| {
            Reply::Lent(guest.lend(GpuHalf::FIRST, gpu))
        });
    }

    fn call(&mut self, what: Doing, job: impl FnOnce(&mut G) -> Reply + Send + 'static) {
        let GuestState::Made(runner) = &mut self.guest else {
            unreachable!("nothing is owed to a guest before it is made, nor after its end");
        };
        self.busy = Some(Busy {
            what,
            since: self.clock.now(),
        });
        let job: Job<G> = Box::new(job);
        if let Some(end) = runner.call(job) {
            self.ended(end);
        }
    }

    /// The call in progress ended.
    fn ended(&mut self, end: Ended) {
        let busy = self.busy.take().expect("a call ends once");
        if let Some(given_up) = self.given_up.take() {
            // It came back: what it still holds goes, and interfaces may open again.
            self.lost_images.extend(given_up.images);
            let dropped = match busy.what {
                Doing::Close(target) => Some(target),
                _ => None,
            };
            let left = given_up
                .targets
                .into_iter()
                .filter(|target| Some(*target) != dropped);
            self.todo.extend(left.map(Todo::Close));
            if matches!(busy.what, Doing::Release) {
                self.released();
            } else {
                self.todo.push_back(Todo::Release);
            }
            if end.is_err() {
                self.counts.panics += 1;
            }
            return;
        }
        if let (Some(target), Some(lending)) = (busy.what.target(), &mut self.lending) {
            let (door, given) = (&lending.door, &mut lending.given);
            given.retain(|(_, last)| !door.reached(*last));
            if !door.reached(door.last())
                && given.last().is_none_or(|(_, last)| *last < door.last())
            {
                given.push((target, door.last()));
            }
        }
        let door = self.lending.as_ref().map(|lending| lending.door.clone());
        if let (Some(target), Some(door)) = (busy.what.target(), &door)
            && let Some(interface) = self.interfaces.get_mut(&target.id)
        {
            interface.last = door.last();
        }
        match (busy.what, end) {
            (what, Err(_panic)) => self.panicked(what),
            (Doing::Release, _) => self.released(),
            (Doing::Lend, Ok(Reply::Lent(Ok(())))) => {
                if let Some(lending) = &mut self.lending {
                    // A device lost meanwhile is taken back already.
                    lending.works = !self.device_lost;
                }
                let open = self
                    .interfaces
                    .values()
                    .filter(|interface| interface.opened);
                self.todo
                    .extend(open.map(|interface| Todo::Prepare(interface.target)));
            }
            (Doing::Lend, Ok(Reply::Lent(Err(fault)))) => {
                let targets: Vec<_> = self.interfaces.values().map(|open| open.target).collect();
                self.failed(&targets, &fault);
            }
            (Doing::Open(target), _) => {
                if let Some(interface) = self.interfaces.get_mut(&target.id) {
                    interface.opened = true;
                }
                self.todo.push_back(Todo::Prepare(target));
            }
            (Doing::Prepare(target), Ok(Reply::Prepared(answer))) => match answer {
                Ok(Prepared::More) => self.todo.push_back(Todo::Prepare(target)),
                Ok(Prepared::Ready) => {
                    if let Some(interface) = self.interfaces.get_mut(&target.id) {
                        interface.ready =
                            self.lending.as_ref().is_some_and(|lending| lending.works);
                    }
                    self.todo.push_back(Todo::Ask(target));
                }
                Err(fault) => self.failed(&[target], &fault),
            },
            (Doing::Ask(target), Ok(Reply::Asked(next))) => {
                if let Some(interface) = self.interfaces.get_mut(&target.id) {
                    interface.wants = next;
                }
            }
            (Doing::Press(target, began), Ok(Reply::Chose(choice))) => {
                self.pressed(target, began, choice);
                self.todo.push_back(Todo::Ask(target));
            }
            (Doing::Close(target), Ok(Reply::Closed(panicked))) => {
                self.counts.panics += panicked;
                self.closed(target);
            }
            (Doing::Draw(target, drawing), Ok(Reply::Drew(answer))) => {
                let door = door.expect("a draw has a device");
                let answer = check_answer(drawing.before, &*door, answer);
                self.drew(target, drawing, answer);
            }
            (what, _) => {
                if let Some(target) = what.target() {
                    self.todo.push_back(Todo::Ask(target));
                }
            }
        }
    }

    /// Draws `id` at `now`, into new images if its own are stale.
    fn draw(&mut self, id: TargetId, now: Instant) {
        let door = self
            .lending
            .as_ref()
            .expect("a draw has a device")
            .door
            .clone();
        let interface = self
            .interfaces
            .get_mut(&id)
            .expect("a draw has an interface");
        let screen = interface.screen;
        if interface.stale {
            interface.stale = false;
            interface.set.0 += 1;
            // What shows stays until the new set does. What was drawn and never showed goes with the rest.
            let old = interface.free.drain(..);
            let old = old.chain(interface.flying.drain(..).map(|flying| flying.image));
            interface.leaving.extend(old.map(|image| image.image));
            interface.free = (0..IMAGES)
                .map(|_| Image {
                    image: self.gpu.make_image(),
                    set: interface.set,
                    screen,
                    contents: Contents::Undefined,
                })
                .collect();
        }
        let image = interface.free.remove(0);
        let shows_at = image_after(now, screen.period);
        interface.drawn_for = Some(shows_at);
        let frame = Frame {
            image: LentImage {
                image: image.image,
                set: image.set,
                size: screen.size,
                scale: screen.scale,
                format: FORMAT,
                color: ColorDescription::SRGB,
                alpha: Alpha::MultipliesEncoded,
                contents: image.contents,
            },
            shows_at,
            effects: interface.pace.effects,
        };
        let target = interface.target;
        if let Some(devices) = self.hangs.get_mut(&id)
            && *devices > 0
            && self.gpu.hang()
        {
            *devices -= 1;
        }
        let drawing = Drawing {
            image,
            shows_at,
            before: door.last(),
        };
        self.call(Doing::Draw(target, drawing), move |guest| {
            Reply::Drew(guest.draw(target, &frame))
        });
    }

    fn drew(&mut self, target: Target, drawing: Drawing, answer: Result<Answer, Fault>) {
        let Some(interface) = self.interfaces.get_mut(&target.id) else {
            // It left the screen meanwhile: its image goes once the guest dropped it.
            self.closing
                .entry(target.id)
                .or_default()
                .push(drawing.image.image);
            // Its fault is the device's still, which the others draw on.
            if let Err(fault) = answer
                && !self.device_lost
            {
                self.failed(&[], &fault);
            }
            return;
        };
        let mut image = drawing.image;
        if self.device_lost {
            self.lost_images.push(image.image);
            return;
        }
        let door = &self.lending.as_ref().expect("a draw has a device").door;
        match answer {
            Ok(Answer::Drawn { submission, layout }) => {
                image.contents = Contents::Kept;
                interface.owed = false;
                interface.flying.push_back(Flying {
                    image,
                    door: door.clone(),
                    after: drawing.before,
                    submission,
                    shown: Shown {
                        image: image.image,
                        layout,
                        size: image.screen.size,
                        scale: image.screen.scale,
                        since: drawing.shows_at,
                    },
                });
            }
            Ok(Answer::Unchanged) => interface.free.insert(0, image),
            Err(fault) => {
                image.contents = Contents::Undefined;
                interface.free.push(image);
                self.failed(&[target], &fault);
                return;
            }
        }
        for image in interface.leaving.drain(..) {
            self.gpu.destroy_image(image);
        }
        self.todo.push_back(Todo::Ask(target));
    }

    /// Shows what the GPU has drawn of `id`.
    fn show(&mut self, id: TargetId) {
        let now = self.clock.now();
        let interface = self.interfaces.get_mut(&id).expect("what shows is open");
        while let Some(flying) = interface.flying.pop_front_if(|flying| {
            flying.shown.since <= now && flying.door.reached(flying.submission)
        }) {
            let cost = flying.door.time_of(flying.after, flying.submission);
            interface.measured = Some(cost);
            interface.failed = 0;
            interface.pace.cost(cost, now);
            interface.standing.showed(flying.shown.layout, now);
            let showing = Showing {
                image: flying.image,
                shown: Shown {
                    since: now,
                    ..flying.shown
                },
            };
            if let Some(before) = interface.showing.replace(showing) {
                if before.image.set == interface.set {
                    interface.free.push(before.image);
                } else {
                    // The guest dropped its set as it first drew into this one.
                    self.gpu.destroy_image(before.image.image);
                }
            }
        }
    }

    /// The GPU refused something in a call about `targets`: the GPU half is made again.
    fn failed(&mut self, targets: &[Target], fault: &Fault) {
        // Once the door is closed, the guest is refused by the host, not by the GPU.
        let closed = self
            .lending
            .as_ref()
            .is_some_and(|lending| lending.door.is_closed());
        let mut to_blame: Vec<_> = targets.iter().map(|target| (*target, FAILURE)).collect();
        if closed {
            to_blame.clear();
        } else if *fault == Fault::DeviceLost
            && let Some(at_work) = self.gpu_works_for()
        {
            // The loss is told to the first who calls, who most often did not cause it.
            to_blame.retain(|(target, _)| *target != at_work);
            to_blame
                .iter_mut()
                .for_each(|(_, weight)| *weight = FAILURE / 2);
            to_blame.push((at_work, FAILURE));
        }
        if *fault == Fault::DeviceLost {
            self.lose();
        }
        self.lend_again();
        for target in targets {
            if let Some(interface) = self.interfaces.get_mut(&target.id) {
                interface.owed = true;
            }
        }
        if !closed && matches!(fault, Fault::Lacking(_)) {
            // The device would lack it again, for every interface.
            let open = Vec::from_iter(self.interfaces.values().map(|open| open.target));
            for target in open {
                self.close_failed(target);
            }
        }
        for (target, weight) in to_blame {
            self.blame(target, weight);
        }
        // Once the door is closed, the loss that closed it has refused what was open then.
        if !closed {
            let all = *fault == Fault::DeviceLost;
            self.refuse_failed(|id| all || targets.iter().any(|target| target.id == id));
        }
    }

    /// The interface whose work the GPU is on: the oldest that it has not finished.
    fn gpu_works_for(&self) -> Option<Target> {
        let lending = self.lending.as_ref()?;
        let in_call = self.busy.as_ref().and_then(|busy| busy.what.target());
        let in_call = in_call.map(|target| (target, lending.door.last()));
        let mut given = lending.given.iter().copied().chain(in_call);
        let unfinished = given.find(|(_, last)| !lending.door.reached(*last));
        unfinished.map(|(target, _)| target)
    }

    /// Something failed by `target`'s own, wholly or perhaps: at the second whole failure in a row, it
    /// closes.
    fn blame(&mut self, target: Target, weight: u32) {
        if let Some(interface) = self.interfaces.get_mut(&target.id) {
            interface.failed += weight;
            if interface.failed >= 2 * FAILURE {
                self.close_failed(target);
            }
        }
    }

    /// A call panicked: its interface closes, and the GPU half is made again.
    fn panicked(&mut self, what: Doing) {
        self.counts.panics += 1;
        let concerned = match &what {
            Doing::Release | Doing::Lend => {
                self.interfaces.values().map(|open| open.target).collect()
            }
            what => Vec::from_iter(what.target()),
        };
        match what {
            Doing::Release => self.released(),
            Doing::Close(target) => self.closed(target),
            Doing::Draw(target, drawing) => {
                if let Some(interface) = self.interfaces.get_mut(&target.id) {
                    interface.leaving.push(drawing.image.image);
                } else {
                    self.closing
                        .entry(target.id)
                        .or_default()
                        .push(drawing.image.image);
                }
            }
            _ => {}
        }
        self.lend_again();
        for target in concerned {
            self.close_failed(target);
        }
    }

    /// Takes the device back, and lends it again: before all else that is owed.
    fn lend_again(&mut self) {
        for interface in self.interfaces.values_mut() {
            interface.ready = false;
            interface.forget_contents();
        }
        if let Some(lending) = &mut self.lending {
            lending.works = false;
            lending.door.close();
        }
        self.todo
            .retain(|todo| !matches!(todo, Todo::Release | Todo::Lend | Todo::Prepare(_)));
        self.todo.push_front(Todo::Lend);
        self.todo.push_front(Todo::Release);
    }

    /// The guest has nothing on the device any more.
    fn released(&mut self) {
        self.lending = None;
        for image in self.lost_images.drain(..) {
            self.gpu.destroy_image(image);
        }
        self.device_lost = false;
        for interface in self.interfaces.values_mut() {
            // The numbers of the next door start again.
            interface.last = Submission::default();
        }
    }

    /// The device is lost, with all that is on it.
    fn lose(&mut self) {
        self.device_lost = true;
        self.gpu.lose();
        for interface in self.interfaces.values_mut() {
            interface.stale = true;
            interface.standing.hid();
            self.lost_images.extend(interface.take_images());
        }
        if self.given_up.is_some() {
            self.device_lost = false;
            self.leave_device();
        } else if self.lending.is_none() {
            self.released();
        }
    }

    /// Leaves the lost device behind with its images, which the guest given up may still use: nobody waits
    /// for it, and another takes its place.
    fn leave_device(&mut self) {
        let given_up = self
            .given_up
            .as_mut()
            .expect("a guest that came back is released");
        self.counts.leaked += given_up.images.len();
        for image in given_up.images.drain(..) {
            self.gpu.leave_image(image);
        }
    }

    /// Closes an interface that failed, and tells the person: nobody asked for it.
    fn close_failed(&mut self, target: Target) {
        if self.interfaces.contains_key(&target.id) {
            self.counts.told += 1;
        }
        self.start_closing(target);
    }

    /// Takes the interface from the screen, and closes it once the GPU is done with it.
    fn start_closing(&mut self, target: Target) {
        self.answer(target, Verdict::Refused);
        if let Some(mut interface) = self.interfaces.remove(&target.id) {
            // What it was owed is not any more, its opening included.
            self.todo.retain(|todo| todo.target() != Some(target));
            self.closing.insert(target.id, interface.take_images());
            self.todo.push_front(Todo::Close(target));
        }
    }

    /// The guest dropped the interface.
    fn closed(&mut self, target: Target) {
        for image in self.closing.remove(&target.id).unwrap_or_default() {
            self.gpu.destroy_image(image);
        }
    }

    /// Gives an answer to the question of `target`'s, if it still waits for one.
    fn answer(&mut self, target: Target, verdict: Verdict) {
        if let Some(open @ Verdict::Open) = self.questions.get_mut(&target.id) {
            *open = verdict;
        }
    }

    /// Refuses the questions that a failure concerns, and tells the person, in one message. Those whose
    /// interface closed are refused already, and told of with it.
    fn refuse_failed(&mut self, concerned: impl Fn(TargetId) -> bool) {
        let mut refused = false;
        for (id, question) in &mut self.questions {
            if *question == Verdict::Open && concerned(*id) {
                *question = Verdict::Refused;
                refused = true;
            }
        }
        self.counts.told += usize::from(refused);
    }

    fn refuse_all(&mut self) {
        for question in self.questions.values_mut() {
            if *question == Verdict::Open {
                *question = Verdict::Refused;
            }
        }
    }

    fn pressed(&mut self, target: Target, began: Instant, choice: Choice) {
        let interface = self.interfaces.get(&target.id);
        if interface.is_some_and(|interface| interface.standing.grants(began, choice.layout)) {
            self.answer(target, Verdict::Granted(choice.item));
        }
    }

    /// The call in progress passed its limit: the guest may do nothing more, and the host goes on.
    fn give_up(&mut self) {
        let mut given_up = GivenUp::default();
        if let Some(Busy {
            what: Doing::Draw(_, drawing),
            ..
        }) = &self.busy
        {
            given_up.images.push(drawing.image.image);
        }
        if let Some(lending) = &mut self.lending {
            lending.works = false;
            lending.door.close();
        }
        self.refuse_all();
        self.todo.clear();
        for interface in mem::take(&mut self.interfaces).values_mut() {
            given_up.targets.push(interface.target);
            given_up.images.extend(interface.take_images());
        }
        for (id, images) in mem::take(&mut self.closing) {
            given_up.targets.push(Target {
                id,
                gpu: GpuHalf::FIRST,
            });
            given_up.images.extend(images);
        }
        given_up.images.append(&mut self.lost_images);
        self.counts.told += 1;
        self.given_up = Some(given_up);
        if mem::take(&mut self.device_lost) {
            self.leave_device();
        }
    }

    /// Whether nothing is owed to the guest, nor in progress.
    fn is_idle(&self) -> bool {
        self.busy.is_none() && self.todo.is_empty()
    }

    /// When the next image of `interface` is to be drawn, at `now` at the earliest.
    fn draws_from(&self, interface: &Interface, now: Instant) -> Option<Instant> {
        let lending = self.lending.as_ref().filter(|lending| lending.works)?;
        let ready = interface.ready && self.is_idle();
        ready.then(|| interface.draws_from(now, &lending.door))?
    }

    /// The first thing that is due, which may be late.
    fn next_due(&self, now: Instant) -> Option<Instant> {
        let own = self.draws_itself.map(|last| image_after(last, OWN_PERIOD));
        let shows = self.interfaces.values().filter_map(Interface::shows_from);
        let draws = self.interfaces.values();
        let draws = draws.filter_map(|interface| self.draws_from(interface, now));
        let blocked = self.todo.front().filter(|_| self.busy.is_none());
        let blocked = blocked.and_then(|todo| self.can_do_from(todo));
        let limit = self.passes_limit();
        shows
            .chain(draws)
            .chain(own)
            .chain(blocked)
            .chain(limit)
            .min()
    }

    /// When the call in progress passes its limit. Under a clock moved by hand, it takes no time.
    fn passes_limit(&self) -> Option<Instant> {
        let busy = self.busy.as_ref().filter(|_| self.given_up.is_none())?;
        Some(busy.since + self.setup.limit)
    }

    /// Does what is due at `now`.
    fn do_due(&mut self, now: Instant) {
        if let Some(last) = &mut self.draws_itself
            && image_after(*last, OWN_PERIOD) <= now
        {
            *last = now;
            self.counts.own_frames += 1;
        }
        let ids: Vec<_> = self.interfaces.keys().copied().collect();
        for id in &ids {
            if self.interfaces[id].shows_from().is_some_and(|at| at <= now) {
                self.show(*id);
            }
        }
        if self.passes_limit().is_some_and(|at| at <= now) {
            self.give_up();
        }
        for id in ids {
            let interface = self.interfaces.get(&id);
            let draws = interface.and_then(|interface| self.draws_from(interface, now));
            if draws.is_some_and(|at| at <= now) {
                self.draw(id, now);
                self.work();
            }
        }
    }

    /// Waits until `until`. Gives whether it waited to the end: a call that ends stops it.
    fn wait_until(&mut self, now: Instant, until: Instant) -> bool {
        let left = until - now;
        if !self.clock.is_real() {
            self.clock.advance(left);
            return true;
        }
        let end = match &mut self.guest {
            GuestState::Made(runner) if self.busy.is_some() => runner.wait(Some(left)),
            _ => {
                thread::sleep(left);
                None
            }
        };
        match end {
            Some(end) => {
                self.ended(end);
                false
            }
            None => true,
        }
    }
}
