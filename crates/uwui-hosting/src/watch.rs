//! What stands between the two sides in a test: it writes down each call, and checks at each that both
//! sides keep the contract.
//!
//! [`Watched`] is a guest around a guest, so that the same checks serve a real side and a stand-in.
//! What it finds is kept in its [`Record`] and never panics, since the host would catch it as the
//! guest's own.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use uwui_types::color::ColorDescription;
use uwui_types::time::Instant;

use crate::cases::Held;
use crate::device::{GpuHalf, LentGpu, Needs, TurnedOn};
use crate::door::{CommandBuffer, Door, Refusal, Submission};
use crate::guest::{Answer, Fault, Frame, Guest, Next, Prepared, Target, TargetId, check_answer};
use crate::image::{Alpha, Contents, Format, ImageNeeds, ImageSet, Size};

/// A call that ended, or a submission within one.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// [`Guest::lend`], with what was turned on.
    Lent(TurnedOn, Result<(), Fault>),
    /// [`Guest::prepare`].
    Prepared(TargetId, Result<Prepared, Fault>),
    /// [`Guest::next`].
    Asked(TargetId, Next),
    /// [`Guest::draw`], its answer checked by [`check_answer`].
    Drew(TargetId, Frame, Result<Answer, Fault>),
    /// [`Guest::close`].
    Closed(TargetId, usize),
    /// [`Guest::release`].
    Released,
    /// A call of the guest's own API, [`Watched::api`].
    Told(TargetId),
    /// A call that panicked.
    Panicked,
    /// What the guest gave the door.
    Submitted(Result<Submission, Refusal>),
}

/// What a watched guest did and was asked, shared with the test that reads it.
#[derive(Clone, Debug, Default)]
pub struct Record(Arc<Mutex<Kept>>);

#[derive(Debug, Default)]
struct Kept {
    events: Vec<Event>,
    broken: Vec<String>,
    /// The host's doors, one for each lending, the last lent.
    doors: Vec<Arc<dyn Door>>,
    lent: bool,
    /// Whether something failed since the last release.
    failed: bool,
    targets: BTreeMap<TargetId, Seen>,
    closed: BTreeSet<TargetId>,
    /// The thread of the call in progress, and for which target it is.
    inside: Option<ThreadId>,
    inside_of: Option<TargetId>,
}

/// What is known of a target.
#[derive(Debug, Default)]
struct Seen {
    ready: bool,
    set: Option<ImageSet>,
    /// What every image of the set is.
    kind: Option<(Size, f64, Format)>,
    /// Whether a frame of the set was drawn on the device lent.
    drawn: bool,
    /// Whether there was a fault since the last frame, so that the host owes another.
    owed: bool,
    images: HashMap<u64, Handed>,
    /// The last submission made in one of its calls.
    last: Submission,
    /// What it answered since the last call that may have changed it.
    asked: Option<Next>,
    shows_at: Instant,
}

/// What is known of an image.
#[derive(Clone, Copy, Debug)]
struct Handed {
    last: Submission,
    contents: Contents,
}

impl Record {
    /// All that happened, in order.
    #[must_use]
    pub fn events(&self) -> Vec<Event> {
        self.kept().events.clone()
    }

    /// The frames of `target` and what became of each.
    #[must_use]
    pub fn draws(&self, target: Target) -> Vec<(Frame, Result<Answer, Fault>)> {
        let kept = self.kept();
        let drew = kept.events.iter().filter_map(|event| match event {
            Event::Drew(id, frame, answer) if *id == target.id => {
                Some((frame.clone(), answer.clone()))
            }
            _ => None,
        });
        drew.collect()
    }

    /// The submissions that the doors took.
    #[must_use]
    pub fn submissions(&self) -> u64 {
        let kept = self.kept();
        let taken = kept
            .events
            .iter()
            .filter(|event| matches!(event, Event::Submitted(Ok(_))));
        taken.count() as u64
    }

