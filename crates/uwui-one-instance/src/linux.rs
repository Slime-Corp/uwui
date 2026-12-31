//! Linux: the program's name on the bus of the session, which one start holds, and the calls by which the others give it what
//! they were given, those of a desktop's launcher
//! ([`org.freedesktop.Application`](https://specifications.freedesktop.org/desktop-entry-spec/latest/dbus.html)).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::time::{ClockId, clock_gettime};
use uwui_dbus::{
    BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, ConnectionError, Kind, Message, NO_REPLY_EXPECTED,
    Variant,
};
use uwui_system::linux::{Bus, Conversation};
use uwui_system::{ActivationToken, Identity, System};

use crate::{Alone, Claim, Patience, Start};

const APPLICATION: &str = "org.freedesktop.Application";

/// What a start of uwui's adds to the launcher's own call: the version of what it gives, then that, a [`Given`].
const GIVEN: &str = "uwui-start";
const VERSION: u32 = 1;

/// The arguments and the folder as the system has them, bytes, empty for no folder; then the moment, on the clock of the
/// machine, from which the start no longer waits: taken later, it would be opened twice.
type Given = (Vec<Vec<u8>>, Vec<u8>, u64);

/// How long before a start stops waiting the first one stops taking it: far above what the rest of the program's step takes, after
/// which the answer goes, and what it takes to come back.
const MARGIN: Duration = Duration::from_secs(1);

/// The most that the starts that wait for the program to take them cost, as [`Start::cost`] counts; one more is refused. A person
/// who opens a thousand files at once stays far below.
const WAITING: usize = 8 << 20;

/// How many times a start asks again after a first that left, which a hostile program could do without end.
const TRIES: u32 = 32;

const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
const NOT_SUPPORTED: &str = "org.freedesktop.DBus.Error.NotSupported";
const INVALID: &str = "org.freedesktop.DBus.Error.InvalidArgs";
const TOO_MANY: &str = "org.freedesktop.DBus.Error.LimitsExceeded";
/// The bus's own error for a program that left before it answered, which this one says too as it stops being the first.
const NO_REPLY: &str = "org.freedesktop.DBus.Error.NoReply";
/// The bus's errors for a program that is there no longer.
const GONE: [&str; 4] = [
    NO_REPLY,
    // Of a program that runs without being the first any longer.
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];

/// What the program and its conversation with the bus share.
#[derive(Default)]
struct Shared {
    /// What became of the claim, once it is known.
    claimed: Cell<Option<Claimed>>,
    /// Whether another start runs, as the bus said.
    another_runs: Cell<bool>,
    /// The program waits no more for the claim, or takes no more starts.
    closed: Cell<bool>,
    /// The conversation is over: no more start comes.
    over: Cell<bool>,
    waiting: RefCell<VecDeque<Call>>,
    /// The calls of the starts that the program took, answered as its loop has it speak, once it goes on: a program that ends in the
    /// very turn where it took one leaves it its place.
    taken: RefCell<Vec<Message>>,
    waker: RefCell<Option<Waker>>,
}

#[derive(Clone, Copy)]
enum Claimed {
    First,
    Given,
    Alone(Alone),
}

/// A start that waits for the program to take it.
struct Call {
    start: Start,
    until: Option<u64>,
    /// The call to answer, without what it held; none where it wants no answer.
    call: Option<Message>,
}

pub(crate) struct Starts {
    shared: Rc<Shared>,
}

