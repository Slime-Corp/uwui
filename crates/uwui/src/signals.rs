//! Signals, brought from the prototypes of the branch `m6d1c-bench` and given what E1's contract
//! asks: every write notes who caused it, and what waits, the memos and the bindings, runs under the
//! least trusted cause of all that was written since anything last ran. The rule asks nothing of
//! which signal a binding reads: one that was not run yet, or that reads another signal than
//! before, follows no change of it, and would run an agent's under the person's name. What one
//! cause did runs before another's begins, so that they seldom meet. A task keeps its own.
//!
//! One thread, one graph for each program ([`Signals`]). A read inside a memo or a binding
//! subscribes it; a signal that changes marks its memos stale and queues its bindings, which
//! [`Signals::update`] runs, the memos first, each binding given the interface.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::future::Future;
use std::marker::PhantomData;
use std::panic::Location;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use crate::action::{Action, ActionKind, Origin};
use crate::time::Instant;
use crate::tree::{ElementId, Ui};

/// A node of the graph: its place, and the generation of that place, so that the id of a node
/// disposed names no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id {
    index: u32,
    generation: u32,
}

type Value = Rc<RefCell<dyn Any>>;
type Binding = Rc<RefCell<dyn FnMut(&mut Ui)>>;
type Handler = Rc<dyn Fn(&mut Ui, &Action)>;
type TaskFuture = Pin<Box<dyn Future<Output = ()>>>;

enum Kind {
    Signal,
    Memo(Rc<dyn Fn() -> bool>),
    Binding(Binding),
    Scope,
}

struct Node {
    kind: Kind,
    value: Option<Value>,
    subscribers: Vec<Id>,
    sources: Vec<Id>,
    owner: Option<Id>,
    owned: Vec<Id>,
    cleanups: Vec<Box<dyn FnOnce()>>,
    stale: bool,
    queued: bool,
    /// Moves at each change of its value.
    version: u64,
    /// The elements whose drawing, measure or meaning read it, each with its interface's number.
    watchers: Vec<(u64, ElementId)>,
    /// Who last wrote its value, a memo's the least trusted of those that it read.
    by: Origin,
    /// Which write gave it its value.
    written: u64,
    /// Where it was made, which a read of it once it is gone tells.
    made: &'static Location<'static>,
}

struct Slot {
    generation: u32,
    node: Option<Node>,
    /// Where the node that was there last was made.
    made: Option<&'static Location<'static>>,
}

pub(crate) struct Runtime {
    slots: RefCell<Vec<Slot>>,
    free: RefCell<Vec<u32>>,
    observer: Cell<Option<Id>>,
    owner: Cell<Id>,
    /// An element's scope that its call left empty, for the next call.
    spare: Cell<Option<Id>>,
    stale: RefCell<VecDeque<Id>>,
    queue: RefCell<VecDeque<Id>>,
    /// Who causes what runs now.
    cause: Cell<Origin>,
    /// How many writes were made.
    writes: Cell<u64>,
    /// How many were, as the task that runs began; none outside one.
    began: Cell<Option<u64>>,
    /// How many were, as the person last typed.
    typed: Cell<u64>,
    /// The least trusted cause of what was written, or made to wait, since what waits last ran.
    written: Cell<Option<Origin>>,
    /// The same, since the last frame.
    lately: Cell<Option<Origin>>,
    /// Whether causes are carried: turned off only to measure what they cost.
    causes: Cell<bool>,
    /// The elements whose reads changed, for their interfaces' next frames.
    told: RefCell<Vec<(u64, ElementId)>>,
    handlers: RefCell<HashMap<ElementId, Vec<(Id, Handler)>>>,
    tasks: Tasks,
    runs: Cell<usize>,
}

/// A value put in a cell for as long as this lasts, a panic's unwinding included: then what was
/// there is back.
struct Put<'a, T: Copy>(&'a Cell<T>, T);

impl<'a, T: Copy> Put<'a, T> {
    fn new(cell: &'a Cell<T>, value: T) -> Self {
        Self(cell, cell.replace(value))
    }
}

impl<T: Copy> Drop for Put<'_, T> {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

impl Runtime {
    /// Drops what the program and its widgets left in the graph, each apart; gives how many
    /// panicked.
    fn let_go(&mut self) -> usize {
        use crate::tree::let_go;
        let mut panicked = 0;
        for task in self.tasks.slots.get_mut() {
            panicked += usize::from(let_go(task.future.take()));
        }
        for slot in self.slots.get_mut() {
            let Some(node) = slot.node.take() else {
                continue;
            };
            panicked += usize::from(let_go(node.kind)) + usize::from(let_go(node.value));
            panicked += (node.cleanups.into_iter().map(let_go).map(usize::from)).sum::<usize>();
        }
        for (_, handlers) in self.handlers.get_mut().drain() {
            panicked += (handlers.into_iter().map(let_go).map(usize::from)).sum::<usize>();
        }
        panicked
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.let_go();
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<Runtime>>> = const { RefCell::new(None) };
}

fn current() -> Rc<Runtime> {
    CURRENT.with(|current| {
        current
            .borrow()
            .clone()
            .expect("a signal used within `Signals::enter`")
    })
}

/// A program's graph of signals, its bindings, its handlers and its tasks.
#[derive(Clone)]
pub struct Signals(Rc<Runtime>);

impl Signals {
    /// An empty graph, whose tasks ask the host for a frame through `waker` when another thread
    /// wakes them.
    pub fn new(waker: Waker) -> Self {
        let root = Id {
            index: 0,
            generation: 0,
        };
        Self(Rc::new(Runtime {
            slots: RefCell::new(vec![Slot {
                generation: 0,
                node: Some(Node::new(Kind::Scope, None, None, Location::caller())),
                made: None,
            }]),
            free: RefCell::default(),
            observer: Cell::new(None),
            owner: Cell::new(root),
            spare: Cell::new(None),
            stale: RefCell::default(),
            queue: RefCell::default(),
            cause: Cell::new(Origin::Program),
            writes: Cell::new(0),
            began: Cell::new(None),
            typed: Cell::new(0),
            written: Cell::new(None),
            lately: Cell::new(None),
            causes: Cell::new(true),
            told: RefCell::default(),
            handlers: RefCell::default(),
            tasks: Tasks::new(waker),
            runs: Cell::new(0),
        }))
    }

