//! Who caused what a graph runs and holds: the person, the program itself, or an agent, from the most
//! trusted to the least.
//!
//! What runs has a cause, which it hands to all that it writes, makes and starts. What waits to run takes
//! the least trusted cause of all that was written since anything last ran: an observer that reads a source
//! for the first time followed no change of it, so that nothing told by the reads alone would do. What runs
//! for the program itself takes, as it reads, the cause of who wrote the value.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::nodes::{Kind, Memo, node, node_mut};
use super::thread::current;
use super::{Graph, Id};
use crate::action::Origin;

/// An [`Origin`], in the room that each value has for it: the higher, the less trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cause(u32);

impl Cause {
    pub(crate) const PERSON: Self = Self(0);
    pub(crate) const PROGRAM: Self = Self(1);
    /// The first agent of the graph's [`Causes::agents`], the others after it.
    const AGENTS: u32 = 2;

    pub(crate) fn is_agent(self) -> bool {
        self.0 >= Self::AGENTS
    }

    /// The least trusted of the two; of two agents, this one.
    pub(crate) fn least(self, other: Self) -> Self {
        if self.is_agent() || self.0 >= other.0 {
            self
        } else {
            other
        }
    }
}

/// Who wrote a value, and when: at which *moment*, a count of the tasks that the person's acts started and
/// of the times that they typed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Written {
    pub(crate) by: Cause,
    at: u32,
}

impl Written {
    /// By the person, at first.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self {
            by: Cause::PERSON,
            at: 0,
        }
    }

    /// `now` gives again the value that this wrote: an agent's is then another's, never the reverse.
    pub(crate) fn confirmed(&mut self, now: Self) {
        if self.by.is_agent() && !now.by.is_agent() {
            *self = now;
        }
    }
}

/// Whether the moment `at` is `other` or comes after it. The count starts again past its last.
fn no_earlier(at: u32, other: u32) -> bool {
    at.wrapping_sub(other) <= u32::MAX / 2
}

/// What runs now.
#[derive(Clone, Copy, Debug)]
struct Running {
    cause: Cause,
    /// When it began, for a task.
    began: Option<u32>,
    /// The last moment of what it read, for a memo.
    read: Option<u32>,
    /// Whether nothing named the cause: the host's own code runs.
    unnamed: bool,
}

impl Running {
    fn of(cause: Cause) -> Self {
        Self {
            cause,
            began: None,
            read: None,
            unnamed: false,
        }
    }
}

/// The causes of one graph.
#[derive(Default)]
pub(super) struct Causes {
    running: Cell<Option<Running>>,
    /// The least trusted cause of what was written, or made to wait, since an observer last ran.
    written: Cell<Option<Cause>>,
    /// That of the observers that run now, one after the other, until nothing waits.
    turn: Cell<Option<Cause>>,
    /// The least trusted cause of what was written and of the actions that the program took, since the last
    /// frame but one, and since the last: what its host's own code does is an answer to them.
    heard: Cell<Option<Cause>>,
    lately: Cell<Option<Cause>>,
    /// Whether a frame was drawn since the program last took its actions.
    drawn: Cell<bool>,
    /// The least trusted cause of what took away what still may be read.
    left: Cell<Option<Cause>>,
    moment: Cell<u32>,
    /// When the person last typed.
    typed: Cell<u32>,
    /// The sessions of the agents that caused anything, which a [`Cause`] names by their place: eight bytes
    /// each, for as long as the interface.
    agents: RefCell<Vec<u64>>,
}

/// Lowers what `cell` holds to `cause`, where that is less trusted.
fn lower(cell: &Cell<Option<Cause>>, cause: Cause) {
    cell.set(Some(cell.get().map_or(cause, |held| held.least(cause))));
}

/// Something that runs under a cause of its own. As it goes, by a panic too, the one before is back.
pub(crate) struct Acts {
    graph: Rc<Graph>,
    before: Option<Running>,
    /// The cause that it began under, where what ran before takes the one that it met since.
    tells: Option<Cause>,
}