pub(crate) fn claim(system: &System, start: Start, patience: Patience) -> Claim {
    let begun = Instant::now();
    let shared = Rc::new(Shared::default());
    system.converse(Instance {
        name: system.identity().clone(),
        start,
        until: moment().saturating_add(nanoseconds(patience.first.saturating_sub(MARGIN))),
        state: State::Claiming(0),
        tries: 0,
        shared: Rc::clone(&shared),
    });
    let claimed = loop {
        if let Some(claimed) = shared.claimed.take() {
            break claimed;
        }
        let (patience, why) = if shared.another_runs.get() {
            (patience.first, Alone::Unanswered)
        } else {
            (patience.system, Alone::Unavailable)
        };
        let left = patience.saturating_sub(begun.elapsed());
        if left.is_zero() {
            shared.closed.set(true);
            // It may read at last what was awaited, and tells the bus otherwise that it gives up.
            system.read();
            break shared.claimed.take().unwrap_or(Claimed::Alone(why));
        }
        wait(system, left);
        system.read();
    };
    match claimed {
        Claimed::First => {
            shared.closed.set(false);
            Claim::First(crate::Starts(Starts { shared }))
        }
        Claimed::Given => Claim::Given,
        Claimed::Alone(why) => Claim::Alone(why),
    }
}

/// Sleeps until the bus says something, `left` at most.
fn wait(system: &System, left: Duration) {
    let left = system.due().map_or(left, |due| due.min(left));
    let left = Timespec::try_from(left).ok();
    // An end before time, by a signal, only has the caller look again; the descriptor is the bus's own, open.
    let _ = match system.watched() {
        Some((socket, writes)) => {
            let mut flags = PollFlags::IN;
            flags.set(PollFlags::OUT, writes);
            poll(&mut [PollFd::new(&*socket, flags)], left.as_ref())
        }
        None => poll(&mut [], left.as_ref()),
    };
}

/// Now, on the clock that every program of the machine reads alike, and that a suspend stops as it stops their waits.
fn moment() -> u64 {
    let now = clock_gettime(ClockId::Monotonic);
    nanoseconds(Duration::try_from(now).unwrap_or_default())
}

fn nanoseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

impl Starts {
    pub(crate) fn poll_next(&mut self, context: &mut Context<'_>) -> Poll<Option<Start>> {
        self.shared.leave_out_the_late();
        if let Some(call) = self.shared.waiting.borrow_mut().pop_front() {
            self.shared.taken.borrow_mut().extend(call.call);
            return Poll::Ready(Some(call.start));
        }
        if self.shared.over.get() {
            return Poll::Ready(None);
        }
        *self.shared.waker.borrow_mut() = Some(context.waker().clone());
        Poll::Pending
    }
}

impl Shared {
    /// Forgets the starts that wait no more: they run by themselves.
    fn leave_out_the_late(&self) {
        let mut waiting = self.waiting.borrow_mut();
        let before = waiting.len();
        // The clock is read for a start alone.
        if before > 0 {
            let now = moment();
            waiting.retain(|call| call.until.is_none_or(|until| now < until));
            let late = before - waiting.len();
            if late > 0 {
                tracing::debug!(
                    late,
                    "other starts of the program wait no more: they are left out"
                );
            }
        }
    }
}

impl Drop for Starts {
    /// The program goes on without being the first, or ends: at the next read, the starts that wait try again, and one takes
    /// the name.
    fn drop(&mut self) {
        self.shared.closed.set(true);
    }
}

impl std::fmt::Debug for Starts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Starts")
            .field("waiting", &self.shared.waiting.borrow().len())
            .finish_non_exhaustive()
    }
}

/// The program's conversation with the bus, from the claim of its name to the end.
struct Instance {
    name: Identity,
    start: Start,
    /// When this start no longer waits, on the clock of [`moment`].
    until: u64,
    state: State,
    /// How many times it claimed the name.
    tries: u32,
    shared: Rc<Shared>,
}

/// What it awaits, by the serial of its last call; 0 is no call's.
enum State {
    /// The name, asked of the bus.
    Claiming(u32),
    /// Who holds it.
    Finding(u32),
    /// That one's answer: another program could send one too.
    Giving { call: u32, holder: String },
    /// The next starts.
    First,
}

impl Instance {
    fn claim(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        // To fail at once rather than wait in the name's queue, and never to give it up to who asks.
        const DO_NOT_QUEUE: u32 = 4;
        self.tries += 1;
        let body = Body::new((self.name.as_str(), DO_NOT_QUEUE))?;
        self.state = State::Claiming(bus.send(&to_bus("RequestName", body))?);
        Ok(())
    }

