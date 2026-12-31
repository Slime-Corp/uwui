//! Who caused what a graph runs and holds: the person, the program itself, or an agent, from the most
//! trusted to the least.
//!
//! What runs has a cause, which it hands to all that it writes, makes and starts. What waits to run takes
//! the least trusted cause of all that was written since anything last ran: an observer that reads a source
//! for the first time followed no change of it, so that nothing told by the reads alone would do. What runs
//! for the program itself takes, as it reads, the cause of who wrote the value.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::nodes::{Kind, Memo, Node, node, node_mut};
use super::thread::{acting, fold_graphs, is_alone, replace_acting, round_ends};
use super::{Graph, Id};
use crate::action::Origin;
use crate::host::TargetId;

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

/// Who wrote a value, and when: at which *moment*. The next one comes as the person asks something, starts a
/// task, opens a dialog, once an agent wrote in this one, and each time that they type.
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

    /// `now` gives again the value that this wrote: an agent's is then another's, never the reverse. Whether
    /// it is.
    pub(crate) fn confirmed(&mut self, now: Self) -> bool {
        let another_s = self.by.is_agent() && !now.by.is_agent();
        if another_s {
            *self = now;
        }
        another_s
    }

    /// This, where it changed a part of what `before` wrote: of the program and of who wrote it, the least
    /// trusted did.
    pub(crate) fn in_part(mut self, before: Self) -> Self {
        if self.by == Cause::PROGRAM {
            self.by = self.by.least(before.by);
        }
        self
    }
}

/// Whether the moment `at` is `other` or comes after it. The count starts again past its last.
fn no_earlier(at: u32, other: u32) -> bool {
    at.wrapping_sub(other) <= u32::MAX / 2
}

/// Who caused something, and since when: what the person asked holds for what was there then, not for what
/// an agent writes while a task of theirs goes on without them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct By {
    pub(super) cause: Cause,
    /// For the person, whose it is once it is no longer theirs, but the program's: who made what runs again
    /// and again, and who wrote what was read while that was theirs to ask. The person's for any other cause.
    otherwise: Cause,
    /// When the task that it comes of began; none for an act of the moment.
    began: Option<u32>,
}

impl By {
    /// The program's, now.
    pub(crate) const PROGRAM: Self = Self::now(Cause::PROGRAM);

    const fn now(cause: Cause) -> Self {
        Self {
            cause,
            otherwise: Cause::PERSON,
            began: None,
        }
    }

    /// The least trusted of the two causes, since the earlier of the two.
    pub(crate) fn least(self, other: Self) -> Self {
        let began = match (self.began, other.began) {
            (Some(one), Some(other)) if no_earlier(one, other) => Some(other),
            (one, other) => one.or(other),
        };
        let cause = self.cause.least(other.cause);
        let otherwise = if cause == Cause::PERSON {
            self.otherwise.least(other.otherwise)
        } else {
            Cause::PERSON
        };
        Self {
            cause,
            otherwise,
            began,
        }
    }

    /// The same, but no longer the person's.
    fn no_longer_theirs(self) -> Self {
        Self {
            cause: self.cause.least(Cause::PROGRAM).least(self.otherwise),
            otherwise: Cause::PERSON,
            ..self
        }
    }

    pub(crate) fn is_program(self) -> bool {
        self.cause == Cause::PROGRAM
    }
}

/// Who sent a message or ended a channel, and when, for any thread and any interface.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stamp {
    /// Whether the person did, who may have read what `origin` wrote.
    persons: bool,
    /// Who did; for the person, whose it is too once it is no longer theirs.
    origin: Origin,
    /// The graph whose moment `at` is.
    graph: u32,
    /// For a message, when what sent it began; for an end, when it came.
    at: u32,
}

impl Stamp {
    /// No graph's number: the moment is not known.
    const NO_GRAPH: u32 = u32::MAX;

    /// Of what no interface runs, on another thread.
    pub(crate) const PROGRAM: Self = Self {
        persons: false,
        origin: Origin::Program,
        graph: Self::NO_GRAPH,
        at: 0,
    };

    /// The less trusted of the two, since the earlier of the two.
    pub(crate) fn least(self, other: Self) -> Self {
        let (graph, at) = if self.graph != other.graph {
            (Self::NO_GRAPH, 0)
        } else if no_earlier(self.at, other.at) {
            (self.graph, other.at)
        } else {
            (self.graph, self.at)
        };
        let persons = self.persons && other.persons;
        let who = |stamp: Self| {
            if stamp.persons && !persons {
                Origin::Person
            } else {
                stamp.origin
            }
        };
        Self {
            persons,
            origin: who(self).least(who(other)),
            graph,
            at,
        }
    }
}