    /// Drops the graph, whatever a panic left of it, and gives how much of what it held panicked
    /// again as it went, for the host to count: each goes apart. None while a clone of it is left.
    pub fn close(self) -> Option<usize> {
        Rc::into_inner(self.0).map(|mut runtime| runtime.let_go())
    }

    /// Whether each change carries its cause: on, but where a benchmark measures what it costs.
    pub fn carry_causes(&self, carry: bool) {
        self.0.causes.set(carry);
    }

    /// Runs `run` with this graph as the thread's.
    pub fn enter<R>(&self, run: impl FnOnce() -> R) -> R {
        struct Restore(Option<Rc<Runtime>>, Option<(Rc<Runtime>, Origin)>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let before = self.0.take();
                CURRENT.with(|current| *current.borrow_mut() = before);
                if let Some((runtime, cause)) = self.1.take() {
                    runtime.cause.set(cause);
                }
            }
        }
        let before = CURRENT.with(|current| current.borrow_mut().replace(Rc::clone(&self.0)));
        let within = before
            .as_ref()
            .is_some_and(|before| Rc::ptr_eq(before, &self.0));
        let cause = (!within).then(|| (Rc::clone(&self.0), self.0.cause.get()));
        let _restore = Restore(before, cause);
        run()
    }

    /// Runs `run` within the graph as `cause` did it: what it writes, starts or makes carries it.
    pub fn caused_by<R>(&self, cause: Origin, run: impl FnOnce() -> R) -> R {
        self.enter(|| self.0.under(cause, run))
    }

    /// Gives each action that `ui` queued to the handlers of its element, under its origin, and
    /// gives back those that none takes.
    pub fn dispatch(&self, ui: &mut Ui) -> Vec<Action> {
        let mut left = Vec::new();
        for action in ui.take_actions() {
            let handlers: Vec<Handler> = action
                .element
                .and_then(|id| {
                    let handlers = self.0.handlers.borrow();
                    let each = handlers.get(&id)?.iter();
                    Some(each.map(|(_, handler)| Rc::clone(handler)).collect())
                })
                .unwrap_or_default();
            if handlers.is_empty() {
                left.push(action);
                continue;
            }
            // What another cause left waiting runs first, in its own name.
            self.enter(|| self.0.turn_to(action.origin, ui));
            for handler in handlers {
                self.caused_by(action.origin, || {
                    ui.as_origin(action.origin, |ui| handler(ui, &action));
                });
            }
        }
        left
    }

    /// Runs what waits at the time `now`: the timers due and the tasks woken, then the memos and
    /// the bindings that changes woke, each under its cause, until nothing waits.
    pub fn update(&self, ui: &mut Ui, now: Instant) {
        self.enter(|| {
            self.0.tasks.advance(now);
            loop {
                // A list scrolled to rows that its builder has not built has that binding run.
                for builder in ui.bindings_asked() {
                    self.0.run_again(builder);
                }
                let polled = self.0.poll_tasks(ui);
                let ran = self.0.flush(ui);
                if !polled && !ran {
                    break;
                }
            }
            self.0.tasks.woken.asked.store(false, Ordering::SeqCst);
        });
    }

    /// The first time that a timer waits for.
    pub fn next_due(&self) -> Option<Instant> {
        let timers = self.0.tasks.clock.timers.borrow();
        timers.first_key_value().map(|(&(at, _), _)| at)
    }

    /// The memos worked out and the bindings run since last asked.
    pub fn take_runs(&self) -> usize {
        self.0.runs.replace(0)
    }
}

/// A value that what reads it follows.
pub struct Signal<T> {
    id: Id,
    of: PhantomData<fn() -> T>,
}

/// A value worked out from signals, again only when one that it read changed.
pub struct Memo<T> {
    id: Id,
    of: PhantomData<fn() -> T>,
}

macro_rules! handle {
    ($name:ident, $held:ty, $given:expr) => {
        impl<T> Clone for $name<T> {
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<T> Copy for $name<T> {}
        impl<T> PartialEq for $name<T> {
            fn eq(&self, other: &Self) -> bool {
                self.id == other.id
            }
        }
        impl<T> std::fmt::Debug for $name<T> {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}(#{})", stringify!($name), self.id.index)
            }
        }
        impl<T: 'static> Read<T> for $name<T> {}
        impl<T: 'static> sealed::Source for $name<T> {
            fn id(&self) -> Id {
                self.id
            }
        }
        impl<T: 'static> $name<T> {
            /// Its value, which what runs now follows.
            ///
            /// # Panics
            ///
            /// Once its scope is gone, naming where it was made and where it is read.
            #[track_caller]
            pub fn get(&self) -> T
            where
                T: Clone,
            {
                self.with(T::clone)
            }

            /// Its value; none once its scope is gone.
            pub fn try_get(&self) -> Option<T>
            where
                T: Clone,
            {
                let runtime = current();
                runtime.alive(self.id).then(|| self.with(T::clone))
            }

            /// Reads its value in place, which what runs now follows.
            ///
            /// # Panics
            ///
            /// As its `get`.
            #[track_caller]
            pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
                let value = current().read(self.id, Location::caller());
                let value = value.borrow();
                let held: &$held = value.downcast_ref().expect("a value of its type");
                let given: fn(&$held) -> &T = $given;
                read(given(held))
            }
        }
    };
}