    /// Whether the claim ends with `claimed`.
    fn ends(&self, claimed: Claimed) -> bool {
        self.shared.claimed.set(Some(claimed));
        !matches!(claimed, Claimed::First)
    }

    /// Goes on with `next`, or ends where the bus takes nothing.
    fn go_on(
        &mut self,
        bus: &mut Bus,
        next: impl FnOnce(&mut Self, &mut Bus) -> Result<(), ConnectionError>,
    ) -> bool {
        match next(self, bus) {
            Ok(()) => false,
            Err(error) => {
                tracing::warn!(%error, "the bus cannot be asked whether the program runs already");
                self.ends(Claimed::Alone(Alone::Unavailable))
            }
        }
    }

    /// The first left: this one asks for its place.
    fn try_again(&mut self, bus: &mut Bus) -> bool {
        if self.tries == TRIES {
            tracing::warn!("the program's name is held again and again by one that leaves");
            return self.ends(Claimed::Alone(Alone::Refused));
        }
        self.go_on(bus, Self::claim)
    }

    /// The bus's answer to the claim of the name.
    fn hear_claim(&mut self, answer: &Message, bus: &mut Bus) -> bool {
        match answer.body::<(u32,)>() {
            Ok((1,)) if answer.kind == Kind::MethodReturn => {
                self.state = State::First;
                self.ends(Claimed::First)
            }
            Ok((3,)) if answer.kind == Kind::MethodReturn => {
                self.shared.another_runs.set(true);
                self.go_on(bus, |this, bus| {
                    let body = Body::new((this.name.as_str(),))?;
                    this.state = State::Finding(bus.send(&to_bus("GetNameOwner", body))?);
                    Ok(())
                })
            }
            _ => {
                let name = answer.error_name.as_deref();
                tracing::warn!(name, "the bus does not give the program its name");
                self.ends(Claimed::Alone(Alone::Unavailable))
            }
        }
    }

    /// The bus's answer about who holds the name.
    fn hear_holder(&mut self, answer: &Message, bus: &mut Bus) -> bool {
        let Ok((holder,)) = answer.body::<(String,)>() else {
            return self.try_again(bus);
        };
        if answer.kind == Kind::Error {
            return self.try_again(bus);
        }
        if !self.start.is_bounded() {
            return self.ends(Claimed::Alone(Alone::TooLong));
        }
        self.go_on(bus, |this, bus| {
            let body = Body::new((this.platform_data(),))?;
            let path = path_of(&this.name);
            let activate = Message::method_call(&holder, &path, APPLICATION, "Activate", body);
            let call = bus.send(&activate)?;
            this.state = State::Giving { call, holder };
            Ok(())
        })
    }

    fn platform_data(&self) -> HashMap<String, Variant> {
        let bytes = |argument: &OsString| argument.as_bytes().to_vec();
        let folder = self.start.folder.as_ref();
        let given: Given = (
            self.start.arguments.iter().map(bytes).collect(),
            folder.map_or_else(Vec::new, |folder| folder.as_os_str().as_bytes().to_vec()),
            self.until,
        );
        let given = Variant::new((VERSION, Variant::new(given)));
        let mut data = HashMap::from([(GIVEN.to_owned(), given)]);
        if let Some(token) = self.start.token.text() {
            for name in ["activation-token", "desktop-startup-id"] {
                data.insert(name.to_owned(), Variant::new(token));
            }
        }
        data
    }

    /// The answer of the start that runs, or the bus's in its place.
    fn hear_first(&mut self, answer: &Message, bus: &mut Bus) -> bool {
        if answer.kind == Kind::MethodReturn {
            return self.ends(Claimed::Given);
        }
        let name = answer.error_name.as_deref().unwrap_or_default();
        if GONE.contains(&name) {
            return self.try_again(bus);
        }
        tracing::warn!(name, "what holds the program's name takes no other start");
        self.ends(Claimed::Alone(Alone::Refused))
    }

