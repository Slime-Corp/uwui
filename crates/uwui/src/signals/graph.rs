//! The graph of an interface's signals: which value was read by what, and what is to run again as it
//! changes. It knows values without their types, and what it runs as calls: it knows nothing of
//! elements.
//!
//! A *source* is read: a signal, or a memo, a value worked out from others. A *reader* reads: a memo,
//! or an *observer*, what runs again, a closure that gives an element a value, a builder, an effect.
//! A value written marks what read it: its memos are worked out again when something asks for them,
//! and its observers wait, outer ones first, so that a part of the interface about to go is never run
//! for nothing, nor on what went before it.
//!
//! Nothing of a program's is called, compared or dropped while the graph is borrowed.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::panic::Location;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::drops::Drops;
use crate::tasks::turns::Tasks;
use crate::tree::{ElementId, Ui};

mod cause;
mod close;
mod handle;
mod nodes;
mod queue;
mod tasks;
#[cfg(test)]
mod tests;
mod thread;
mod within;

use cause::Causes;
pub(crate) use cause::{Acts, By, Stamp, Written, cause, ends, stamp};
pub(crate) use handle::Handle;
pub(crate) use nodes::Id;
use nodes::{Kind, Link, Memo, Node, Observer, Scope, Slot, State, dirty, node, node_mut};
use queue::Queue;
pub(crate) use queue::Rank;
pub(crate) use thread::{acting, current, has_interface};
use thread::{register, unregister};
use within::{Made, Within};

/// A place in a program's code.
pub(crate) type At = &'static Location<'static>;

/// A value that a source holds, without its type.
pub(crate) type Value = Rc<RefCell<dyn Any>>;

/// What an observer runs again.
#[derive(Clone)]
pub(crate) enum Work {
    /// An effect, and the element whose it is.
    Effect(Rc<dyn Fn(&mut Ui)>, Option<ElementId>),
    /// What this element holds for the observer: a value that it follows, or its builder.
    Element(ElementId),
}

/// How many times one observer runs before an interface is still, past which it never will be: it
/// writes what it reads.
const MOST_RUNS: u32 = 100;

/// What reads the signals that are read now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reader {
    /// What is asked once and wants the value as it is now: a handler, the program's own step.
    None,
    /// What follows them.
    Node(Id),
    /// A builder that runs once: the program most often meant to follow what it reads.
    Once,
}

/// A signal read by a builder that runs once.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadOnce {
    /// Where the signal was made.
    pub(crate) made: At,
    /// Where it was read.
    pub(crate) at: At,
}

/// The signals that a builder made at its last run, taken in their order by a later builder tried
/// beside it.
struct Replay {
    made: Vec<Id>,
    next: usize,
}

/// Puts back, as it goes, by a panic too, what was tried around a builder tried.
struct Replaying<'a> {
    graph: &'a Graph,
    before: Option<Replay>,
}

impl Drop for Replaying<'_> {
    fn drop(&mut self) {
        self.graph.replay.replace(self.before.take());
    }
}

/// A memo that is worked out: a panic leaves it to be worked out when it is next asked for.
struct Running<'a> {
    graph: &'a Graph,
    id: Id,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut slots = self.graph.slots.borrow_mut();
        if let Some(Kind::Memo(memo)) = node_mut(&mut slots, self.id).map(|node| &mut node.kind) {
            (memo.running, memo.state) = (false, State::Dirty);
        }
    }
}

/// The graph of one interface.
pub(crate) struct Graph {
    /// The number that its signals name it by.
    number: u32,
    slots: RefCell<Vec<Slot>>,
    free: RefCell<Vec<u32>>,
    /// The scope that lasts as long as the interface.
    root: Id,
    within: Cell<Within>,
    /// The observers to look at.
    queue: RefCell<Queue>,
    /// The number of the settling under way, or of the last; past the last number, the first again.
    settling: Cell<u32>,
    /// What went and may still be read, by a handler of what went with it, until all is still.
    left: RefCell<Vec<Id>>,
    /// The builders and the effects that went since all was last still: others may take their places.
    went: RefCell<HashSet<Id>>,
    /// The scopes of what was made by what had gone as it still ran: they go once all is still.
    strays: RefCell<Vec<Id>>,
    read_once: RefCell<Vec<ReadOnce>>,
    replay: RefCell<Option<Replay>>,
    /// How many times an observer ran, or a memo was worked out, since last asked.
    runs: Cell<usize>,
    /// When its tasks run, and what they wait for.
    pub(crate) tasks: Tasks,
    causes: Causes,
}