handle!(Signal, T, |held| held);
handle!(Memo, Option<T>, |held| held
    .as_ref()
    .expect("worked out before it is read"));

pub(crate) mod sealed {
    pub trait Source {
        fn id(&self) -> super::Id;
    }
}

/// What a behaviour may read of the graph: a [`Signal`] or a [`Memo`].
pub trait Read<T>: sealed::Source {}

impl<T: 'static> Signal<T> {
    /// Changes its value, and tells what reads it, under the cause of what runs now. A write once
    /// its scope is gone is dropped, with a message.
    #[track_caller]
    pub fn update(&self, change: impl FnOnce(&mut T)) {
        let runtime = current();
        if runtime.causes.get() && runtime.cause.get() == Origin::Program {
            let by = node(&runtime.slots.borrow(), self.id).map_or(Origin::Program, |node| node.by);
            runtime.cause.set(Origin::Program.least(by));
        }
        self.write(change);
    }

    #[track_caller]
    fn write(&self, change: impl FnOnce(&mut T)) {
        let runtime = current();
        if !runtime.alive(self.id) {
            tracing::warn!(
                made = %runtime.made(self.id),
                written = %Location::caller(),
                "a signal written once its scope is gone: the write is dropped"
            );
            return;
        }
        let value = runtime.value(self.id);
        change(
            value
                .borrow_mut()
                .downcast_mut()
                .expect("a value of its type"),
        );
        let cause = runtime.cause.get();
        if let Some(node) = node_mut(&mut runtime.slots.borrow_mut(), self.id) {
            node.by = cause;
            node.written = runtime.writes.get() + 1;
            runtime.writes.set(node.written);
        }
        runtime.wrote(cause);
        runtime.changed(self.id);
    }

    /// Gives it `value`: nothing runs where it is the one that it holds.
    #[track_caller]
    pub fn set(&self, value: T)
    where
        T: PartialEq,
    {
        let runtime = current();
        if runtime.alive(self.id) {
            let held = runtime.value(self.id);
            if held.borrow().downcast_ref::<T>() == Some(&value) {
                let cause = runtime.cause.get();
                if let Some(node) = node_mut(&mut runtime.slots.borrow_mut(), self.id)
                    && node.by.is_agent()
                {
                    node.by = cause;
                }
                return;
            }
        }
        self.write(|held| *held = value);
    }
}

/// A signal of `value`, of the scope that makes it.
#[track_caller]
pub fn signal<T: 'static>(value: T) -> Signal<T> {
    let cell: Value = Rc::new(RefCell::new(value));
    let runtime = current();
    let mut node = Node::new(
        Kind::Signal,
        Some(cell),
        Some(runtime.owner.get()),
        Location::caller(),
    );
    node.by = runtime.cause.get();
    Signal {
        id: runtime.insert(node),
        of: PhantomData,
    }
}

/// A value that `work` works out from what it reads.
#[track_caller]
pub fn memo<T: PartialEq + 'static>(work: impl Fn() -> T + 'static) -> Memo<T> {
    let runtime = current();
    let id = runtime.insert_memo(work, Location::caller());
    Memo {
        id,
        of: PhantomData,
    }
}

/// Runs `run` with the interface now, or at the next [`Signals::update`], and again each time that
/// what it read changes, under the least trusted cause of those changes.
#[track_caller]
pub fn effect(run: impl FnMut(&mut Ui) + 'static) {
    let runtime = current();
    let binding: Binding = Rc::new(RefCell::new(run));
    let mut node = Node::new(
        Kind::Binding(binding),
        None,
        Some(runtime.owner.get()),
        Location::caller(),
    );
    node.queued = true;
    node.by = runtime.cause.get();
    runtime.wrote(runtime.cause.get());
    let id = runtime.insert(node);
    runtime.queue.borrow_mut().push_back(id);
}

/// A part of the graph disposed at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope(Id);

impl Scope {
    /// A scope of the one that makes it.
    #[track_caller]
    pub fn new() -> Self {
        let runtime = current();
        let node = Node::new(
            Kind::Scope,
            None,
            Some(runtime.owner.get()),
            Location::caller(),
        );
        Self(runtime.insert(node))
    }

    /// Runs `run`, what it makes the scope's.
    pub fn run<R>(self, run: impl FnOnce() -> R) -> R {
        let runtime = current();
        let _owner = Put::new(&runtime.owner, self.0);
        run()
    }

    /// Disposes what it holds: its tasks are cancelled, its bindings run no more.
    pub fn dispose(self) {
        current().dispose(self.0);
    }
}