    /// Takes `call`, which another start or a launcher made of this one.
    fn hear_call(&self, call: &Message, bus: &mut Bus) {
        let refused = match read(call) {
            Ok((start, until)) if !self.shared.closed.get() => {
                self.shared.leave_out_the_late();
                let mut waiting = self.shared.waiting.borrow_mut();
                let held: usize = waiting.iter().map(|call| call.start.cost()).sum();
                if held + start.cost() <= WAITING {
                    waiting.push_back(Call {
                        start,
                        until,
                        call: wants_answer(call).then(|| hollow(call)),
                    });
                    if let Some(waker) = &*self.shared.waker.borrow() {
                        bus.wake_after(waker.clone());
                    }
                    return;
                }
                Message::error(call, TOO_MANY, "too many starts wait already")
            }
            Ok(_) => gone(call),
            Err((name, why)) => Message::error(call, name, why),
        };
        tracing::debug!(
            name = refused.error_name,
            "a call to the program is refused"
        );
        if wants_answer(call)
            && let Err(error) = bus.send(&refused)
        {
            tracing::debug!(%error, "a call to the program is not answered");
        }
    }
}

impl Conversation for Instance {
    fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        self.claim(bus)
    }

    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
        let answers = |call: u32| {
            matches!(message.kind, Kind::MethodReturn | Kind::Error)
                && message.reply_serial == Some(call)
        };
        let from = |name: &str| message.sender.as_deref() == Some(name);
        match &self.state {
            State::Claiming(call) if answers(*call) && from(BUS_NAME) => {
                self.hear_claim(message, bus)
            }
            State::Finding(call) if answers(*call) && from(BUS_NAME) => {
                self.hear_holder(message, bus)
            }
            State::Giving { call, holder }
                if answers(*call)
                    && (from(holder) || (from(BUS_NAME) && message.kind == Kind::Error)) =>
            {
                self.hear_first(message, bus)
            }
            State::First if message.kind == Kind::MethodCall => {
                self.hear_call(message, bus);
                false
            }
            _ => false,
        }
    }

    fn left(&mut self, _: &str, _: &mut Bus) -> bool {
        false
    }

    fn is_given_up(&mut self, bus: Option<&mut Bus>) -> bool {
        // A claim won as its wait ended is one: the program is told so.
        let won = matches!(self.shared.claimed.get(), Some(Claimed::First));
        if won || !self.shared.closed.get() {
            return false;
        }
        // The bus may give the name yet to one that waits for it no more.
        let named = matches!(self.state, State::Claiming(1..) | State::First);
        if let (true, Some(bus)) = (named, bus) {
            // Before the answers, so that the name is free as they come.
            let released = release(&self.name).and_then(|release| bus.send(&release).map(drop));
            let waiting = self.shared.waiting.take().into_iter();
            let taken = self.shared.taken.take().into_iter();
            let left = taken.chain(waiting.filter_map(|call| call.call));
            let told = left.map(|call| bus.send(&gone(&call)).map(drop));
            if let Err(error) = std::iter::once(released)
                .chain(told)
                .collect::<Result<(), _>>()
            {
                tracing::debug!(%error, "the bus is not told that the program takes no more starts");
            }
        }
        true
    }

    fn serves(&self, path: &str) -> bool {
        matches!(self.state, State::First) && path == path_of(&self.name)
    }

    fn has_to_speak(&self) -> bool {
        self.shared.closed.get() || !self.shared.taken.borrow().is_empty()
    }

    fn speak(&mut self, bus: &mut Bus) {
        // It leaves its place to them, at the next read.
        if self.shared.closed.get() {
            return;
        }
        for call in self.shared.taken.take() {
            if let Err(error) = bus.send(&Message::method_return(&call, Body::empty())) {
                tracing::warn!(%error, "another start of the program is not told that it was taken: it runs too");
            }
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.shared.over.set(true);
        if self.shared.claimed.get().is_none() && !self.shared.closed.get() {
            let lost = Claimed::Alone(Alone::Unavailable);
            self.shared.claimed.set(Some(lost));
        }
        // Their own starts lost the bus too, and run by themselves.
        self.shared.waiting.borrow_mut().clear();
        if let Some(waker) = self.shared.waker.take() {
            waker.wake();
        }
    }
}