impl Acts {
    /// The cause of what runs now, which what it read may have lowered.
    pub(super) fn cause(&self) -> Cause {
        self.graph.writer()
    }
}

impl Drop for Acts {
    fn drop(&mut self) {
        let causes = &self.graph.causes;
        let ended = causes.running.replace(self.before);
        if let (Some(began), Some(ended)) = (self.tells, ended)
            && ended.cause != began
        {
            causes.lower(ended.cause);
        }
    }
}

impl Causes {
    /// What runs now is as little trusted as `cause`, from now on.
    fn lower(&self, cause: Cause) {
        if let Some(mut running) = self.running.get() {
            running.cause = running.cause.least(cause);
            self.running.set(Some(running));
        }
    }

    /// What runs now read what was `written`.
    fn read(&self, written: Written) {
        let Some(mut running) = self.running.get() else {
            return;
        };
        if let Some(read) = running.read
            && no_earlier(written.at, read)
        {
            running.read = Some(written.at);
        }
        // What the person asks of a value is theirs, whoever wrote it, but in a task of theirs, which goes on
        // without them, one written since.
        let theirs = running.cause == Cause::PERSON
            && !(running.began).is_some_and(|began| no_earlier(written.at, began));
        if !theirs {
            running.cause = running.cause.least(written.by);
        }
        self.running.set(Some(running));
    }

    /// Something was written, or made to wait, by `cause`.
    fn note(&self, cause: Cause) {
        for cell in [&self.written, &self.heard, &self.lately] {
            lower(cell, cause);
        }
    }

    /// The next moment, now.
    fn next_moment(&self) -> u32 {
        self.moment.set(self.moment.get().wrapping_add(1));
        self.moment.get()
    }

    fn origin(&self, cause: Cause) -> Origin {
        match cause {
            Cause::PERSON => Origin::Person,
            Cause::PROGRAM => Origin::Program,
            Cause(agent) => {
                let session = self.agents.borrow()[(agent - Cause::AGENTS) as usize];
                Origin::Agent(session)
            }
        }
    }

    fn of(&self, origin: Origin) -> Cause {
        let session = match origin {
            Origin::Person => return Cause::PERSON,
            Origin::Program => return Cause::PROGRAM,
            Origin::Agent(session) => session,
        };
        let mut agents = self.agents.borrow_mut();
        let at = agents.iter().rposition(|&each| each == session);
        let at = at.unwrap_or_else(|| {
            agents.push(session);
            agents.len() - 1
        });
        Cause(u32::try_from(at).expect("fewer agents than a u32 counts") + Cause::AGENTS)
    }
}

impl Graph {
    // What runs.

    /// Has what runs from now on be of `cause`, until what this gives goes.
    pub(crate) fn acts(self: &Rc<Self>, origin: Origin) -> Acts {
        self.run_as(Running::of(self.causes.of(origin)))
    }

    /// The same, but for what an agent caused, which stays its own; what ran before goes on as this ends.
    pub(crate) fn acts_within(self: &Rc<Self>, origin: Origin) -> Acts {
        let mut named = Running::of(self.causes.of(origin));
        if let Some(running) = self.causes.running.get() {
            if running.cause.is_agent() {
                named = running;
            }
            named.began = running.began;
        }
        let mut acts = self.run_as(named);
        acts.tells = Some(named.cause);
        acts
    }

    /// The host's own code runs, in answer to what it heard; nothing where something runs already.
    pub(crate) fn acts_for_host(self: &Rc<Self>) -> Option<Acts> {
        let nothing = self.causes.running.get().is_none();
        nothing.then(|| {
            self.run_as(Running {
                unnamed: true,
                ..Running::of(self.writer())
            })
        })
    }