/// What runs now.
#[derive(Clone, Copy, Debug)]
struct Running {
    by: By,
    /// Whether nothing named the cause: the host's own code runs.
    unnamed: bool,
    /// When the last of the agents' values that it read was written, where they alone make it an agent's.
    values: Option<u32>,
}

impl Running {
    /// It goes on as no more trusted than `by`.
    fn lower(&mut self, by: By) {
        self.by = self.by.least(by);
        if by.cause.is_agent() {
            self.values = None;
        }
    }
}

/// What is told since a while: since two rounds of frames at most, or since it was last taken.
#[derive(Default)]
struct Lately {
    held: Cell<Option<By>>,
    /// Since the last round of frames.
    last: Cell<Option<By>>,
}

impl Lately {
    fn note(&self, by: By) {
        lower(&self.held, by);
        lower(&self.last, by);
    }

    /// A round of frames is over.
    fn ages(&self) {
        self.held.set(self.last.take());
    }

    fn set(&self, by: Option<By>) {
        self.held.set(by);
        self.last.set(by);
    }

    fn take(&self) -> Option<By> {
        let held = self.held.take();
        self.last.set(None);
        held
    }
}

/// The causes of one graph.
#[derive(Default)]
pub(super) struct Causes {
    running: Cell<Option<Running>>,
    /// The least trusted cause of what was written, or made to wait, since an observer last ran.
    written: Cell<Option<By>>,
    /// That of the observers that run now, one after the other, until nothing waits.
    turn: Cell<Option<By>>,
    /// The least trusted cause of what was written, and of the actions that the program took, that what its
    /// host's own code does may answer.
    heard: Lately,
    /// That of what was written since the program last asked for its actions.
    since_asked: Lately,
    /// When an agent last wrote anything.
    agents_wrote: Cell<Option<u32>>,
    /// The least trusted cause of what took away what still may be read.
    left: Cell<Option<By>>,
    moment: Cell<u32>,
    /// When the person last typed; none until they do.
    typed: Cell<Option<u32>>,
    /// The sessions of the agents that caused anything, which a [`Cause`] names by their place: eight bytes
    /// each, for as long as the interface.
    agents: RefCell<Vec<u64>>,
}

/// Lowers what `cell` holds to `by`, where that is less trusted.
fn lower(cell: &Cell<Option<By>>, by: By) {
    let held = cell.get();
    // Most often, what one runs writes many in a row.
    if held != Some(by) {
        cell.set(Some(held.map_or(by, |held| held.least(by))));
    }
}

/// Something that runs under a cause of its own. As it goes, by a panic too, the one before is back.
pub(crate) struct Acts {
    graph: Rc<Graph>,
    before: Option<Running>,
    /// The interface that ran something before, on this thread.
    outer: Option<Rc<Graph>>,
    /// What it began under, where what ran before takes what it met since.
    tells: Option<By>,
}

impl Acts {
    /// Whose what this ran is from now on: what it read may have lowered it.
    pub(super) fn by(&self) -> By {
        let running = self.graph.causes.running.get();
        running.map_or(By::PROGRAM, |running| running.by)
    }
}

impl Drop for Acts {
    fn drop(&mut self) {
        let graph = &self.graph;
        let ended = graph.causes.running.replace(self.before);
        if let (Some(began), Some(ended)) = (self.tells, ended)
            && ended.by != began
        {
            match &self.outer {
                Some(outer) if !Rc::ptr_eq(outer, graph) => {
                    outer.causes.lower(outer.across(graph, ended.by));
                }
                _ => graph.causes.lower(ended.by),
            }
        }
        drop(replace_acting(self.outer.take()));
    }
}

impl Causes {
    /// What runs now is as little trusted as `by`, from now on.
    fn lower(&self, by: By) {
        if let Some(mut running) = self.running.get() {
            running.lower(by);
            self.running.set(Some(running));
        }
    }