/// What `call` gives, or the error that answers it and why.
fn read(call: &Message) -> Result<(Start, Option<u64>), (&'static str, &'static str)> {
    let is_ours = call
        .interface
        .as_deref()
        .is_none_or(|name| name == APPLICATION);
    let unreadable = |_| (INVALID, "its arguments do not read");
    let (addresses, mut data) = match call.member.as_deref() {
        Some("Activate") if is_ours => {
            let (data,) = call
                .body::<(HashMap<String, Variant>,)>()
                .map_err(unreadable)?;
            (Vec::new(), data)
        }
        Some("Open") if is_ours => call
            .body::<(Vec<String>, HashMap<String, Variant>)>()
            .map_err(unreadable)?,
        _ => return Err((UNKNOWN_METHOD, "the program has no such method")),
    };
    let token = ["activation-token", "desktop-startup-id"]
        .into_iter()
        .filter_map(|name| data.remove(name)?.into_inner::<String>())
        .map(ActivationToken::new)
        .find(|token| token.text().is_some())
        .unwrap_or_default();
    let mut start = Start {
        arguments: addresses.into_iter().map(OsString::from).collect(),
        folder: None,
        token,
    };
    let mut until = None;
    if let Some(given) = data.remove(GIVEN) {
        let (version, given) = given
            .into_inner::<(u32, Variant)>()
            .ok_or((INVALID, "what the start gives does not read"))?;
        if version != VERSION {
            return Err((
                NOT_SUPPORTED,
                "the start gives another version than this one reads",
            ));
        }
        let (arguments, folder, moment) = given
            .into_inner::<Given>()
            .ok_or((INVALID, "what the start gives does not read"))?;
        start
            .arguments
            .extend(arguments.into_iter().map(OsString::from_vec));
        start.folder =
            Some(PathBuf::from(OsString::from_vec(folder))).filter(|each| each.is_absolute());
        until = Some(moment);
    }
    if !start.is_bounded() {
        return Err((TOO_MANY, "it gives too much"));
    }
    // What no program is ever started with.
    let folder = start.folder.iter().map(|folder| folder.as_os_str());
    let mut texts = start
        .arguments
        .iter()
        .map(OsString::as_os_str)
        .chain(folder);
    if texts.any(|text| text.as_bytes().contains(&0)) {
        return Err((INVALID, "an argument holds a zero"));
    }
    Ok((start, until))
}

/// The object that the program answers by: its name, as a path.
fn path_of(name: &Identity) -> String {
    format!("/{}", name.as_str().replace('.', "/").replace('-', "_"))
}

fn to_bus(member: &str, body: Body) -> Message {
    Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, member, body)
}

/// Gives `name` back to the bus.
fn release(name: &Identity) -> Result<Message, ConnectionError> {
    let mut call = to_bus("ReleaseName", Body::new((name.as_str(),))?);
    // An answer would only wake the program.
    call.flags |= NO_REPLY_EXPECTED;
    Ok(call)
}

/// The error that has the start that made `call` claim the name.
fn gone(call: &Message) -> Message {
    Message::error(call, NO_REPLY, "the program takes no more starts")
}

fn wants_answer(call: &Message) -> bool {
    call.flags & NO_REPLY_EXPECTED == 0
}

/// `call` without what it holds: what an answer needs of it.
fn hollow(call: &Message) -> Message {
    let mut hollow = Message::method_call("", "", "", "", Body::empty());
    hollow.serial = call.serial;
    hollow.sender.clone_from(&call.sender);
    hollow
}

#[cfg(test)]
mod tests;