impl Graph {
    pub(crate) fn new() -> Rc<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = Id {
            index: 0,
            generation: 0,
        };
        let scope = Node {
            made: Location::caller(),
            kind: Kind::Scope(Box::new(Scope {
                owned: Vec::new(),
                around: [Id::NONE; 2],
                callers: Vec::new(),
            })),
        };
        let graph = Rc::new(Self {
            number,
            slots: RefCell::new(vec![Slot {
                generation: 0,
                node: Some(scope),
            }]),
            free: RefCell::default(),
            root,
            within: Cell::new(Within {
                scope: root,
                reader: Reader::None,
                around: Id::NONE,
                place: None,
            }),
            queue: RefCell::default(),
            settling: Cell::new(0),
            left: RefCell::default(),
            went: RefCell::default(),
            read_once: RefCell::default(),
            strays: RefCell::default(),
            replay: RefCell::default(),
            runs: Cell::new(0),
            tasks: Tasks::new(),
            causes: Causes::default(),
        });
        register(number, Rc::downgrade(&graph));
        graph
    }

    // What runs within it.

    /// Runs `run`, what it makes the scope's `scope`, which is made then if there was none; what it
    /// reads, read by `reader`. What it makes lies within the scope, or, where there was none, within
    /// `around`, and is the element's `place`.
    pub(crate) fn within_scope<R>(
        self: &Rc<Self>,
        scope: &mut Option<Id>,
        reader: Reader,
        (around, place): (Id, Option<ElementId>),
        run: impl FnOnce() -> R,
    ) -> R {
        let before = scope.filter(|&scope| self.is_there(scope));
        let around = before.unwrap_or(around);
        let before = before.unwrap_or(Id::NONE);
        let mut entered = self.enter(Within {
            scope: before,
            reader,
            around,
            place,
        });
        if before == Id::NONE {
            // Until the call returns: it may panic.
            entered.made = Made::NoOne;
        }
        let given = run();
        entered.made = Made::Caller;
        let made = self.within.get().scope;
        *scope = (made != Id::NONE).then_some(made);
        drop(entered);
        given
    }

    /// Runs `run` in the scope that lasts as long as the interface, reading as asked once.
    pub(crate) fn within_root<R>(self: &Rc<Self>, run: impl FnOnce() -> R) -> R {
        self.within_scope(&mut Some(self.root), Reader::None, (Id::NONE, None), run)
    }

    /// Runs `read`, which nothing follows; what it makes belongs to what runs now.
    pub(crate) fn untracked<R>(self: &Rc<Self>, read: impl FnOnce() -> R) -> R {
        let mut entered = self.enter(Within {
            reader: Reader::None,
            ..self.within.get()
        });
        entered.made = Made::Outer;
        read()
    }

    /// Whether what runs now follows what it reads.
    pub(crate) fn follows(&self) -> bool {
        matches!(self.within.get().reader, Reader::Node(_))
    }

    /// What is made now lies directly within this observer or this scope; `Id::NONE` for nothing.
    pub(crate) fn around(&self) -> Id {
        self.within.get().around
    }

    /// The element that holds `id`, an observer or a scope, is given again, by what runs now: `id` lies
    /// within it from now on. Given again by the person, it is theirs, whoever made it.
    pub(crate) fn given_again(&self, id: Id) {
        let (around, by) = (self.around(), self.writer().cause);
        match node_mut(&mut self.slots.borrow_mut(), id).map(|node| &mut node.kind) {
            Some(Kind::Observer(observer)) => {
                observer.around = around;
                if by == cause::Cause::PERSON {
                    observer.by = by;
                }
            }
            Some(Kind::Scope(scope)) => scope.around[0] = around,
            _ => {}
        }
    }

    /// Runs `run`, what `observer` runs again: it follows what it reads now, and no more what it read
    /// before; what its last run made goes. What it makes is the element's `place`.
    pub(crate) fn observe<R>(
        self: &Rc<Self>,
        observer: Id,
        place: Option<ElementId>,
        run: impl FnOnce() -> R,
    ) -> R {
        self.runs.set(self.runs.get() + 1);
        self.observe_uncounted(observer, place, run)
    }

    /// The same, for a call that is made for other reasons than what it follows too, and that a frame counts
    /// for itself.
    pub(crate) fn observe_uncounted<R>(
        self: &Rc<Self>,
        observer: Id,
        place: Option<ElementId>,
        run: impl FnOnce() -> R,
    ) -> R {
        let owned = {
            let mut slots = self.slots.borrow_mut();
            let node = node_mut(&mut slots, observer).expect("an observer that is there");
            let Kind::Observer(held) = &mut node.kind else {
                unreachable!("an observer")
            };
            held.state = State::Clean;
            std::mem::take(&mut held.owned)
        };
        self.leave_all(owned);
        self.unfollow(observer);
        let _entered = self.enter(Within {
            scope: observer,
            reader: Reader::Node(observer),
            around: observer,
            place,
        });
        run()
    }

    /// Whether what `observer` last ran read a source, or made something.
    pub(crate) fn follows_or_owns(&self, observer: Id) -> bool {
        let slots = self.slots.borrow();
        match node(&slots, observer).map(|node| &node.kind) {
            Some(Kind::Observer(held)) => !held.sources.is_empty() || !held.owned.is_empty(),
            _ => false,
        }
    }

    // What is made.

    fn insert(&self, node: Node) -> Id {
        let mut slots = self.slots.borrow_mut();
        if let Some(index) = self.free.borrow_mut().pop() {
            let slot = &mut slots[index as usize];
            slot.node = Some(node);
            return Id {
                index,
                generation: slot.generation,
            };
        }
        slots.push(Slot {
            generation: 0,
            node: Some(node),
        });
        Id {
            index: u32::try_from(slots.len() - 1).expect("fewer signals than a u32 counts"),
            generation: 0,
        }
    }

    /// The scope that what is made now belongs to, made if nothing was made there yet; one that goes once
    /// all is still, where what runs outlived its own.
    fn owner(&self) -> Id {
        let mut within = self.within.get();
        if !self.is_there(within.scope) {
            let stray = within.scope != Id::NONE;
            within.scope = self.scope([within.around, Id::NONE], Vec::new());
            self.within.set(within);
            if stray {
                self.strays.borrow_mut().push(within.scope);
            }
        }
        within.scope
    }

    /// Adds `node` to what runs now.
    fn own(&self, node: Node) -> Id {
        let owner = self.owner();
        let id = self.insert(node);
        let mut slots = self.slots.borrow_mut();
        let owned = node_mut(&mut slots, owner).and_then(|node| match &mut node.kind {
            Kind::Scope(scope) => Some(&mut scope.owned),
            Kind::Memo(memo) => Some(&mut memo.owned),
            Kind::Observer(observer) => Some(&mut observer.owned),
            Kind::Signal { .. } | Kind::Entry { .. } | Kind::Task(_) => None,
        });
        owned.expect("an owner that is there").push(id);
        id
    }

    fn handle(&self, id: Id, made: At) -> Handle {
        Handle {
            graph: self.number,
            id,
            made,
        }
    }

    /// A signal that holds `value`, made at `made`; the one that a builder tried again made there at its
    /// last run.
    pub(crate) fn signal(self: &Rc<Self>, value: Value, made: At) -> Handle {
        if let Some(before) = self.replayed(made, &value) {
            return before;
        }
        let kind = Kind::Signal {
            value,
            readers: Vec::new(),
            written: self.written_now(),
        };
        self.handle(self.own(Node { made, kind }), made)
    }

    /// A memo that `work` works out into `value`, made at `made`.
    pub(crate) fn memo(
        self: &Rc<Self>,
        value: Value,
        work: Rc<dyn Fn() -> bool>,
        made: At,
    ) -> Handle {
        let kind = Kind::Memo(Box::new(Memo {
            value,
            work,
            state: State::Dirty,
            running: false,
            readers: Vec::new(),
            sources: Vec::new(),
            owned: Vec::new(),
            written: self.written_now(),
            again: false,
            place: self.within.get().place,
        }));
        self.handle(self.own(Node { made, kind }), made)
    }

    /// An observer made at `made` that nothing owns, one of an element's that what runs now gives: the
    /// element [leaves](Self::leave) it. It is `before`, one of the element's that watches nothing of it any
    /// more, where there is one. It waits for its first [`observe`](Self::observe).
    pub(crate) fn observer(&self, before: Option<Id>, rank: Rank, made: At) -> Id {
        if let Some(before) = before
            && let Some(node) = node_mut(&mut self.slots.borrow_mut(), before)
            && let Kind::Observer(observer) = &mut node.kind
        {
            node.made = made;
            observer.around = self.around();
            observer.by = self.writer().cause;
            return before;
        }
        self.insert(self.new_observer(None, rank, made))
    }

    fn new_observer(&self, work: Option<Work>, rank: Rank, made: At) -> Node {
        let kind = Kind::Observer(Box::new(Observer {
            work,
            state: State::Clean,
            rank,
            around: self.around(),
            sources: Vec::new(),
            owned: Vec::new(),
            runs: 0,
            settling: 0,
            by: self.writer().cause,
        }));
        Node { made, kind }
    }

    /// Has `observer` run `work` each time.
    pub(crate) fn set_work(&self, observer: Id, work: Work) {
        if let Some(node) = node_mut(&mut self.slots.borrow_mut(), observer)
            && let Kind::Observer(held) = &mut node.kind
        {
            held.work = Some(work);
        }
    }

    /// An effect of what runs now, which runs `work` once all is built, then again; none while a builder
    /// is tried.
    pub(crate) fn effect(self: &Rc<Self>, run: Rc<dyn Fn(&mut Ui)>, made: At) {
        if self.tries() {
            return;
        }
        let observer = self.new_observer(
            Some(Work::Effect(run, self.within.get().place)),
            Rank::Effect,
            made,
        );
        self.mark(self.own(observer));
        self.note();
    }

    /// The source of one entry of a list of signals made at `made`, `source`, was read at `at`: what runs
    /// now follows it. It is made for its first reader, and goes with its last.
    pub(crate) fn followed_entry(self: &Rc<Self>, source: &Cell<Option<Id>>, made: At, at: At) {
        let Some(reader) = self.reader(made, at) else {
            return;
        };
        let id = source
            .get()
            .filter(|&id| self.is_there(id))
            .unwrap_or_else(|| {
                let kind = Kind::Entry {
                    readers: Vec::new(),
                };
                self.insert(Node { made, kind })
            });
        source.set(Some(id));
        self.follow(reader, id);
    }

    // What is read.

    pub(crate) fn is_there(&self, id: Id) -> bool {
        node(&self.slots.borrow(), id).is_some()
    }

    fn held(&self, id: Id) -> Value {
        let slots = self.slots.borrow();
        match &node(&slots, id).expect("a source that is there").kind {
            Kind::Signal { value, .. } => Rc::clone(value),
            Kind::Memo(memo) => Rc::clone(&memo.value),
            _ => unreachable!("a source that holds a value"),
        }
    }

    /// The source `id`, made at `made`, was read at `at`: what runs now follows it.
    ///
    /// # Panics
    ///
    /// If what runs now is another interface's.
    pub(crate) fn followed(self: &Rc<Self>, id: Id, made: At, at: At) {
        if let Some(reader) = self.reader(made, at) {
            self.follow(reader, id);
        }
    }

    /// What follows the source made at `made` that is read now, at `at`; none where nothing does, which is
    /// written down for a builder that runs once.
    ///
    /// # Panics
    ///
    /// If what runs now is another interface's.
    fn reader(self: &Rc<Self>, made: At, at: At) -> Option<Id> {
        let running = current()?;
        let reader = running.within.get().reader;
        if reader == Reader::None {
            return None;
        }
        assert!(
            Rc::ptr_eq(&running, self),
            "a signal of another interface, made at {made}, is read at {at}\n  fix: give each interface \
             signals of its own, and write both where the program changes the value"
        );
        match reader {
            Reader::Node(reader) => Some(reader),
            Reader::Once => {
                self.read_once.borrow_mut().push(ReadOnce { made, at });
                None
            }
            Reader::None => None,
        }
    }

    /// `reader` reads `source`. Read again at once, it is written down once; with other reads between,
    /// it may be twice, which costs a link and changes nothing.
    fn follow(&self, reader: Id, source: Id) {
        let mut slots = self.slots.borrow_mut();
        let at = node(&slots, reader)
            .and_then(|node| node.sources())
            .map(Vec::len);
        let Some(readers) = node_mut(&mut slots, source).and_then(Node::readers_mut) else {
            return;
        };
        if readers.last().is_some_and(|last| last.id == reader) {
            return;
        }
        let Some(at) = at else {
            return;
        };
        let back = readers.len() as u32;
        readers.push(Link {
            id: reader,
            back: at as u32,
        });
        let sources = node_mut(&mut slots, reader).and_then(Node::sources_mut);
        sources
            .expect("a reader has sources")
            .push(Link { id: source, back });
    }

    /// `reader` follows nothing that it read any more.
    fn unfollow(&self, reader: Id) {
        let mut slots = self.slots.borrow_mut();
        while let Some(link) = node_mut(&mut slots, reader)
            .and_then(Node::sources_mut)
            .and_then(Vec::pop)
        {
            let Some(source) = node_mut(&mut slots, link.id) else {
                continue;
            };
            let entry = matches!(source.kind, Kind::Entry { .. });
            let readers = source.readers_mut().expect("a source has readers");
            readers.swap_remove(link.back as usize);
            let moved = readers.get(link.back as usize).copied();
            if entry && readers.is_empty() {
                self.empty(&mut slots, link.id);
            }
            if let Some(moved) = moved
                && let Some(sources) = node_mut(&mut slots, moved.id).and_then(Node::sources_mut)
            {
                sources[moved.back as usize].back = link.back;
            }
        }
    }

    /// Takes the node `id` out of its place, which another may take.
    fn empty(&self, slots: &mut [Slot], id: Id) -> Option<Node> {
        let slot = slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        let node = slot.node.take()?;
        // A place whose generations ran out is given up.
        if let Some(generation) = slot.generation.checked_add(1) {
            slot.generation = generation;
            self.free.borrow_mut().push(id.index);
        }
        Some(node)
    }

    // What changes.

    /// The source `id` changed because of what runs now: what read it is marked.
    pub(crate) fn changed(self: &Rc<Self>, id: Id) {
        self.note();
        let marks = match node(&self.slots.borrow(), id).and_then(Node::readers) {
            Some(readers) => dirty(readers),
            None => return,
        };
        self.mark_all(marks);
    }

    /// Marks each reader of `marks`, then what reads the memos among them, which may change.
    fn mark_all(&self, mut marks: Vec<(Id, State)>) {
        let mut woken = Vec::new();
        let mut slots = self.slots.borrow_mut();
        let mut next = 0;
        while let Some(&(reader, state)) = marks.get(next) {
            next += 1;
            match node_mut(&mut slots, reader).map(|node| &mut node.kind) {
                Some(Kind::Memo(memo)) => {
                    // Marked already, it told its own readers.
                    if memo.state == State::Clean {
                        marks.extend(memo.readers.iter().map(|link| (link.id, State::Check)));
                    }
                    memo.state = memo.state.max(state);
                }
                Some(Kind::Observer(observer)) => {
                    if observer.state == State::Clean {
                        woken.push((observer.rank, reader));
                    }
                    observer.state = observer.state.max(state);
                }
                _ => {}
            }
        }
        drop(slots);
        for (rank, observer) in woken {
            self.queue.borrow_mut().push(rank, observer);
        }
    }

    /// Has `observer` run again whatever it read.
    pub(crate) fn mark(&self, observer: Id) {
        let rank = {
            let mut slots = self.slots.borrow_mut();
            let Some(Kind::Observer(held)) =
                node_mut(&mut slots, observer).map(|node| &mut node.kind)
            else {
                return;
            };
            let waited = held.state != State::Clean;
            held.state = State::Dirty;
            if waited {
                return;
            }
            held.rank
        };
        self.queue.borrow_mut().push(rank, observer);
    }

    /// Works the memo `id` out again where what it reads changed; nothing for another source.
    ///
    /// # Panics
    ///
    /// If the memo reads itself, or writes what it reads.
    fn refresh(self: &Rc<Self>, id: Id) {
        let (work, again) = {
            let mut slots = self.slots.borrow_mut();
            let Some(Kind::Memo(memo)) = node_mut(&mut slots, id).map(|node| &mut node.kind) else {
                return;
            };
            if memo.running {
                drop(slots);
                panic!(
                    "the memo made at {} reads itself\n  fix: work its value out from other signals \
                     alone",
                    self.made(id)
                );
            }
            if memo.state == State::Clean && !memo.again {
                return;
            }
            (Rc::clone(&memo.work), memo.again)
        };
        if !self.must_run(id) && !again {
            return;
        }
        self.unfollow(id);
        let (owned, place) = {
            let mut slots = self.slots.borrow_mut();
            let Some(Kind::Memo(memo)) = node_mut(&mut slots, id).map(|node| &mut node.kind) else {
                return;
            };
            (memo.running, memo.state, memo.again) = (true, State::Clean, false);
            (std::mem::take(&mut memo.owned), memo.place)
        };
        self.leave_all(owned);
        self.runs.set(self.runs.get() + 1);
        // Before what follows, which would take the host's own code to run.
        let acts = self.acts_in_memo();
        let entered = self.enter(Within {
            scope: id,
            reader: Reader::Node(id),
            // Its own, not that of its first reader, which may be another window's.
            place,
            ..self.within.get()
        });
        let running = Running { graph: self, id };
        let changed = work();
        drop(entered);
        let mut slots = self.slots.borrow_mut();
        let Some(Kind::Memo(memo)) = node_mut(&mut slots, id).map(|node| &mut node.kind) else {
            return;
        };
        if memo.state != State::Clean {
            drop(slots);
            panic!(
                "the memo made at {} writes a signal that it reads\n  fix: give the value alone, and write \
                 the signal in an `effect` or a handler",
                self.made(id)
            );
        }
        memo.running = false;
        Self::worked_out(memo, &acts);
        std::mem::forget(running);
        if !changed {
            return;
        }
        if again {
            // It read something that it does not follow, and its readers were not marked.
            let readers = dirty(&memo.readers);
            drop(slots);
            self.mark_all(readers);
            return;
        }
        // Its readers wait already, marked as it was: they know now that it changed.
        for at in 0..memo.readers.len() {
            let Some(reader) = node(&slots, id)
                .and_then(Node::readers)
                .and_then(|readers| readers.get(at))
                .map(|link| link.id)
            else {
                break;
            };
            match node_mut(&mut slots, reader).map(|node| &mut node.kind) {
                Some(Kind::Memo(memo)) if memo.state != State::Clean => memo.state = State::Dirty,
                Some(Kind::Observer(observer)) if observer.state != State::Clean => {
                    observer.state = State::Dirty;
                }
                _ => {}
            }
        }
    }

    /// Whether what the reader `id` read changed, its memos worked out in the order that it read them; it
    /// is clean otherwise.
    fn must_run(self: &Rc<Self>, id: Id) -> bool {
        let mut next = 0;
        loop {
            let source = {
                let mut slots = self.slots.borrow_mut();
                let Some(node) = node_mut(&mut slots, id) else {
                    return false;
                };
                match node.state() {
                    Some(State::Dirty) => return true,
                    Some(State::Check) => {}
                    _ => return false,
                }
                let source = node.sources().and_then(|sources| sources.get(next));
                let Some(source) = source.map(|link| link.id) else {
                    node.set_state(State::Clean);
                    return false;
                };
                source
            };
            self.refresh(source);
            next += 1;
        }
    }

    // What waits.

    /// Whether the interface calls the program now.
    pub(crate) fn runs_now(self: &Rc<Self>) -> bool {
        current().is_some_and(|running| Rc::ptr_eq(&running, self))
    }

    /// Whether something waits to run.
    pub(crate) fn waits(&self) -> bool {
        !self.queue.borrow().is_empty()
    }

    /// A new settling starts, which counts how many times each observer runs in it.
    pub(crate) fn settle(&self) {
        self.settling.set(self.settling.get().wrapping_add(1));
    }

    /// The next observer that is to run, and what it runs; none once nothing waits.
    ///
    /// # Panics
    ///
    /// If the observer ran [`MOST_RUNS`] times since the settling started.
    pub(crate) fn next(self: &Rc<Self>) -> Option<(Id, Work)> {
        loop {
            let observer = self.next_turn()?;
            if !self.must_run(observer) {
                continue;
            }
            let mut slots = self.slots.borrow_mut();
            let Some(Node {
                kind: Kind::Observer(held),
                made,
            }) = node_mut(&mut slots, observer)
            else {
                continue;
            };
            if held.settling != self.settling.get() {
                (held.settling, held.runs) = (self.settling.get(), 0);
            }
            held.runs += 1;
            assert!(
                held.runs <= MOST_RUNS,
                "what was made at {made} ran {MOST_RUNS} times without an end: it writes a signal that \
                 it reads\n  fix: work the value out in a `Memo`, or read the signal that it writes by \
                 `get_untracked`"
            );
            if let Some(work) = held.work.clone() {
                return Some((observer, work));
            }
        }
    }

    /// How many times an observer ran, or a memo was worked out, since last asked.
    pub(crate) fn take_runs(&self) -> usize {
        self.runs.take()
    }

    // What goes.

    /// `id`, an element's scope or observer, goes: what it runs again is run no more, now; the values
    /// that it made can be read until all is still ([`clear_left`](Self::clear_left)), by the handlers
    /// of what went with it.
    pub(crate) fn leave(&self, id: Id) {
        self.leave_all(vec![id]);
    }

    fn leave_all(&self, leaving: Vec<Id>) {
        let mut drops = Drops::default();
        self.leave_into(leaving, &mut drops);
        drops.rethrow();
    }

    /// The same of all of `leaving`, their closures and their tasks dropped by `drops`.
    pub(crate) fn leave_into(&self, mut leaving: Vec<Id>, drops: &mut Drops) {
        // Their closures and their tasks, dropped last, which is the program's to do: nothing is half gone
        // then.
        let mut gone = Vec::new();
        while let Some(id) = leaving.pop() {
            let at_once = {
                let slots = self.slots.borrow();
                match node(&slots, id).map(|node| &node.kind) {
                    Some(Kind::Observer(_) | Kind::Task(_)) => true,
                    Some(_) => false,
                    None => continue,
                }
            };
            if !at_once {
                let owned = match node_mut(&mut self.slots.borrow_mut(), id) {
                    Some(Node {
                        kind: Kind::Scope(scope),
                        ..
                    }) => std::mem::take(&mut scope.owned),
                    _ => Vec::new(),
                };
                leaving.extend(owned);
                self.left.borrow_mut().push(id);
                self.note_leaving();
                continue;
            }
            self.unfollow(id);
            let mut node = self.empty(&mut self.slots.borrow_mut(), id);
            if let Some(Kind::Observer(observer)) = node.as_mut().map(|node| &mut node.kind) {
                if observer.rank != Rank::Value {
                    self.went.borrow_mut().insert(id);
                }
                leaving.append(&mut observer.owned);
            }
            gone.extend(node.filter(Node::holds_code));
        }
        for node in gone {
            node.let_go(drops);
        }
    }

    /// Drops what [left](Self::leave): what stays and read it is marked, as for a change.
    pub(crate) fn clear_left(self: &Rc<Self>) {
        let mut drops = Drops::default();
        self.leave_into(self.strays.take(), &mut drops);
        let acts = self.acts_in_leaving();
        self.left_is_gone();
        self.went.borrow_mut().clear();
        let mut widowed = Vec::new();
        loop {
            let left = self.left.take();
            if left.is_empty() {
                break;
            }
            for id in left {
                self.unfollow(id);
                let Some(node) = self.empty(&mut self.slots.borrow_mut(), id) else {
                    continue;
                };
                widowed.extend(
                    node.readers()
                        .map(|readers| dirty(readers))
                        .into_iter()
                        .flatten(),
                );
                if let Kind::Memo(memo) = &node.kind {
                    self.leave_into(memo.owned.clone(), &mut drops);
                }
                node.let_go(&mut drops);
            }
        }
        if acts.is_some() && !widowed.is_empty() {
            self.note();
        }
        // What went with it, a memo's, left because of it too.
        self.left_is_gone();
        self.mark_all(widowed);
        drops.rethrow();
    }

    /// The reads by builders that run once, since last asked.
    pub(crate) fn take_read_once(&self) -> Vec<ReadOnce> {
        self.read_once.take()
    }

    fn made(&self, id: Id) -> At {
        node(&self.slots.borrow(), id).map_or(Location::caller(), |node| node.made)
    }

    // A builder tried beside the one that stays.

    /// Runs `run`, a builder like the one of `observer`, for nothing: each signal that it makes is the one
    /// that the observer's last run made there, an effect none, and it follows nothing.
    pub(crate) fn tried<R>(self: &Rc<Self>, observer: Id, run: impl FnOnce() -> R) -> R {
        let made = match node(&self.slots.borrow(), observer).map(|node| &node.kind) {
            Some(Kind::Observer(observer)) => observer.owned.clone(),
            _ => Vec::new(),
        };
        let before = self.replay.replace(Some(Replay { made, next: 0 }));
        let replaying = Replaying {
            graph: self,
            before,
        };
        let mut scope = None;
        let within = self.within.get();
        let around = (within.around, within.place);
        let given = self.within_scope(&mut scope, Reader::None, around, run);
        drop(replaying);
        if let Some(scope) = scope {
            self.leave(scope);
        }
        given
    }

    /// Whether a builder is tried now.
    pub(crate) fn tries(&self) -> bool {
        self.replay.borrow().is_some()
    }

    /// The next signal made at `made` by the last run of the builder tried now, where it holds a value of
    /// the type of `like`.
    fn replayed(&self, made: At, like: &Value) -> Option<Handle> {
        let mut replay = self.replay.borrow_mut();
        let replay = replay.as_mut()?;
        let slots = self.slots.borrow();
        let found = (replay.next..replay.made.len()).find(|&at| {
            node(&slots, replay.made[at]).is_some_and(|node| {
                let same = matches!(&node.kind, Kind::Signal { value, .. }
                    if value.try_borrow().is_ok_and(|held| (*held).type_id() == (*like.borrow()).type_id()));
                same && node.made == made
            })
        })?;
        replay.next = found + 1;
        Some(self.handle(replay.made[found], made))
    }
}

impl Drop for Graph {
    fn drop(&mut self) {
        unregister(self.number);
    }
}