    /// The host's doors, one for each lending.
    #[must_use]
    pub fn doors(&self) -> Vec<Arc<dyn Door>> {
        self.kept().doors.clone()
    }

    /// Each rule of the contract that a side broke, in words.
    #[must_use]
    pub fn broken(&self) -> Vec<String> {
        self.kept().broken.clone()
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kept {
    fn breaks(&mut self, rule: impl fmt::Display) {
        self.broken.push(rule.to_string());
    }

    /// Whether the GPU has finished `number`, at the door lent.
    fn reached(&self, number: Submission) -> bool {
        self.doors.last().is_none_or(|door| door.reached(number))
    }

    /// Something failed: no image holds anything any more.
    fn fails(&mut self) {
        self.failed = true;
        for seen in self.targets.values_mut() {
            for image in seen.images.values_mut() {
                image.contents = Contents::Undefined;
            }
        }
    }

    /// Checks what every call that draws or prepares asks.
    fn check_drawing(&mut self, call: &str, target: TargetId) {
        if !self.lent {
            self.breaks(format_args!("{call} of {target:?} without a device lent"));
        }
        if self.failed {
            self.breaks(format_args!(
                "{call} of {target:?} after a failure, before `release`"
            ));
        }
    }

    /// Checks the frame that the host gives.
    fn check_frame(&mut self, target: TargetId, frame: &Frame) {
        let mut broken = Vec::new();
        let image = &frame.image;
        let seen = self.targets.entry(target).or_default();
        if !seen.ready {
            broken.push("before it was prepared");
        }
        let new_set = seen.set != Some(image.set);
        let (last_of_target, asked) = (seen.last, seen.asked);
        if new_set {
            if seen.set.is_some_and(|before| before > image.set) {
                broken.push("into a set that was replaced");
            }
        } else if !seen.owed {
            match asked {
                None => broken.push("without asking `next` after the last call"),
                Some(Next::Never) => broken.push("that asked for none"),
                Some(Next::At(at)) if frame.shows_at < at => {
                    broken.push("before the time that it asked")
                }
                Some(Next::Now | Next::At(_)) => {}
            }
        }
        let kind = (image.size, image.scale, image.format);
        if !new_set && seen.kind != Some(kind) {
            broken.push("into a set of another size, scale or format");
        }
        seen.kind = Some(kind);
        if image.color != ColorDescription::SRGB || image.alpha != Alpha::MultipliesEncoded {
            broken.push("in colors that version 1 does not have");
        }
        // A frame of the set before, not shown yet, never does.
        if !new_set && frame.shows_at < seen.shows_at {
            broken.push("for a time before the last frame's");
        }
        seen.shows_at = frame.shows_at;
        let handed = seen.images.get(&image.image).copied().filter(|_| !new_set);
        let holds = handed.map_or(Contents::Undefined, |handed| handed.contents);
        if holds != image.contents {
            broken.push("into an image that does not hold what is said");
        }
        if new_set {
            seen.set = Some(image.set);
            seen.drawn = false;
            seen.owed = true;
            seen.images.clear();
        }
        if new_set && !self.reached(last_of_target) {
            broken.push("into a new set while the GPU draws into the old one");
        }
        if handed.is_some_and(|handed| !self.reached(handed.last)) {
            broken.push("into an image that the GPU still draws into");
        }
        for rule in broken {
            self.breaks(format_args!("a draw of {target:?} {rule}"));
        }
    }

    /// Writes down what a draw answered.
    fn drew(&mut self, target: TargetId, frame: Frame, answer: Result<Answer, Fault>) {
        let seen = self.targets.entry(target).or_default();
        match answer {
            Ok(Answer::Drawn { submission, .. }) => {
                seen.drawn = true;
                seen.owed = false;
                let drawn = Handed {
                    last: submission,
                    contents: Contents::Kept,
                };
                seen.images.insert(frame.image.image, drawn);
            }
            Ok(Answer::Unchanged) if !seen.drawn => {
                self.breaks(format_args!("{target:?} said unchanged for a first frame"));
            }
            Ok(Answer::Unchanged) => {}
            Err(_) => {
                seen.owed = true;
                self.fails();
            }
        }
        self.events.push(Event::Drew(target, frame, answer));
    }
}

/// A guest whose calls are written down and checked.
#[derive(Debug)]
pub struct Watched<G> {
    guest: G,
    record: Record,
    thread: ThreadId,
    held: Held,
}

impl<G> Watched<G> {
    /// Watches `guest`, made by this thread, into `record`. It counts in `held` what it has on the device.
    pub fn new(guest: G, record: Record, held: Held) -> Self {
        Self {
            guest,
            record,
            thread: thread::current().id(),
            held,
        }
    }

    /// A call of the guest's own API about `target`: an event, the interface that opens.
    pub fn api<R>(&mut self, target: Target, call: impl FnOnce(&mut G) -> R) -> R {
        let answer = self.call("a call of the guest's API", Some(target.id), call);
        self.record.kept().events.push(Event::Told(target.id));
        answer
    }

    /// Makes `call` on the guest, and writes down that it panics if it does.
    fn call<R>(
        &mut self,
        name: &'static str,
        target: Option<TargetId>,
        call: impl FnOnce(&mut G) -> R,
    ) -> R {
        let mut kept = self.record.kept();
        if thread::current().id() != self.thread {
            kept.breaks(format_args!(
                "{name} from another thread than the one that made the guest"
            ));
        }
        if target.is_some_and(|target| kept.closed.contains(&target)) {
            kept.breaks(format_args!("{name} of {target:?}, which is closed"));
        }
        if let Some(target) = target {
            kept.targets.entry(target).or_default().asked = None;
        }
        kept.inside = Some(thread::current().id());
        kept.inside_of = target;
        drop(kept);
        let _ends = Ends(&self.record);
        call(&mut self.guest)
    }
}

/// Writes down that a call ended.
struct Ends<'r>(&'r Record);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        let mut kept = self.0.kept();
        kept.inside = None;
        if thread::panicking() {
            kept.fails();
            kept.events.push(Event::Panicked);
        }
    }
}