impl Default for Scope {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

/// Runs `handler` for each action on `element`, under the action's origin, until the scope that
/// asks it goes.
pub fn on_action(element: ElementId, handler: impl Fn(&mut Ui, &Action) + 'static) {
    let runtime = current();
    let owner = runtime.owner.get();
    let mut handlers = runtime.handlers.borrow_mut();
    let held = handlers.entry(element).or_default();
    held.push((owner, Rc::new(handler)));
    drop(handlers);
    let weak = Rc::downgrade(&runtime);
    runtime.on_cleanup(move || {
        if let Some(runtime) = weak.upgrade()
            && let Some(held) = runtime.handlers.borrow_mut().get_mut(&element)
        {
            held.retain(|(each, _)| *each != owner);
        }
    });
}

/// Runs `handler` at each press of `element`, under the press's origin.
pub fn on_press(element: ElementId, handler: impl Fn(&mut Ui) + 'static) {
    on_action(element, move |ui, action| {
        if action.kind == ActionKind::Press {
            handler(ui);
        }
    });
}

/// Who causes what runs now.
pub fn cause() -> Origin {
    current().cause.get()
}

impl Runtime {
    /// Runs `run` as `cause` did it.
    fn under<R>(&self, cause: Origin, run: impl FnOnce() -> R) -> R {
        if !self.causes.get() {
            return run();
        }
        let _cause = Put::new(&self.cause, cause);
        run()
    }

    fn insert_memo<T: PartialEq + 'static>(
        &self,
        work: impl Fn() -> T + 'static,
        made: &'static Location<'static>,
    ) -> Id {
        let value: Rc<RefCell<Option<T>>> = Rc::new(RefCell::new(None));
        let cell = Rc::clone(&value);
        let compute = Rc::new(move || {
            let worked = work();
            let changed = cell.borrow().as_ref() != Some(&worked);
            if changed {
                *cell.borrow_mut() = Some(worked);
            }
            changed
        });
        let mut node = Node::new(
            Kind::Memo(compute),
            Some(value),
            Some(self.owner.get()),
            made,
        );
        node.stale = true;
        self.insert(node)
    }

    /// A scope that nothing owns, an element's: its element disposes it, else the graph's end. The
    /// one that the last call left empty, if there is one.
    fn insert_scope(&self) -> Id {
        self.spare
            .take()
            .unwrap_or_else(|| self.insert(Node::new(Kind::Scope, None, None, Location::caller())))
    }

    fn insert(&self, node: Node) -> Id {
        let owner = node.owner;
        let made = node.made;
        let mut slots = self.slots.borrow_mut();
        let id = match self.free.borrow_mut().pop() {
            Some(index) => {
                let slot = &mut slots[index as usize];
                slot.node = Some(node);
                slot.made = Some(made);
                Id {
                    index,
                    generation: slot.generation,
                }
            }
            None => {
                slots.push(Slot {
                    generation: 0,
                    node: Some(node),
                    made: Some(made),
                });
                Id {
                    index: (slots.len() - 1) as u32,
                    generation: 0,
                }
            }
        };
        if let Some(owner) = owner.and_then(|owner| node_mut(&mut slots, owner)) {
            owner.owned.push(id);
        }
        id
    }

    fn on_cleanup(&self, cleanup: impl FnOnce() + 'static) {
        if let Some(owner) = node_mut(&mut self.slots.borrow_mut(), self.owner.get()) {
            owner.cleanups.push(Box::new(cleanup));
        }
    }

    fn alive(&self, id: Id) -> bool {
        node(&self.slots.borrow(), id).is_some()
    }

    /// Where the node `id` was made, gone or not.
    fn made(&self, id: Id) -> &'static Location<'static> {
        self.slots
            .borrow()
            .get(id.index as usize)
            .and_then(|slot| slot.made)
            .unwrap_or(Location::caller())
    }

    fn value(&self, id: Id) -> Value {
        let slots = self.slots.borrow();
        let node = node(&slots, id).expect("a node that is there");
        Rc::clone(node.value.as_ref().expect("a node that holds a value"))
    }

    fn read(&self, id: Id, at: &'static Location<'static>) -> Value {
        let stale = node(&self.slots.borrow(), id).map(|node| node.stale);
        let Some(stale) = stale else {
            panic!(
                "a signal made at {} was read at {at} once its scope was gone",
                self.made(id)
            );
        };
        if stale {
            self.work_out(id);
        }
        // What the program does of itself on what an agent wrote, however long ago, is the agent's.
        if self.causes.get() && !self.cause.get().is_agent() {
            let (by, written) = node(&self.slots.borrow(), id)
                .map_or((Origin::Program, 0), |node| (node.by, node.written));
            let since = self.began.get().is_some_and(|began| written > began);
            if self.cause.get() == Origin::Program || since {
                self.cause.set(self.cause.get().least(by));
            }
        }
        if let Some(observer) = self.observer.get() {
            self.subscribe(observer, id);
        }
        self.value(id)
    }

    fn subscribe(&self, observer: Id, source: Id) {
        let mut slots = self.slots.borrow_mut();
        let Some(node) = node_mut(&mut slots, source) else {
            return;
        };
        if node.subscribers.contains(&observer) {
            return;
        }
        node.subscribers.push(observer);
        if let Some(observer) = node_mut(&mut slots, observer) {
            observer.sources.push(source);
        }
    }

    fn unsubscribe(&self, id: Id) {
        let mut slots = self.slots.borrow_mut();
        let sources =
            node_mut(&mut slots, id).map_or(Vec::new(), |node| std::mem::take(&mut node.sources));
        for source in sources {
            if let Some(source) = node_mut(&mut slots, source) {
                source.subscribers.retain(|&subscriber| subscriber != id);
            }
        }
    }