    /// `observer` takes its turn, under the least trusted cause of all that was written since anything last
    /// ran; what the program woke of itself, under that of what made it too.
    pub(crate) fn acts_in_turn(self: &Rc<Self>, observer: Id) -> Acts {
        let causes = &self.causes;
        if let Some(written) = causes.written.take() {
            lower(&causes.turn, written);
        }
        let turn = causes.turn.get().unwrap_or(Cause::PROGRAM);
        let made_by = match node(&self.slots.borrow(), observer).map(|node| &node.kind) {
            Some(Kind::Observer(observer)) => observer.by,
            _ => Cause::PROGRAM,
        };
        let cause = if turn == Cause::PROGRAM {
            turn.least(made_by)
        } else {
            turn
        };
        self.run_as(Running::of(cause))
    }

    /// A task that `cause` last left goes on, begun at the moment `began`. What comes after the person typed
    /// again answers them no more.
    pub(super) fn acts_in_task(self: &Rc<Self>, cause: Cause, began: u32) -> Acts {
        self.run_as(Running {
            began: Some(began),
            ..Running::of(self.task_cause(cause, began))
        })
    }

    /// The cause of a task from now on.
    pub(super) fn task_cause(&self, cause: Cause, began: u32) -> Cause {
        let late = self.causes.typed.get() != began && no_earlier(self.causes.typed.get(), began);
        if cause == Cause::PERSON && late {
            Cause::PROGRAM
        } else {
            cause
        }
    }

    /// A memo is worked out: for the program itself, but for what it reads.
    pub(super) fn acts_in_memo(self: &Rc<Self>) -> Acts {
        self.run_as(Running {
            read: Some(self.causes.moment.get().wrapping_sub(u32::MAX / 2)),
            ..Running::of(Cause::PROGRAM)
        })
    }

    fn run_as(self: &Rc<Self>, running: Running) -> Acts {
        Acts {
            graph: Rc::clone(self),
            before: self.causes.running.replace(Some(running)),
            tells: None,
        }
    }

    /// Who acts on the interface now: what its host does unasked by any, it does for the person, but where
    /// it builds in answer to an agent.
    pub(crate) fn actor(&self) -> Origin {
        match self.causes.running.get() {
            Some(running) if !running.unnamed || running.cause.is_agent() => {
                self.causes.origin(running.cause)
            }
            _ => Origin::Person,
        }
    }

    /// Who causes what is written now.
    pub(super) fn writer(&self) -> Cause {
        let running = self.causes.running.get().map(|running| running.cause);
        running
            .or(self.causes.heard.get())
            .unwrap_or(Cause::PROGRAM)
    }

    /// Who causes what is written, made or sent now, for one who knows no graph.
    pub(crate) fn cause(&self) -> Origin {
        self.causes.origin(self.writer())
    }

    /// Who causes what is written now, by what another interface runs too.
    fn writer_here(self: &Rc<Self>) -> Cause {
        match current() {
            Some(running) if !Rc::ptr_eq(&running, self) => self.causes.of(running.cause()),
            _ => self.writer(),
        }
    }

    /// What runs now met what `origin` caused, a message of its: it goes on as no more trusted.
    pub(crate) fn meets(&self, origin: Origin) {
        self.causes.lower(self.causes.of(origin));
    }

    // What is written and read.

    /// That something is written now, by what runs.
    pub(crate) fn written_now(self: &Rc<Self>) -> Written {
        Written {
            by: self.writer_here(),
            at: self.causes.moment.get(),
        }
    }

    /// Something waits because of what runs now.
    pub(crate) fn note(self: &Rc<Self>) {
        self.causes.note(self.writer_here());
    }

    /// What runs now read what was `written` in this graph.
    pub(crate) fn read(self: &Rc<Self>, written: Written) {
        match current() {
            Some(running) if !Rc::ptr_eq(&running, self) => {
                let by = running.causes.of(self.causes.origin(written.by));
                // The moments of another graph count something else: as if written now.
                let at = running.causes.moment.get();
                running.causes.read(Written { by, at });
            }
            _ => self.causes.read(written),
        }
    }