impl<G> Drop for Watched<G> {
    fn drop(&mut self) {
        let mut kept = self.record.kept();
        if kept.lent {
            kept.breaks("the guest was dropped with the device lent");
        }
    }
}

impl<G: Guest> Guest for Watched<G> {
    fn needs() -> Needs {
        G::needs()
    }

    fn image_needs(format: Format) -> ImageNeeds {
        G::image_needs(format)
    }

    fn lend(&mut self, half: GpuHalf, mut gpu: LentGpu) -> Result<(), Fault> {
        let mut kept = self.record.kept();
        if kept.lent {
            kept.breaks("a device lent before the last one was released");
        }
        kept.lent = true;
        kept.doors.push(gpu.door.clone());
        drop(kept);
        gpu.door = Arc::new(WatchedDoor {
            door: gpu.door,
            record: self.record.clone(),
        });
        let turned_on = gpu.turned_on.clone();
        let answer = self.call("lend", None, |guest| guest.lend(half, gpu));
        let mut kept = self.record.kept();
        if answer.is_err() {
            kept.fails();
            for seen in kept.targets.values_mut() {
                seen.owed = true;
            }
        }
        kept.events.push(Event::Lent(turned_on, answer.clone()));
        answer
    }

    fn prepare(&mut self, target: Target) -> Result<Prepared, Fault> {
        self.record.kept().check_drawing("prepare", target.id);
        let answer = self.call("prepare", Some(target.id), |guest| guest.prepare(target));
        let mut kept = self.record.kept();
        let seen = kept.targets.entry(target.id).or_default();
        seen.ready = answer == Ok(Prepared::Ready);
        if answer.is_err() {
            seen.owed = true;
            kept.fails();
        }
        kept.events.push(Event::Prepared(target.id, answer.clone()));
        answer
    }