    fn run_tracked<R>(&self, id: Id, run: impl FnOnce() -> R) -> R {
        self.unsubscribe(id);
        // What its last run made, a handler, a task or a signal, goes: each run makes its own.
        self.clear(id);
        let _observer = Put::new(&self.observer, Some(id));
        let _owner = Put::new(&self.owner, id);
        run()
    }

    fn work_out(&self, id: Id) {
        let compute = {
            let mut slots = self.slots.borrow_mut();
            let Some(node) = node_mut(&mut slots, id) else {
                return;
            };
            node.stale = false;
            let Kind::Memo(compute) = &node.kind else {
                return;
            };
            Rc::clone(compute)
        };
        self.runs.set(self.runs.get() + 1);
        let cause = Put::new(&self.cause, Origin::Program);
        let changed = self.run_tracked(id, || compute());
        let by = self.cause.get();
        drop(cause);
        if let Some(node) = node_mut(&mut self.slots.borrow_mut(), id) {
            node.by = by;
            if changed {
                node.written = self.writes.get();
            }
        }
        if changed {
            self.changed(id);
        }
    }

    /// Has the binding `id` run again, though nothing that it read changed.
    fn run_again(&self, id: Id) {
        let mut slots = self.slots.borrow_mut();
        if let Some(node) = node_mut(&mut slots, id)
            && !std::mem::replace(&mut node.queued, true)
        {
            self.queue.borrow_mut().push_back(id);
        }
    }

    /// Notes that `cause` wrote something, or made something wait.
    fn wrote(&self, cause: Origin) {
        if !self.causes.get() {
            return;
        }
        let least = |before: Origin| before.least(cause);
        self.written
            .set(Some(self.written.get().map_or(cause, least)));
        self.lately
            .set(Some(self.lately.get().map_or(cause, least)));
    }

    /// `cause` is about to act: what another one left waiting runs first.
    fn turn_to(&self, cause: Origin, ui: &mut Ui) {
        if self.written.get().is_some_and(|written| written != cause) {
            self.flush(ui);
        }
    }

    /// Tells what reads `id` that it changed: its memos are stale, its bindings wait to
    /// run, and the elements that read it are checked at their next frame.
    fn changed(&self, id: Id) {
        let mut slots = self.slots.borrow_mut();
        let Some(node) = node_mut(&mut slots, id) else {
            return;
        };
        node.version += 1;
        self.told.borrow_mut().extend_from_slice(&node.watchers);
        // Taken out and put back, not cloned: a change allocates nothing.
        let subscribers = std::mem::take(&mut node.subscribers);
        for &subscriber in &subscribers {
            let Some(node) = node_mut(&mut slots, subscriber) else {
                continue;
            };
            match node.kind {
                Kind::Memo(_) if !node.stale => {
                    node.stale = true;
                    self.stale.borrow_mut().push_back(subscriber);
                }
                Kind::Binding(_) if !node.queued => {
                    node.queued = true;
                    self.queue.borrow_mut().push_back(subscriber);
                }
                _ => {}
            }
        }
        if let Some(node) = node_mut(&mut slots, id) {
            node.subscribers = subscribers;
        }
    }

    /// Runs what waits, the memos first, until nothing does; gives whether anything ran.
    fn flush(&self, ui: &mut Ui) -> bool {
        let mut ran = false;
        let mut cause = self.written.take().unwrap_or(Origin::Program);
        loop {
            // What runs may write in another's name.
            if let Some(written) = self.written.take() {
                cause = cause.least(written);
            }
            let memo = self.stale.borrow_mut().pop_front();
            if let Some(memo) = memo {
                if node(&self.slots.borrow(), memo).is_some_and(|node| node.stale) {
                    self.work_out(memo);
                    ran = true;
                }
                continue;
            }
            let Some(binding) = self.queue.borrow_mut().pop_front() else {
                return ran;
            };
            let (run, made_by) = {
                let mut slots = self.slots.borrow_mut();
                let Some(node) = node_mut(&mut slots, binding) else {
                    continue;
                };
                node.queued = false;
                let Kind::Binding(run) = &node.kind else {
                    continue;
                };
                (Rc::clone(run), node.by)
            };
            let cause = if cause == Origin::Program {
                cause.least(made_by)
            } else {
                cause
            };
            ran = true;
            self.runs.set(self.runs.get() + 1);
            if self.causes.get() {
                self.under(cause, || {
                    ui.as_origin(cause, |ui| {
                        self.run_tracked(binding, || (run.borrow_mut())(ui));
                    });
                });
            } else {
                self.run_tracked(binding, || (run.borrow_mut())(ui));
            }
        }
    }

    /// Disposes what `id` owns, and not itself.
    fn clear(&self, id: Id) {
        let (owned, cleanups) = {
            let mut slots = self.slots.borrow_mut();
            let Some(node) = node_mut(&mut slots, id) else {
                return;
            };
            (
                std::mem::take(&mut node.owned),
                std::mem::take(&mut node.cleanups),
            )
        };
        for owned in owned {
            self.dispose(owned);
        }
        for cleanup in cleanups {
            cleanup();
        }
    }

    fn dispose(&self, id: Id) {
        let Some(owner) = node(&self.slots.borrow(), id).map(|node| node.owner) else {
            return;
        };
        self.clear(id);
        self.unsubscribe(id);
        let mut slots = self.slots.borrow_mut();
        if let Some(owner) = owner.and_then(|owner| node_mut(&mut slots, owner)) {
            owner.owned.retain(|&owned| owned != id);
        }
        let slot = &mut slots[id.index as usize];
        slot.node = None;
        slot.generation += 1;
        self.free.borrow_mut().push(id.index);
    }