    /// Who wrote what the source `id` holds.
    pub(super) fn written(&self, id: Id) -> Option<Written> {
        match &node(&self.slots.borrow(), id)?.kind {
            Kind::Signal { written, .. } => Some(*written),
            Kind::Memo(memo) => Some(memo.written),
            _ => None,
        }
    }

    /// What `id`, a signal, holds was written now, by what runs.
    pub(super) fn wrote(self: &Rc<Self>, id: Id) {
        self.set_written(id, self.written_now());
    }

    /// The same, for a part of it: of the program and of who wrote it before, the least trusted did.
    pub(super) fn wrote_in_part(self: &Rc<Self>, id: Id) {
        let mut now = self.written_now();
        if now.by == Cause::PROGRAM
            && let Some(before) = self.written(id)
        {
            now.by = now.by.least(before.by);
        }
        self.set_written(id, now);
    }

    pub(super) fn set_written(&self, id: Id, now: Written) {
        if let Some(Kind::Signal { written, .. }) =
            node_mut(&mut self.slots.borrow_mut(), id).map(|node| &mut node.kind)
        {
            *written = now;
        }
    }

    /// The memo `memo` was worked out by what `acts` ran.
    pub(super) fn worked_out(memo: &mut Memo, acts: &Acts) {
        let running = acts.graph.causes.running.get();
        if let Some(Running {
            cause,
            read: Some(at),
            ..
        }) = running
        {
            memo.written = Written { by: cause, at };
        }
    }

    // What the turns ask.

    /// Whether what waits has to run before `origin` acts: else each would answer for the other.
    pub(crate) fn turns_for_act(&self, origin: Origin) -> bool {
        self.turns_for(self.causes.of(origin))
    }

    pub(super) fn turns_for(&self, cause: Cause) -> bool {
        let causes = &self.causes;
        if !self.waits() {
            self.turn_ends();
            return false;
        }
        let waiting = [causes.turn.get(), causes.written.get()];
        let waiting = waiting.into_iter().flatten().reduce(Cause::least);
        waiting.is_some_and(|waiting| waiting != cause)
    }

    /// Nothing waits: what was written is from now on what was written before.
    pub(crate) fn turn_ends(&self) {
        self.causes.turn.set(None);
        self.causes.written.set(None);
    }

    /// What something else has made to go is from now on gone because of what runs.
    pub(super) fn note_leaving(&self) {
        lower(&self.causes.left, self.writer());
    }

    /// What read what went waits because of what had it go.
    pub(super) fn note_left(&self, widows: bool) {
        if let Some(left) = self.causes.left.take()
            && widows
        {
            self.causes.note(left);
        }
    }

    // The tasks.

    /// Who starts a task now, and the moment that it begins at.
    pub(super) fn begins(&self) -> (Cause, u32) {
        let cause = self.writer();
        // One of another's keeps its cause whenever what it reads was written.
        let at = if cause == Cause::PERSON {
            self.causes.next_moment()
        } else {
            self.causes.moment.get()
        };
        (cause, at)
    }

    /// The person typed: what they started before answers them no more.
    pub(crate) fn person_typed(&self) {
        let now = self.causes.next_moment();
        self.causes.typed.set(now);
    }

    // What the host's own code answers.

    /// The program takes what `origins` did, to answer it.
    pub(crate) fn hears(&self, origins: impl Iterator<Item = Origin>) {
        for origin in origins {
            let cause = self.causes.of(origin);
            lower(&self.causes.heard, cause);
            lower(&self.causes.lately, cause);
        }
    }

    /// A turn of the program's begins, or a frame was drawn: what it heard before the last frame is over.
    pub(crate) fn forgets(&self, drawn: bool) {
        let causes = &self.causes;
        if drawn {
            causes.heard.set(causes.lately.take());
            causes.drawn.set(true);
        } else if causes.drawn.take() {
            causes.heard.set(causes.lately.get());
        }
    }
}