    /// What runs now read what was `written`.
    fn read(&self, written: Written) {
        let Some(mut running) = self.running.get() else {
            return;
        };
        // What the person asks of a value is theirs, whoever wrote it, but in what a task of theirs does,
        // which goes on without them, one that an agent wrote since.
        let since = |began| no_earlier(written.at, began);
        if running.by.cause == Cause::PERSON
            && !(written.by.is_agent() && running.by.began.is_some_and(since))
        {
            running.by.otherwise = running.by.otherwise.least(written.by);
        } else {
            running.by = running.by.least(By::now(written.by));
        }
        if written.by.is_agent()
            && let Some(last) = running.values
            && no_earlier(written.at, last)
        {
            running.values = Some(written.at);
        }
        self.running.set(Some(running));
    }

    /// Something was written, or made to wait, by `by`.
    fn note(&self, by: By) {
        lower(&self.written, by);
        self.heard.note(by);
        self.since_asked.note(by);
    }

    /// The moment of what is asked now, which all that an agent wrote before comes before.
    fn asked_now(&self) -> u32 {
        let moment = self.moment.get();
        if self.agents_wrote.get() == Some(moment) {
            moment.wrapping_add(1)
        } else {
            moment
        }
    }

    /// The same, for what the person asks: what an agent writes from now on comes since.
    fn asks(&self) -> u32 {
        self.moment.set(self.asked_now());
        self.moment.get()
    }