    fn poll_tasks(self: &Rc<Self>, ui: &mut Ui) -> bool {
        let mut polled = false;
        while let Ok(id) = self.tasks.ready.try_recv() {
            let taken = {
                let mut slots = self.tasks.slots.borrow_mut();
                slots
                    .get_mut(id.index as usize)
                    .filter(|slot| slot.generation == id.generation)
                    .and_then(|slot| {
                        slot.waker.0.scheduled.store(false, Ordering::Release);
                        Some((
                            slot.future.take()?,
                            slot.waker.1.clone(),
                            slot.owner,
                            slot.cause,
                            slot.began,
                        ))
                    })
            };
            let Some((mut future, waker, owner, cause, began)) = taken else {
                continue;
            };
            polled = true;
            // What comes after the person typed again answers them no more.
            let late = cause == Origin::Person && self.typed.get() > began;
            let cause = if late { Origin::Program } else { cause };
            self.turn_to(cause, ui);
            let outer = Put::new(&self.owner, owner);
            let before = Put::new(&self.cause, cause);
            let outer_began = Put::new(&self.began, Some(began));
            let done = future
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_ready();
            // What it met while it ran, a message of an agent's, lowers it from then on.
            let cause = self.cause.get();
            drop((outer, before, outer_began));
            let mut slots = self.tasks.slots.borrow_mut();
            let slot = &mut slots[id.index as usize];
            if slot.generation != id.generation {
                drop(slots);
                drop(future);
            } else if done {
                slot.generation += 1;
                self.tasks.free.borrow_mut().push(id.index);
                drop(slots);
                drop(future);
            } else {
                slot.future = Some(future);
                slot.cause = cause;
            }
        }
        polled
    }
}

impl Node {
    fn new(
        kind: Kind,
        value: Option<Value>,
        owner: Option<Id>,
        made: &'static Location<'static>,
    ) -> Self {
        Self {
            kind,
            value,
            subscribers: Vec::new(),
            sources: Vec::new(),
            owner,
            owned: Vec::new(),
            cleanups: Vec::new(),
            stale: false,
            queued: false,
            version: 0,
            watchers: Vec::new(),
            by: Origin::Program,
            written: 0,
            made,
        }
    }
}

fn node(slots: &[Slot], id: Id) -> Option<&Node> {
    let slot = slots.get(id.index as usize)?;
    (slot.generation == id.generation)
        .then_some(slot.node.as_ref())
        .flatten()
}

fn node_mut(slots: &mut [Slot], id: Id) -> Option<&mut Node> {
    let slot = slots.get_mut(id.index as usize)?;
    (slot.generation == id.generation)
        .then_some(slot.node.as_mut())
        .flatten()
}

/// A task's place, and the generation of that place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TaskId {
    index: u32,
    generation: u32,
}

struct Woken {
    ready: mpsc::Sender<TaskId>,
    /// Whether the host was asked for a frame since the last one.
    asked: AtomicBool,
    host: Waker,
}

struct TaskWaker {
    id: TaskId,
    scheduled: AtomicBool,
    woken: Arc<Woken>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        if self.scheduled.swap(true, Ordering::AcqRel) || self.woken.ready.send(self.id).is_err() {
            return;
        }
        if !self.woken.asked.swap(true, Ordering::SeqCst) {
            self.woken.host.wake_by_ref();
        }
    }
}

struct TaskSlot {
    generation: u32,
    future: Option<TaskFuture>,
    waker: (Arc<TaskWaker>, Waker),
    owner: Id,
    /// The least trusted of the cause that started it and of those it met since: what follows an
    /// `await` is the work of who caused what precedes it.
    cause: Origin,
    /// How many writes were made as it started.
    began: u64,
}

/// The time of the last update and the timers that wait on it.
struct Clock {
    now: Cell<Instant>,
    timers: RefCell<BTreeMap<(Instant, u64), Waker>>,
    next: Cell<u64>,
}

struct Tasks {
    slots: RefCell<Vec<TaskSlot>>,
    free: RefCell<Vec<u32>>,
    woken: Arc<Woken>,
    ready: mpsc::Receiver<TaskId>,
    clock: Rc<Clock>,
}

impl Tasks {
    fn new(host: Waker) -> Self {
        let (sender, ready) = mpsc::channel();
        Self {
            slots: RefCell::default(),
            free: RefCell::default(),
            woken: Arc::new(Woken {
                ready: sender,
                asked: AtomicBool::new(false),
                host,
            }),
            ready,
            clock: Rc::new(Clock {
                now: Cell::new(Instant::ZERO),
                timers: RefCell::default(),
                next: Cell::new(0),
            }),
        }
    }

    /// Moves the clock to `now`, and wakes the timers due.
    fn advance(&self, now: Instant) {
        self.woken.asked.store(true, Ordering::SeqCst);
        self.clock.now.set(self.clock.now.get().max(now));
        loop {
            let due = {
                let mut timers = self.clock.timers.borrow_mut();
                match timers.first_key_value() {
                    Some((&(at, _), _)) if at <= now => timers.pop_first(),
                    _ => None,
                }
            };
            let Some((_, waker)) = due else {
                return;
            };
            waker.wake();
        }
    }
}