    fn next(&mut self, target: Target) -> Next {
        let answer = self.call("next", Some(target.id), |guest| guest.next(target));
        let mut kept = self.record.kept();
        kept.targets.entry(target.id).or_default().asked = Some(answer);
        kept.events.push(Event::Asked(target.id, answer));
        answer
    }

    fn draw(&mut self, target: Target, frame: &Frame) -> Result<Answer, Fault> {
        let mut kept = self.record.kept();
        kept.check_drawing("draw", target.id);
        kept.check_frame(target.id, frame);
        let door = kept.doors.last().cloned();
        drop(kept);
        let before = door.as_ref().map(|door| door.last()).unwrap_or_default();
        let answer = self.call("draw", Some(target.id), |guest| guest.draw(target, frame));
        let checked = match &door {
            Some(door) => check_answer(before, &**door, answer.clone()),
            None => answer.clone(),
        };
        self.record.kept().drew(target.id, frame.clone(), checked);
        answer
    }

    fn close(&mut self, target: Target) -> usize {
        let mut kept = self.record.kept();
        let last = kept.targets.remove(&target.id).unwrap_or_default().last;
        if !kept.reached(last) {
            kept.breaks(format_args!(
                "close of {:?} while the GPU draws it",
                target.id
            ));
        }
        drop(kept);
        let panicked = self.call("close", Some(target.id), |guest| guest.close(target));
        let mut kept = self.record.kept();
        kept.targets.remove(&target.id);
        kept.closed.insert(target.id);
        kept.events.push(Event::Closed(target.id, panicked));
        panicked
    }

    fn release(&mut self, half: GpuHalf) {
        let mut kept = self.record.kept();
        let last = kept
            .doors
            .last()
            .map(|door| door.last())
            .unwrap_or_default();
        if !kept.reached(last) {
            kept.breaks("release while the GPU works for the guest");
        }
        if !kept.lent {
            kept.breaks("release without a device lent");
        }
        drop(kept);
        self.call("release", None, |guest| guest.release(half));
        let left = self.held.count();
        let mut kept = self.record.kept();
        if left > 0 {
            kept.breaks(format_args!("release left {left} objects on the device"));
        }
        kept.lent = false;
        kept.failed = false;
        for seen in kept.targets.values_mut() {
            seen.ready = false;
            seen.drawn = false;
            // The next door's numbers start again.
            seen.last = Submission::default();
            for image in seen.images.values_mut() {
                image.last = Submission::default();
            }
        }
        kept.events.push(Event::Released);
    }
}

/// The host's door, as a watched guest has it.
#[derive(Debug)]
struct WatchedDoor {
    door: Arc<dyn Door>,
    record: Record,
}

impl Door for WatchedDoor {
    fn submit(&self, commands: &[CommandBuffer]) -> Result<Submission, Refusal> {
        let before = self.door.last();
        let answer = self.door.submit(commands);
        let mut kept = self.record.kept();
        match answer {
            Ok(number) if number.0 != before.0 + 1 || self.door.last() != number => {
                kept.breaks(format_args!("the door gave {number:?} after {before:?}"));
            }
            Err(_) if self.door.last() != before => {
                kept.breaks("the door's last number moved at a refusal");
            }
            _ => {}
        }
        match kept.inside {
            None => kept.breaks("the guest submitted outside a call"),
            Some(thread) if thread != thread::current().id() => {
                kept.breaks("the guest submitted from a thread of its own")
            }
            Some(_) => {}
        }
        if let (Some(target), Ok(number)) = (kept.inside_of, answer) {
            kept.targets.entry(target).or_default().last = number;
        }
        kept.events.push(Event::Submitted(answer));
        answer
    }

    fn last(&self) -> Submission {
        self.door.last()
    }

    fn reached(&self, number: Submission) -> bool {
        self.door.reached(number)
    }
}