    /// A moment before all others, which stays so while a thousand million more pass.
    fn oldest(&self) -> u32 {
        self.moment.get().wrapping_sub(u32::MAX / 4)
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

/// Who causes what runs now on this thread, and the interface that knows it: what one runs, or else, in the
/// host's own code, the least trusted that any of the thread heard; none where none heard any.
fn causing() -> Option<(Rc<Graph>, By)> {
    if let Some(graph) = acting() {
        let by = graph.writer();
        return Some((graph, by));
    }
    fold_graphs(None, |heard: Option<(Rc<Graph>, By)>, graph| {
        let Some(by) = graph.causes.heard.held.get() else {
            return heard;
        };
        let trusted = |(other, held): &(Rc<Graph>, By)| {
            let (one, other) = (graph.origin(by), other.origin(*held));
            other.least(one) == other
        };
        heard.filter(trusted).or(Some((graph, by)))
    })
}

/// Who causes what runs now on this thread; none where no interface knows it.
pub(crate) fn cause() -> Option<Origin> {
    causing().map(|(graph, by)| graph.origin(by))
}

/// The same, with since when, for what is sent.
pub(crate) fn stamp() -> Option<Stamp> {
    causing().map(|(graph, by)| graph.stamp(by))
}

/// Who ends a channel now by letting go a part of it that belongs to `by`, and when; on a thread without an
/// interface, no moment is known.
pub(crate) fn ends(by: Stamp) -> Stamp {
    causing().map_or(
        Stamp {
            graph: Stamp::NO_GRAPH,
            ..by
        },
        |(graph, by)| Stamp {
            at: graph.now_by(by.cause),
            ..graph.stamp(by)
        },
    )
}

impl Graph {
    // What runs.

    /// Has what runs from now on be of `origin`, until what this gives goes.
    pub(crate) fn acts(self: &Rc<Self>, origin: Origin) -> Acts {
        self.acts_by(By::now(self.causes.of(origin)))
    }

    /// The same, for what is given back or done later: whose it was then.
    pub(crate) fn acts_by(self: &Rc<Self>, by: By) -> Acts {
        self.run_as(self.running(by))
    }

    fn running(&self, by: By) -> Running {
        Running {
            by,
            unnamed: false,
            values: (!by.cause.is_agent()).then(|| self.causes.oldest()),
        }
    }

    /// The same, but for what an agent caused, which stays its own; what ran before goes on as this ends.
    pub(crate) fn acts_within(self: &Rc<Self>, origin: Origin) -> Acts {
        let mut named = By::now(self.causes.of(origin));
        if let Some(by) = self.runs_by() {
            if by.cause.is_agent() {
                named = by;
            } else if named.cause == Cause::PROGRAM {
                named = named.least(by);
            } else {
                (named.otherwise, named.began) = (by.otherwise, by.began);
            }
        }
        let mut acts = self.acts_by(named);
        acts.tells = Some(named);
        acts
    }

    /// The host's own code runs, in answer to what it heard, or for another interface, whose cause it takes;
    /// nothing where this one runs something already.
    pub(crate) fn acts_for_host(self: &Rc<Self>) -> Option<Acts> {
        let nothing = self.causes.running.get().is_none();
        nothing.then(|| {
            let (by, unnamed) = (self.writer(), acting().is_none());
            let mut acts = self.run_as(Running {
                unnamed,
                ..self.running(by)
            });
            acts.tells = (!unnamed).then_some(by);
            acts
        })
    }

    /// `observer` takes its turn, under the least trusted cause of all that was written since anything last
    /// ran; what the program woke of itself, under that of what made it too.
    pub(crate) fn acts_in_turn(self: &Rc<Self>, observer: Id) -> Acts {
        let causes = &self.causes;
        if let Some(written) = causes.written.take() {
            lower(&causes.turn, written);
        }
        let mut turn = causes.turn.get().unwrap_or(By::PROGRAM);
        let made_by = match node(&self.slots.borrow(), observer).map(|node| &node.kind) {
            Some(Kind::Observer(observer)) => observer.by,
            _ => Cause::PERSON,
        };
        if turn.cause == Cause::PERSON {
            turn.otherwise = turn.otherwise.least(made_by);
        } else {
            turn = turn.least(By::now(made_by));
        }
        self.acts_by(turn)
    }

    /// Who causes what waited for its turn or its answer, a task, a read of the clipboard, that `by` caused. What
    /// comes after the person typed again answers them no more.
    pub(crate) fn goes_on(&self, by: By) -> By {
        let typed = self.causes.typed.get();
        match (typed, by.began) {
            (Some(typed), Some(began)) if typed != began && no_earlier(typed, began) => {
                by.no_longer_theirs()
            }
            _ => by,
        }
    }

    /// A memo is worked out: for the program itself, but for what it reads.
    pub(super) fn acts_in_memo(self: &Rc<Self>) -> Acts {
        self.acts_by(By::PROGRAM)
    }

    fn run_as(self: &Rc<Self>, running: Running) -> Acts {
        Acts {
            graph: Rc::clone(self),
            before: self.causes.running.replace(Some(running)),
            outer: replace_acting(Some(Rc::clone(self))),
            tells: None,
        }
    }

    /// The interface of this thread that runs something now, where it is another.
    fn elsewhere(&self) -> Option<Rc<Self>> {
        acting().filter(|graph| !std::ptr::eq(Rc::as_ptr(graph), self))
    }

    /// `by`, a cause of `other`'s, for this graph. The moments of another count something else: what the
    /// person did not ask at this moment, they asked before all that is here.
    fn across(&self, other: &Self, by: By) -> By {
        By {
            cause: self.causes.of(other.causes.origin(by.cause)),
            otherwise: self.causes.of(other.causes.origin(by.otherwise)),
            began: by.began.map(|_| self.causes.oldest()),
        }
    }

    /// The cause of what runs now, in this interface or in another that called for it.
    fn runs_by(&self) -> Option<By> {
        if let Some(other) = self.elsewhere() {
            let running = other.causes.running.get()?;
            return Some(self.across(&other, running.by));
        }
        self.causes.running.get().map(|running| running.by)
    }

    /// Who acts on the interface now: what its host does unasked by any, it does for the person, but where
    /// it builds in answer to an agent.
    pub(crate) fn acts_now(&self) -> By {
        let other = self.elsewhere();
        let running = other.as_deref().unwrap_or(self).causes.running.get();
        match running {
            Some(running) if !running.unnamed || running.by.cause.is_agent() => {
                other.map_or(running.by, |other| self.across(&other, running.by))
            }
            _ => By::now(Cause::PERSON),
        }
    }

    /// Whether what acts now is an agent's by what it did since the moment `since`, and not by its older
    /// values alone, which something read.
    pub(crate) fn an_agent_acts_since(&self, since: u32) -> bool {
        let values = (self.causes.running.get()).filter(|_| self.elsewhere().is_none());
        let last = values.and_then(|running| running.values);
        self.an_agent_acts() && last.is_none_or(|at| no_earlier(at, since))
    }

    pub(crate) fn an_agent_acts(&self) -> bool {
        self.acts_now().cause.is_agent()
    }

    /// Something opens, at the moment that this gives: what was written before comes before it.
    pub(crate) fn opens(&self) -> u32 {
        self.causes.asks()
    }

    /// The same as [`acts_now`](Self::acts_now), for one who knows no graph.
    pub(crate) fn actor(&self) -> Origin {
        self.origin(self.acts_now())
    }

    pub(crate) fn origin(&self, by: By) -> Origin {
        self.causes.origin(by.cause)
    }

    /// Who causes what is written now.
    pub(super) fn writer(&self) -> By {
        let heard = || {
            // The host's own code writes many values in a row.
            if is_alone(self.number) {
                return self.causes.heard.held.get();
            }
            let (graph, by) = causing()?;
            let own = std::ptr::eq(Rc::as_ptr(&graph), self);
            Some(if own { by } else { self.across(&graph, by) })
        };
        (self.runs_by().or_else(heard)).unwrap_or(By::PROGRAM)
    }

    /// What runs now met what `stamp` caused, a message of its: it goes on as no more trusted.
    pub(crate) fn meets(&self, stamp: Stamp) {
        self.causes.lower(self.stamped(stamp));
    }

    /// `by`, for any thread and any interface.
    fn stamp(&self, by: By) -> Stamp {
        let persons = by.cause == Cause::PERSON;
        let cause = if persons { by.otherwise } else { by.cause };
        Stamp {
            persons,
            origin: self.causes.origin(cause),
            graph: self.number,
            at: self.since(by),
        }
    }

    fn stamped(&self, stamp: Stamp) -> By {
        let known = stamp.graph == self.number;
        let began = if known {
            stamp.at
        } else {
            self.causes.oldest()
        };
        // It may be older than what the person typed here, however long ago.
        if stamp.persons && !known && self.causes.typed.get().is_some() {
            return By {
                began: Some(began),
                ..By::PROGRAM
            };
        }
        let by = self.causes.of(stamp.origin);
        let (cause, otherwise) = if stamp.persons {
            (Cause::PERSON, by)
        } else {
            (by, Cause::PERSON)
        };
        self.goes_on(By {
            cause,
            otherwise,
            began: Some(began),
        })
    }

    /// What runs now handles the message that `stamp` caused: under its cause where that is less trusted, or
    /// where a loop of the program's does what the person asked.
    pub(crate) fn handles(self: &Rc<Self>, stamp: Stamp) -> Acts {
        let running = self.causes.running.get();
        let mut running = running.unwrap_or(self.running(self.writer()));
        let by = self.stamped(stamp);
        if running.by.is_program() && by.cause == Cause::PERSON {
            running = self.running(by);
        } else {
            running.lower(by);
        }
        self.run_as(running)
    }

    // What is written and read.

    /// That something is written now, by what runs.
    pub(crate) fn written_now(&self) -> Written {
        let by = self.writer().cause;
        let at = self.now_by(by);
        Written { by, at }
    }

    /// The moment of what `by` does now.
    fn now_by(&self, by: Cause) -> u32 {
        let at = self.causes.moment.get();
        if by.is_agent() {
            self.causes.agents_wrote.set(Some(at));
        }
        at
    }

    /// Something waits because of what runs now.
    pub(crate) fn note(&self) {
        self.causes.note(self.writer());
    }

    /// What runs now read what was `written` in this graph.
    pub(crate) fn read(&self, written: Written) {
        let Some(other) = self.elsewhere() else {
            return self.causes.read(written);
        };
        other.causes.read(Written {
            by: other.causes.of(self.causes.origin(written.by)),
            // The moments of another graph count something else: as if written now.
            at: other.causes.moment.get(),
        });
    }

    /// What runs now learns of what `stamp` ended, a channel, as it would read a value.
    pub(crate) fn read_end(&self, stamp: Stamp) {
        let at = if stamp.graph == self.number {
            stamp.at
        } else {
            self.causes.moment.get()
        };
        let by = if stamp.persons {
            Cause::PERSON
        } else {
            self.causes.of(stamp.origin)
        };
        self.read(Written { by, at });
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
    pub(super) fn wrote(&self, id: Id) {
        self.set_written(id, self.written_now());
    }

    /// The same, for a part of it.
    pub(super) fn wrote_in_part(&self, id: Id) {
        let now = self.written_now();
        self.set_written(
            id,
            self.written(id).map_or(now, |before| now.in_part(before)),
        );
    }

    fn set_written(&self, id: Id, now: Written) {
        if let Some(Kind::Signal { written, .. }) =
            node_mut(&mut self.slots.borrow_mut(), id).map(|node| &mut node.kind)
        {
            *written = now;
        }
    }

    /// What runs now gave `id`, a signal, the value that it held.
    pub(super) fn confirmed(&self, id: Id) {
        if let Some(mut written) = self.written(id)
            && written.confirmed(self.written_now())
        {
            self.set_written(id, written);
            self.told_again(id);
        }
    }

    /// The source `id` holds what it held, and is an agent's no more: the memos that read it, through others
    /// too, ask again whose they are as they are next read. Nothing else runs.
    pub(crate) fn told_again(&self, id: Id) {
        let mut slots = self.slots.borrow_mut();
        let mut sources = vec![id];
        while let Some(source) = sources.pop() {
            let readers: Vec<Id> = (node(&slots, source).and_then(Node::readers))
                .map(|readers| readers.iter().map(|link| link.id).collect())
                .unwrap_or_default();
            for reader in readers {
                if let Some(Kind::Memo(memo)) =
                    node_mut(&mut slots, reader).map(|node| &mut node.kind)
                    && !std::mem::replace(&mut memo.again, true)
                {
                    sources.push(reader);
                }
            }
        }
    }

    /// The memo `memo` was worked out by what `acts` ran: an agent's by the values that it read, it is as old
    /// as the last of them.
    pub(super) fn worked_out(memo: &mut Memo, acts: &Acts) {
        let causes = &acts.graph.causes;
        if let Some(Running { by, values, .. }) = causes.running.get() {
            memo.written = Written {
                by: by.cause,
                at: values.unwrap_or(causes.moment.get()),
            };
        }
    }

    // What the turns ask.

    /// Whether what waits has to run before what `by` caused does: else each would answer for the other.
    pub(crate) fn turns_for(&self, by: By) -> bool {
        let causes = &self.causes;
        if !self.waits() {
            self.turn_ends();
            return false;
        }
        let waiting = [causes.turn.get(), causes.written.get()];
        let Some(waiting) = waiting.into_iter().flatten().reduce(By::least) else {
            return false;
        };
        // Of two that the person asked at two moments, the older has no right to what an agent wrote between.
        let asked = |by: By| by.began.unwrap_or(causes.asked_now());
        waiting.cause != by.cause || (by.cause == Cause::PERSON && asked(waiting) != asked(by))
    }

    /// Nothing waits: what was written is from now on what was written before.
    pub(crate) fn turn_ends(&self) {
        self.causes.turn.set(None);
        self.causes.written.set(None);
    }

    /// What something else has made to go is from now on gone because of what runs.
    pub(crate) fn note_leaving(&self) {
        lower(&self.causes.left, self.writer());
    }

    /// What goes now does because of what had it go, as does what reads it.
    pub(crate) fn acts_in_leaving(self: &Rc<Self>) -> Option<Acts> {
        self.causes.left.get().map(|left| self.acts_by(left))
    }

    /// What had to go is gone.
    pub(super) fn left_is_gone(&self) {
        self.causes.left.set(None);
    }

    // The tasks.

    /// Whose a task that starts now is.
    pub(super) fn begins(&self) -> By {
        self.asked(self.writer())
    }

    /// `by`, for what waits: it began now, unless it did before.
    fn asked(&self, by: By) -> By {
        By {
            began: Some(self.since(by)),
            ..by
        }
    }

    /// Who [acts now](Self::acts_now), for what waits for its answer.
    pub(crate) fn asks_now(&self) -> By {
        self.asked(self.acts_now())
    }

    /// Since when `by` holds: what a task goes on with began as it did.
    fn since(&self, by: By) -> u32 {
        by.began.unwrap_or_else(|| {
            // One of another's keeps its cause whenever what it reads was written.
            if by.cause == Cause::PERSON {
                self.causes.asks()
            } else {
                self.causes.moment.get()
            }
        })
    }

    /// The person typed: what they started before answers them no more.
    pub(crate) fn person_typed(&self) {
        let now = self.causes.moment.get().wrapping_add(1);
        self.causes.moment.set(now);
        self.causes.typed.set(Some(now));
    }

    // What the host's own code answers.

    /// The program takes its actions, those that `by` caused, and answers them: them alone and what was
    /// written since it last asked, where there are any.
    pub(crate) fn hears(&self, by: impl Iterator<Item = By>) {
        let causes = &self.causes;
        let since = causes.since_asked.take();
        if let Some(taken) = by.reduce(By::least) {
            // It answers them from when they were asked, though an older task wrote too.
            let heard = By {
                began: taken.began,
                ..since.map_or(taken, |since| since.least(taken))
            };
            causes.heard.set(Some(heard));
        }
    }

    /// `target` was drawn. Once any window of the thread was twice, what the program heard before in any of its
    /// interfaces is over: a window at rest would hold it for ever.
    pub(crate) fn drew(&self, target: TargetId) {
        if round_ends(self.number, target) {
            fold_graphs((), |(), graph| {
                graph.causes.heard.ages();
                graph.causes.since_asked.ages();
            });
        }
    }
}