/// Starts `future` as a task of the scope that runs, cancelled with it, under the cause of what
/// starts it. It keeps the least trusted cause that it ever meets, a message's among them: what
/// handles the messages of many, each under its own, is [`Receiver::each`].
pub fn spawn(future: impl Future<Output = ()> + 'static) {
    let runtime = current();
    let tasks = &runtime.tasks;
    let mut slots = tasks.slots.borrow_mut();
    let reused = tasks.free.borrow_mut().pop();
    let index = reused.unwrap_or(slots.len() as u32);
    let generation = reused.map_or(0, |index| slots[index as usize].generation);
    let id = TaskId { index, generation };
    let waker = Arc::new(TaskWaker {
        id,
        scheduled: AtomicBool::new(true),
        woken: Arc::clone(&tasks.woken),
    });
    let slot = TaskSlot {
        generation,
        future: Some(Box::pin(future)),
        waker: (Arc::clone(&waker), Waker::from(waker)),
        owner: runtime.owner.get(),
        cause: runtime.cause.get(),
        began: runtime.writes.get(),
    };
    match reused {
        Some(index) => slots[index as usize] = slot,
        None => slots.push(slot),
    }
    drop(slots);
    let _ = tasks.woken.ready.send(id);
    let weak = Rc::downgrade(&runtime);
    runtime.on_cleanup(move || {
        let Some(runtime) = weak.upgrade() else {
            return;
        };
        let future = {
            let mut slots = runtime.tasks.slots.borrow_mut();
            let slot = &mut slots[index as usize];
            if slot.generation != generation {
                return;
            }
            slot.generation += 1;
            runtime.tasks.free.borrow_mut().push(index);
            slot.future.take()
        };
        drop(future);
    });
}

/// Ends `duration` after the update that runs.
pub fn sleep(duration: Duration) -> Sleep {
    let clock = Rc::clone(&current().tasks.clock);
    Sleep {
        at: clock.now.get() + duration,
        key: None,
        clock,
    }
}

/// A timer ([`sleep`]).
pub struct Sleep {
    at: Instant,
    key: Option<(Instant, u64)>,
    clock: Rc<Clock>,
}

impl std::fmt::Debug for Sleep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sleep({:?})", self.at)
    }
}

impl Future for Sleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let this = &mut *self;
        let mut timers = this.clock.timers.borrow_mut();
        if let Some(key) = this.key.take() {
            timers.remove(&key);
        }
        if this.clock.now.get() >= this.at {
            return Poll::Ready(());
        }
        let key = (this.at, this.clock.next.get());
        this.clock.next.set(key.1 + 1);
        timers.insert(key, context.waker().clone());
        this.key = Some(key);
        Poll::Pending
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            self.clock.timers.borrow_mut().remove(&key);
        }
    }
}

struct Channel<T> {
    messages: Mutex<(VecDeque<(Origin, T)>, Option<Waker>)>,
}

/// Sends messages to the interface's thread, from any, under the cause of what made it.
pub struct Sender<T> {
    channel: Arc<Channel<T>>,
    cause: Origin,
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self {
            channel: Arc::clone(&self.channel),
            cause: self.cause,
        }
    }
}

impl<T> std::fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sender({:?})", self.cause)
    }
}

impl<T> Sender<T> {
    /// It, for what `cause` does: a carrier that takes an agent's request gives each its own.
    #[must_use]
    pub fn by(&self, cause: Origin) -> Self {
        Self {
            channel: Arc::clone(&self.channel),
            cause,
        }
    }

    /// Sends `message`.
    pub fn send(&self, message: T) {
        let mut held = self
            .channel
            .messages
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let running = CURRENT.with(|current| {
            let current = current.borrow();
            current.as_ref().map(|runtime| runtime.cause.get())
        });
        let cause = running
            .filter(|running| running.is_agent())
            .unwrap_or(self.cause);
        held.0.push_back((cause, message));
        if let Some(waker) = held.1.take() {
            waker.wake();
        }
    }
}

/// Receives the messages of a [`Sender`].
pub struct Receiver<T>(Arc<Channel<T>>);

impl<T> std::fmt::Debug for Receiver<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Receiver")
    }
}

/// A channel whose messages carry their cause.
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let channel = Arc::new(Channel {
        messages: Mutex::new((VecDeque::new(), None)),
    });
    let sender = Sender {
        channel: Arc::clone(&channel),
        cause: current().cause.get(),
    };
    (sender, Receiver(channel))
}

impl<T: 'static> Receiver<T> {
    /// The next message with its cause.
    async fn taken(&self) -> (Origin, T) {
        std::future::poll_fn(|context| {
            let mut held = self
                .0
                .messages
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match held.0.pop_front() {
                Some(message) => Poll::Ready(message),
                None => {
                    held.1 = Some(context.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
    }

    /// The next message, whose cause the task takes if it is less trusted than its own.
    pub async fn next(&self) -> T {
        let (cause, message) = self.taken().await;
        let runtime = current();
        runtime.cause.set(runtime.cause.get().least(cause));
        message
    }

    /// Handles each message under its own cause, without end.
    pub async fn each(self, mut handle: impl FnMut(T)) {
        loop {
            let (cause, message) = self.taken().await;
            let runtime = current();
            let cause = runtime.cause.get().least(cause);
            runtime.under(cause, || handle(message));
        }
    }
}

/// Runs `run` as the less trusted of `cause` and of what runs now, in the graph of the thread if it
/// has one.
pub(crate) fn no_more_trusted_than<R>(cause: Origin, run: impl FnOnce() -> R) -> R {
    let runtime = CURRENT.with(|current| current.borrow().clone());
    match runtime {
        Some(runtime) => {
            let now = runtime.cause.get();
            let least = if cause.is_agent() {
                now.least(cause)
            } else {
                now
            };
            runtime.under(least, run)
        }
        None => run(),
    }
}

/// Runs `run`, a widget's call, apart from whoever builds it: what it reads makes no builder run
/// again, and what it makes, a signal, a task or a handler, is `scope`'s, its element's, which
/// lasts as long as it does, not that of a builder's one run. The scope is made when it first holds
/// something.
pub(crate) fn apart<R>(scope: &mut Option<Scope>, run: impl FnOnce() -> R) -> R {
    let Some(runtime) = CURRENT.with(|current| current.borrow().clone()) else {
        return run();
    };
    let owner = scope.unwrap_or_else(|| Scope(runtime.insert_scope()));
    let done = {
        let _observer = Put::new(&runtime.observer, None);
        let _owner = Put::new(&runtime.owner, owner.0);
        run()
    };
    let holds = node(&runtime.slots.borrow(), owner.0)
        .is_some_and(|node| !(node.owned.is_empty() && node.cleanups.is_empty()));
    if holds || scope.is_some() {
        *scope = Some(owner);
    } else if let Some(before) = runtime.spare.replace(Some(owner.0)) {
        runtime.dispose(before);
    }
    done
}

/// The least trusted cause of what was written in the thread's graph since the last frame.
pub(crate) fn lately(forget: bool) -> Option<Origin> {
    CURRENT.with(|current| {
        let runtime = current.borrow();
        let lately = &runtime.as_ref()?.lately;
        if forget { lately.take() } else { lately.get() }
    })
}

/// The person types: what they started before is late from now on.
pub(crate) fn person_types() {
    CURRENT.with(|current| {
        if let Some(runtime) = current.borrow().as_ref() {
            runtime.writes.set(runtime.writes.get() + 1);
            runtime.typed.set(runtime.writes.get());
        }
    });
}

/// The binding that runs now, if one does.
pub(crate) fn binding() -> Option<Id> {
    CURRENT.with(|current| {
        let runtime = current.borrow();
        let runtime = runtime.as_ref()?;
        let id = runtime.observer.get()?;
        let slots = runtime.slots.borrow();
        matches!(node(&slots, id)?.kind, Kind::Binding(_)).then_some(id)
    })
}

/// Disposes `scope`, an element's that left the tree, if its graph is the thread's.
pub(crate) fn left(scope: Option<Scope>) {
    let runtime = CURRENT.with(|current| current.borrow().clone());
    if let (Some(scope), Some(runtime)) = (scope, runtime) {
        runtime.dispose(scope.0);
    }
}

/// Runs `run`, what `cause` asks of a widget now, as `cause` did it, but where what runs is an
/// agent's already.
pub(crate) fn in_the_name_of<R>(cause: Origin, run: impl FnOnce() -> R) -> R {
    let runtime = CURRENT.with(|current| current.borrow().clone());
    match runtime {
        Some(runtime) if !runtime.cause.get().is_agent() => runtime.under(cause, run),
        _ => run(),
    }
}

/// `origin`, but where the program acts of itself: then the cause of what runs in the thread's
/// graph, which what it read may have lowered.
pub(crate) fn acting(origin: Origin) -> Origin {
    if origin != Origin::Program {
        return origin;
    }
    CURRENT.with(|current| {
        let runtime = current.borrow();
        runtime
            .as_ref()
            .map_or(origin, |runtime| origin.least(runtime.cause.get()))
    })
}

/// What an interface asks of the graph for the elements whose calls read it.
pub(crate) mod watch {
    use super::{CURRENT, ElementId, Id, Location, Read, node, node_mut};

    /// The value of `source` read by `read` for the element `reader` of the interface numbered
    /// `interface`, and its version, by which the read is known to hold.
    #[track_caller]
    pub(crate) fn read<T: 'static, S: Read<T> + Copy>(
        source: S,
        interface: u64,
        reader: ElementId,
        get: impl FnOnce(&S) -> T,
    ) -> (T, Id, u64) {
        let _ = Location::caller();
        let runtime = super::current();
        // A drawing follows by the element's reads, not as a binding does.
        let value = {
            let _observer = super::Put::new(&runtime.observer, None);
            get(&source)
        };
        let id = source.id();
        let mut slots = runtime.slots.borrow_mut();
        let version = node_mut(&mut slots, id).map_or(0, |node| {
            if !node.watchers.contains(&(interface, reader)) {
                node.watchers.push((interface, reader));
            }
            node.version
        });
        (value, id, version)
    }

    /// The version of the value `id` now; none once it is gone, or outside a graph.
    pub(crate) fn version(id: Id) -> Option<u64> {
        CURRENT.with(|current| {
            let runtime = current.borrow();
            let slots = runtime.as_ref()?.slots.borrow();
            node(&slots, id).map(|node| node.version)
        })
    }

    /// The elements of `interface` whose reads changed, taken.
    pub(crate) fn take_told(interface: u64) -> Vec<ElementId> {
        CURRENT.with(|current| {
            let runtime = current.borrow();
            let Some(runtime) = runtime.as_ref() else {
                return Vec::new();
            };
            let mut told = runtime.told.borrow_mut();
            if told.is_empty() {
                return Vec::new();
            }
            let mut taken = Vec::new();
            told.retain(|&(each, id)| {
                if each == interface {
                    taken.push(id);
                }
                each != interface
            });
            taken
        })
    }
}
