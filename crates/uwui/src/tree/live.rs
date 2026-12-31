//! What an element keeps of a program's to run: the closures that give its values, the builder that
//! makes its children again, its handlers, and what its builders made to last as long as it. And what
//! runs them, between a change and the frame that shows it ([`Ui::settle`]).

mod going;
mod silent;
mod tasks;
mod values;

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::fmt;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;
use std::task::Waker;

use self::silent::Trial;
use super::children::Changes;
use super::person::Queued;
use super::{Children, Class, Element, ElementId, Key, Kind, Tooltip, Ui};
use crate::action::{Action, ActionKind};
use crate::drops::{Apart, Contained, Drops};
use crate::host::TargetId;
use crate::live::LiveValue;
use crate::signals::graph::{At, Graph, Id, Rank, Reader, Work};
use crate::tasks::woken::ProgramWaker;

/// How many times over the actions that handlers do themselves are given to handlers, before a program
/// that would never end is told.
const MOST_ROUNDS: usize = 100;
/// How many actions that handlers do in answer to a handler's are given to handlers, before the same: two
/// done for each would double them at each round.
const MOST_ANSWERS: usize = 100_000;

/// A builder that runs again.
pub(super) type Builder = Contained<Rc<dyn Fn(&mut Children<'_>)>>;

/// What an element was given to run, until the tree holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Bound {
    pub(super) values: Apart<Follow>,
    pub(super) handlers: Apart<Handler>,
}

/// A closure that gives a value of an element, and where it was given.
#[derive(Clone)]
pub(super) struct Follow {
    pub(super) made: At,
    pub(super) value: Followed,
}

/// What puts a live value's number in a kind.
type PutLive = Rc<dyn Fn(&mut Kind, f32)>;

/// The value that a closure gives, in what of the element it goes.
#[derive(Clone)]
pub(super) enum Followed {
    /// One of what its kind holds.
    Kind(Rc<dyn Fn(&mut Kind)>),
    /// Whether it has a class.
    Class {
        name: Rc<str>,
        /// Whether the closure last said that it has it.
        held: Cell<bool>,
        holds: Rc<dyn Fn() -> bool>,
    },
    Name(Rc<dyn Fn() -> String>),
    Tooltip(Rc<dyn Fn() -> String>),
    Placeholder(Rc<dyn Fn() -> String>),
    /// One that follows no signal: it is read as the element is drawn.
    Live {
        value: LiveValue,
        put: PutLive,
    },
}

/// What runs as an action comes, given it.
type ActionHandler = Rc<dyn Fn(&mut Ui, &Action)>;

/// What runs as the person or an agent acts on an element.
#[derive(Clone)]
pub(super) enum Handler {
    Press { run: Rc<dyn Fn(&mut Ui)>, made: At },
    Action { run: ActionHandler, made: At },
}

impl Followed {
    pub(super) fn class(name: &str, holds: Rc<dyn Fn() -> bool>) -> Self {
        Self::Class {
            name: name.into(),
            held: Cell::new(false),
            holds,
        }
    }
}

impl Handler {
    fn takes(&self, action: &Action) -> bool {
        match (self, &action.kind) {
            // The program's own, whatever holds the focus as the person types its shortcut, Enter or Escape.
            (_, ActionKind::Run(_) | ActionKind::Intent(_)) => false,
            (Self::Action { .. }, _) => true,
            (Self::Press { .. }, kind) => *kind == ActionKind::Press,
        }
    }

    fn made(&self) -> At {
        match self {
            Self::Press { made, .. } | Self::Action { made, .. } => made,
        }
    }

    /// The closure, by its place in memory: what two handlers are told apart by.
    fn place(&self) -> *const () {
        match self {
            Self::Press { run, .. } => Rc::as_ptr(run).cast(),
            Self::Action { run, .. } => Rc::as_ptr(run).cast(),
        }
    }
}

impl Follow {
    fn place(&self) -> *const () {
        match &self.value {
            Followed::Kind(give) => Rc::as_ptr(give).cast(),
            Followed::Class { holds, .. } => Rc::as_ptr(holds).cast(),
            Followed::Name(give) | Followed::Tooltip(give) | Followed::Placeholder(give) => {
                Rc::as_ptr(give).cast()
            }
            Followed::Live { value, .. } => value.place(),
        }
    }

    /// Puts in `element`, just described, what the closure gives.
    fn give(&self, element: &mut Element) {
        match &self.value {
            Followed::Kind(give) => give(&mut element.kind),
            Followed::Class { name, held, holds } => {
                held.set(holds());
                if held.get() {
                    element
                        .classes
                        .push(Class::given(name.to_string(), self.made));
                }
            }
            Followed::Name(give) => element.name = Some(give()),
            Followed::Tooltip(give) => element.tooltip = Some(Tooltip::new("", give())),
            Followed::Placeholder(give) => element.placeholder = Some(give()),
            Followed::Live { value, put } => {
                // Described, not drawn: the change is still to be read, for all that show it.
                put(&mut element.kind, value.get());
            }
        }
    }
}

impl PartialEq for Follow {
    fn eq(&self, other: &Self) -> bool {
        self.place() == other.place()
    }
}

impl PartialEq for Handler {
    fn eq(&self, other: &Self) -> bool {
        self.place() == other.place()
    }
}

impl fmt::Debug for Follow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "a value followed at {}", self.made)
    }
}

impl fmt::Debug for Handler {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Press { .. } => "on_press",
            Self::Action { .. } => "on_action",
        })
    }
}

/// What an element keeps to run.
#[derive(Default)]
pub(crate) struct Held {
    /// Its builder that runs again as what it read changes ([`Children::live`]).
    live: Option<Live>,
    /// What its builder made at its last run, where [`Ui::build`] or [`Ui::view`] ran it.
    run: Option<Id>,
    /// Whether that builder runs once ([`Ui::view`]).
    once: bool,
    /// What lasts as long as the element: what [`Children::once`] and its handlers made.
    scope: Option<Id>,
    /// What [`Children::once`] gave, by its names.
    kept: Apart<(Key, Box<dyn Any>)>,
    /// The closures that give its values, each with what runs it again.
    values: Apart<(Id, Follow)>,
    handlers: Apart<Handler>,
}

struct Live {
    observer: Id,
    /// The type of its builder's closure.
    code: TypeId,
    /// What gave that builder ([`Ui::given_by`]), and may have made what it captured.
    given_by: Id,
    builder: Builder,
}

/// What the interface runs of the program's.
pub(super) struct Lives {
    pub(super) graph: Rc<Graph>,
    /// The handlers of the elements that went, whose last actions may wait.
    departed: Vec<(ElementId, Apart<Handler>)>,
    /// The builders given again to children that keep their first, to be tried in a debug build.
    later: Apart<(ElementId, At, Builder)>,
    /// What the builder tried now gives, for nothing.
    pub(super) trial: Trial,
    /// The live values that elements show.
    shown: Vec<values::Shown>,
    /// What the program wakes the host by ([`Ui::waker`]).
    pub(super) waker: Waker,
    /// How many times a handler let what waited run first, since the interface was last still.
    turns: usize,
    /// Whether one does now.
    turning: bool,
}

impl Lives {
    pub(super) fn new() -> Self {
        let graph = Graph::new();
        let woken = Arc::clone(&graph.tasks.woken);
        Self {
            waker: Waker::from(Arc::new(ProgramWaker(woken))),
            graph,
            departed: Vec::new(),
            later: Apart::default(),
            trial: Trial::default(),
            shown: Vec::new(),
            turns: 0,
            turning: false,
        }
    }
}

/// An interface that settles, until this goes, by a panic too: what wakes it from then on asks the host again.
struct Settling<'a>(&'a Graph);

impl Drop for Settling<'_> {
    fn drop(&mut self) {
        self.0.tasks.rest();
    }
}

impl Ui {
    /// Runs `view`, a program's view, which gives `parent` its children, now and once: what they show
    /// follows the [signals](crate::signals) that the closures given them read. Given again, a view
    /// replaces the one before, and what that one made goes.
    ///
    /// # Panics
    ///
    /// If `parent` names nothing.
    pub fn view(&mut self, parent: ElementId, view: impl FnOnce(&mut Children<'_>)) {
        self.run_builder(parent, true, view);
        self.node_mut(parent).expect("built above").built = None;
    }

    /// Runs `make`, what it makes, signals, memos and effects, lasting as long as the interface: for the
    /// state that a program keeps apart from its view. In a view, they go with what makes them.
    ///
    /// ```
    /// # use uwui::signals::Signal;
    /// # use uwui::text::Fonts;
    /// # use uwui::tree::Ui;
    /// let ui = Ui::new(Fonts::new());
    /// let volume = ui.in_scope(|| Signal::new(0.5));
    /// volume.set(0.8);
    /// ```
    pub fn in_scope<R>(&self, make: impl FnOnce() -> R) -> R {
        self.lives.graph.within_root(make)
    }

    /// Runs what waits until nothing does: the handlers of the actions that came, then what follows the
    /// signals that changed, the closures of elements, builders and effects, each once however many of
    /// its signals changed; then the [tasks](crate::tasks) woken, and what follows the signals that they
    /// wrote. [`Ui::frame`] does so first; a host does so before it asks whether a frame is
    /// needed ([`Ui::needs_frame`]), so that a change that shows nothing draws nothing. Nothing happens
    /// within what the interface itself calls, a view, a handler.
    ///
    /// # Panics
    ///
    /// Where what runs again changes, each time, what it reads itself; where a handler does, each time, an
    /// action that it takes itself, 100 times in a row, or handlers answer 100,000 actions of handlers.
    pub fn settle(&mut self) {
        let graph = Rc::clone(&self.lives.graph);
        if graph.runs_now() {
            return;
        }
        let settling = Settling(&graph);
        self.start_settling();
        loop {
            self.run_closures(&graph);
            if !self.run_tasks() {
                break;
            }
        }
        self.try_later();
        self.tell_read_once();
        drop(settling);
    }

    /// Runs the handlers of the actions that came and what follows the signals that changed, until all is
    /// still: what the one did, before what another does.
    fn run_closures(&mut self, graph: &Rc<Graph>) {
        graph.settle();
        loop {
            self.run_handlers();
            self.mark_asked();
            if let Some((observer, work)) = graph.next() {
                let _acts = graph.acts_in_turn(observer);
                match work {
                    Work::Effect(run, place) => graph.observe(observer, place, || run(self)),
                    Work::Element(id) => self.run_again(id, observer),
                }
            } else {
                graph.turn_ends();
                if self.awaits_handler() {
                    continue;
                }
                {
                    // What their handlers held ends for who had them go.
                    let _acts = graph.acts_in_leaving();
                    let mut drops = Drops::default();
                    self.lives.let_departed_go(&mut drops);
                    drops.rethrow();
                }
                graph.clear_left();
                // What stays and read what went follows it: it runs again, once more.
                if !graph.waits() {
                    self.lives.turns = 0;
                    break;
                }
            }
        }
    }

    /// Runs `build`, which gives `parent` its children, `once` or as [`Ui::build`] is asked again: what
    /// its last run made goes.
    pub(super) fn run_builder(
        &mut self,
        parent: ElementId,
        once: bool,
        build: impl FnOnce(&mut Children<'_>),
    ) {
        assert!(self.node(parent).is_some(), "a parent in this interface");
        let graph = Rc::clone(&self.lives.graph);
        // Whoever gives it a view now, an effect that gave it one before gives it another as it runs again.
        let before = self.held(parent).and_then(|held| held.run);
        let callers = before.map_or_else(Vec::new, |run| graph.callers(run));
        self.end_builder(parent);
        // An effect or a handler may call for it, which goes apart from what gives the element.
        let (giver, caller) = (self.giver(parent), graph.around());
        let caller = if caller == giver { Id::NONE } else { caller };
        // Held before the call, which may itself give the element another view; made though nothing is around
        // yet, since what gives the element again may be.
        let mut run = Some(graph.scope([giver, caller], callers));
        let held = self.hold(parent);
        (held.once, held.run) = (once, run);
        self.built += 1;
        // One that runs again as its revision moves may move it by the very signals that it reads.
        let reader = if once { Reader::Once } else { Reader::None };
        graph.within_scope(&mut run, reader, (Id::NONE, Some(parent)), || {
            let mut children = Children::new(self, parent, parent);
            build(&mut children);
            children.finish();
        });
        self.node_mut(parent).expect("built above").rebuild = false;
        self.asked.retain(|&asked| asked != parent);
    }

    /// What gives the element `id`: a live builder, or the scope of a view; `Id::NONE` for one that
    /// nothing may run again, or that is gone.
    pub(super) fn giver(&self, id: ElementId) -> Id {
        let mut element = self.node(id).and_then(|node| node.owner);
        while let Some(id) = element {
            if let Some(held) = self.held(id) {
                let live = held.live.as_ref().map(|live| live.observer);
                if let Some(giver) = live.or(held.run) {
                    return giver;
                }
            }
            element = self.node(id).and_then(|node| node.owner);
        }
        Id::NONE
    }

    /// What `id`, kept, holds beside its values lies from now on within what gives it again, which runs
    /// now.
    pub(super) fn given_again(&self, id: ElementId) {
        if let Some(held) = self.held(id) {
            let live = held.live.as_ref().map(|live| live.observer);
            for each in [live, held.run, held.scope].into_iter().flatten() {
                self.lives.graph.given_again(each);
            }
        }
    }

    /// Whether the builder of `id` runs once.
    pub(super) fn is_built_once(&self, id: ElementId) -> bool {
        self.held(id).is_some_and(|held| held.once)
    }

    /// Whether the builder of `id` runs again as what it read changes.
    pub(super) fn is_live(&self, id: ElementId) -> bool {
        self.held(id).is_some_and(|held| held.live.is_some())
    }

    fn held(&self, id: ElementId) -> Option<&Held> {
        self.node(id)?.held.as_deref()
    }

    fn held_mut(&mut self, id: ElementId) -> Option<&mut Held> {
        self.node_mut(id)?.held.as_deref_mut()
    }

    /// What `id`, which is there, keeps to run.
    fn hold(&mut self, id: ElementId) -> &mut Held {
        self.node_mut(id)
            .expect("an element there")
            .held
            .get_or_insert_default()
    }

    /// Takes out of `element` what it was given to run, and puts in it what its closures give now, each
    /// watched by what watched those of `before`, the same child described before, which watches them no
    /// more. [`Ui::keep_watched`] gives it to the element once it is in the tree.
    pub(super) fn watch(
        &mut self,
        before: Option<ElementId>,
        element: &mut Element,
    ) -> Option<Watched> {
        let bound = element.bound.take();
        let held = before.and_then(|before| self.held_mut(before));
        let watched = held
            .map(|held| std::mem::take(&mut held.values))
            .unwrap_or_default();
        if let Some(before) = before {
            self.hide_live(before, &watched);
        }
        let Some(bound) = bound else {
            let graph = &self.lives.graph;
            for (observer, _) in &watched {
                graph.leave(*observer);
            }
            return None;
        };
        let graph = Rc::clone(&self.lives.graph);
        // None yet for one described the first time: `keep_watched` places what its closures make.
        let place = before;
        let Bound { values, handlers } = *bound;
        let mut observers = watched.iter().map(|(observer, _)| *observer);
        // Both lists hold each closure until all ran: one that panics unwinds past the others.
        let mut followed = Apart::from(Vec::with_capacity(values.len()));
        for follow in &values {
            let observer = graph.observer(observers.next(), Rank::Value, follow.made);
            graph.observe(observer, place, || follow.give(element));
            followed.push((observer, follow.clone()));
        }
        for observer in observers {
            graph.leave(observer);
        }
        drop(watched);
        Some(Watched {
            values: followed,
            handlers,
        })
    }

    /// Gives `id` what [`Ui::watch`] took out of its description.
    pub(super) fn keep_watched(&mut self, id: ElementId, watched: Option<Watched>) {
        let Some(Watched { values, handlers }) = watched else {
            // Its new description handles nothing.
            drop(
                self.held_mut(id)
                    .map(|held| std::mem::take(&mut held.handlers)),
            );
            return;
        };
        for (observer, follow) in &values {
            self.lives.graph.set_work(*observer, Work::Element(id));
            self.lives.graph.place(*observer, id);
            if let Followed::Live { value, .. } = &follow.value {
                self.show_live(id, value);
            }
        }
        self.tell_vain_press(id, &handlers);
        let held = self.hold(id);
        (held.values, held.handlers) = (values, handlers);
    }

    /// The scope of what lasts as long as the element `id`, once something made one.
    pub(super) fn scope_of(&self, id: ElementId) -> Option<Id> {
        self.held(id)?.scope
    }

    /// `scope`, which a call of `id`'s behaviour made as it made the first thing, lasts as long as `id`.
    pub(super) fn keep_scope(&mut self, id: ElementId, scope: Id) {
        self.hold(id).scope = Some(scope);
    }

    /// Puts `scope` in the place of what lasts as long as the element `id`; gives the one that was there.
    pub(super) fn put_scope(&mut self, id: ElementId, scope: Option<Id>) -> Option<Id> {
        let held = self.held_mut(id)?;
        std::mem::replace(&mut held.scope, scope)
    }

    /// Runs again, for the element `id`, what `observer` watches: its builder, a closure that gives one of
    /// its values, or a call of its behaviour, which its frame makes.
    fn run_again(&mut self, id: ElementId, observer: Id) {
        if self.behaviours_signal_changed(id, observer) {
            return;
        }
        let Some(held) = self.held(id) else {
            return;
        };
        if (held.live.as_ref()).is_some_and(|live| live.observer == observer) {
            self.run_live(id);
            return;
        }
        let watched = held.values.iter().find(|(each, _)| *each == observer);
        let Some((_, follow)) = watched.cloned() else {
            return;
        };
        let (graph, place) = (Rc::clone(&self.lives.graph), Some(id));
        let changes = match follow.value {
            Followed::Kind(give) => {
                let mut kind = self.node(id).expect("held above").element.kind.clone();
                graph.observe(observer, place, || give(&mut kind));
                self.follow_kind(id, kind);
                return;
            }
            Followed::Class { name, holds, .. } => {
                let holds = graph.observe(observer, place, || holds());
                let class = Class::given(name.to_string(), follow.made);
                return self.follow_class(id, observer, class, holds);
            }
            Followed::Name(give) => {
                let name = Some(graph.observe(observer, place, || give()));
                let element = &self.node(id).expect("held above").element;
                (element.name != name).then_some((Changes::of_name(), Given::Name(name)))
            }
            Followed::Tooltip(give) => {
                let text = graph.observe(observer, place, || give());
                let tooltip = Some(Tooltip::new("", text));
                let element = &self.node(id).expect("held above").element;
                (element.tooltip != tooltip)
                    .then_some((Changes::of_name(), Given::Tooltip(tooltip)))
            }
            Followed::Placeholder(give) => {
                let text = Some(graph.observe(observer, place, || give()));
                let element = &self.node(id).expect("held above").element;
                (element.placeholder != text)
                    .then_some((Changes::of_placeholder(), Given::Placeholder(text)))
            }
            // It follows no signal: its window's frame reads it.
            Followed::Live { .. } => None,
        };
        let Some((changes, given)) = changes else {
            return;
        };
        let meant = self.means_by_description(id);
        let element = &mut self.node_mut(id).expect("held above").element;
        match given {
            Given::Name(name) => element.name = name,
            Given::Tooltip(tooltip) => element.tooltip = tooltip,
            Given::Placeholder(text) => element.placeholder = text,
        }
        self.described(id, changes, meant);
    }

    /// Gives `id` the kind `kind`, the one that it had but for a value that it follows.
    fn follow_kind(&mut self, id: ElementId, kind: Kind) {
        let chosen = self.chosen(id);
        // The same value given again may replace what the person left since.
        self.give_value(id, &kind);
        let node = self.node(id).expect("an element there");
        let owner = node.owner;
        let before = &node.element.kind;
        if *before != kind {
            let changes = Changes::of_kind(before, &kind);
            let meant = self.means_by_description(id);
            self.node_mut(id).expect("an element there").element.kind = kind;
            self.described(id, changes, meant);
        }
        if self.chosen(id) != chosen {
            self.mark_chosen(id);
            // What made a bar of tabs shows the panel of the one chosen.
            let node = self.node(id).expect("an element there");
            if let (Kind::TabBar { .. }, Some(owner)) = (&node.element.kind, owner) {
                self.ask_build(owner);
            }
        }
        self.update_rows(id);
    }

    /// Notes that the closure watched by `observer` says whether `id` has `class`.
    fn follow_class(&mut self, id: ElementId, observer: Id, class: Class, holds: bool) {
        let held = self.held(id).and_then(|held| {
            let (_, follow) = held.values.iter().find(|(each, _)| *each == observer)?;
            match &follow.value {
                Followed::Class { held, .. } => Some(held.replace(holds)),
                _ => None,
            }
        });
        if held.is_none_or(|held| held == holds) {
            return;
        }
        let meant = self.means_by_description(id);
        let classes = &mut self.node_mut(id).expect("held above").element.classes;
        if holds {
            classes.push(class);
        } else if let Some(at) = classes.iter().rposition(|each| *each == class) {
            classes.remove(at);
        }
        self.described(id, Changes::of_classes(), meant);
    }

    /// Has `builder`, given at `made`, make the children of `id` now, and again as what it reads changes;
    /// unless one of the same `code`, the type of its closure, does already, which stays: where it captured
    /// nothing, as `captures` says, or was given by what gives this one.
    pub(super) fn make_live(
        &mut self,
        id: ElementId,
        made: At,
        (code, captures): (TypeId, bool),
        builder: Builder,
    ) {
        let given_by = self.given_by(id);
        let live = self.held(id).and_then(|held| held.live.as_ref());
        let same_code = live.is_some_and(|live| live.code == code);
        if live.is_some_and(|live| same_code && (!captures || live.given_by == given_by)) {
            // Its element described again may show other rows.
            self.update_rows(id);
            // One that captured nothing is the same.
            if cfg!(debug_assertions) && captures {
                let before = self.lives.take_later(id);
                self.lives.later.push((id, made, builder));
                drop(before);
            }
            return;
        }
        let graph = Rc::clone(&self.lives.graph);
        let observer = graph.observer(None, Rank::Builder, made);
        graph.set_work(observer, Work::Element(id));
        if same_code {
            self.end_builder(id);
        } else {
            self.start_anew(id);
        }
        self.hold(id).live = Some(Live {
            observer,
            code,
            given_by,
            builder,
        });
        self.run_live(id);
    }

    /// Another page takes the place of what gave the children of `id`, which goes with them and with all that
    /// they and `id` kept.
    pub(super) fn start_anew(&mut self, id: ElementId) {
        self.end_builder(id);
        Children::new(self, id, id).finish();
        let graph = Rc::clone(&self.lives.graph);
        if let Some(held) = self.held_mut(id) {
            let kept = std::mem::take(&mut held.kept);
            if let Some(scope) = held.scope.take() {
                graph.leave(scope);
            }
            drop(kept);
        }
    }

    /// What gave `id` last, and made what its closures captured: a live builder, or one run of a view;
    /// `Id::NONE` for [`Ui::build`], each run of which gives the same.
    fn given_by(&self, id: ElementId) -> Id {
        let owner = self.node(id).and_then(|node| node.owner);
        let Some(held) = owner.and_then(|owner| self.held(owner)) else {
            return Id::NONE;
        };
        let live = held.live.as_ref().map(|live| live.observer);
        live.or(held.run.filter(|_| held.once)).unwrap_or(Id::NONE)
    }

    /// Runs the live builder of `id`.
    fn run_live(&mut self, id: ElementId) {
        let Some(live) = self.held(id).and_then(|held| held.live.as_ref()) else {
            return;
        };
        let (observer, builder) = (live.observer, live.builder.clone());
        self.built += 1;
        self.node_mut(id).expect("held above").rebuild = false;
        self.asked.retain(|&asked| asked != id);
        let graph = Rc::clone(&self.lives.graph);
        graph.observe(observer, Some(id), || {
            let mut children = Children::new(self, id, id);
            builder(&mut children);
            children.finish();
        });
    }

    /// The children of `id` are another's to give than its live builder, which goes.
    pub(super) fn end_live(&mut self, id: ElementId) {
        if let Some(live) = self.held_mut(id).and_then(|held| held.live.take()) {
            // What asked it to run again asked no other.
            self.node_mut(id).expect("held above").rebuild = false;
            self.asked.retain(|&asked| asked != id);
            // All that goes is out of the tree before any of it does, which may panic.
            let _later = self.lives.take_later(id);
            self.lives.graph.leave(live.observer);
        }
    }

    /// The children of `id` are another's to give than whatever builder gave them, which goes with what it
    /// made.
    pub(super) fn end_builder(&mut self, id: ElementId) {
        self.end_live(id);
        if let Some(node) = self.node_mut(id) {
            // What asked that builder to run again asked no other.
            (node.built, node.rebuild) = (None, false);
        }
        self.asked.retain(|&asked| asked != id);
        let Some(held) = self.held_mut(id) else {
            return;
        };
        held.once = false;
        if let Some(run) = held.run.take() {
            self.lives.graph.leave(run);
        }
    }

    /// Has the live builders asked to run again whatever they read, a list showing other rows, another tab
    /// chosen, wait their turn as those whose signals changed.
    fn mark_asked(&self) {
        for &id in &self.asked {
            if let Some(live) = self.held(id).and_then(|held| held.live.as_ref()) {
                self.lives.graph.mark(live.observer);
            }
        }
    }

    /// The value that `parent` keeps under `name`, made by `make` the first time.
    pub(super) fn keep_once<T: Clone + 'static>(
        &mut self,
        parent: ElementId,
        name: Key,
        at: At,
        make: impl FnOnce() -> T,
    ) -> T {
        let kept = self.held(parent).and_then(|held| {
            let (_, value) = held.kept.iter().find(|(each, _)| *each == name)?;
            Some(value)
        });
        if let Some(value) = kept {
            return value.downcast_ref::<T>().cloned().unwrap_or_else(|| {
                panic!(
                    "`{name}` kept a value of another type than the one asked at {at}\n  fix: give each \
                     value kept in one element a name of its own"
                )
            });
        }
        if self.lives.graph.tries() {
            return make();
        }
        let value = self.within_lasting(parent, Reader::Once, |_| make());
        self.hold(parent).kept.push((name, Box::new(value.clone())));
        value
    }

    /// Runs `run`, what it makes lasting as long as the element `id`; no longer than it, where `id` is
    /// gone.
    fn within_lasting<R>(
        &mut self,
        id: ElementId,
        reader: Reader,
        run: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let graph = Rc::clone(&self.lives.graph);
        let mut scope = self.held(id).and_then(|held| held.scope);
        if scope.is_none() && self.node(id).is_some() {
            // Held before the call, which may itself have the element keep something.
            scope = Some(graph.scope([self.giver(id), Id::NONE], Vec::new()));
            self.hold(id).scope = scope;
        }
        let given =
            graph.within_scope(&mut scope, reader, (graph.around(), Some(id)), || run(self));
        // The call may have had the element go, or show another page, and its scope with it: what the call made
        // since goes too.
        if let Some(scope) = scope
            && self.held(id).and_then(|held| held.scope) != Some(scope)
        {
            graph.leave(scope);
        }
        given
    }

    // Handlers.

    /// The actions that the program has not taken yet, in the order they came, taken. Those on a
    /// person's root are the host's ([`Ui::take_person_actions`]), never given here; nor are those that a
    /// handler of their element takes ([`Element::on_press`](Element::on_press),
    /// [`Element::on_action`](Element::on_action)), which runs then.
    pub fn take_actions(&mut self) -> Vec<Action> {
        let graph = Rc::clone(&self.lives.graph);
        if !graph.runs_now() && !self.run_handlers() {
            self.run_closures(&graph);
        }
        // One that a handler takes stays, for a program that asks within another handler.
        let actions = std::mem::take(&mut self.interaction.actions);
        let (handled, others) = actions
            .into_iter()
            .partition(|queued| self.is_handled(&queued.action));
        self.interaction.actions = handled;
        graph.hears(others.iter().map(|queued: &Queued| queued.by));
        others.into_iter().map(|queued| queued.action).collect()
    }

    /// The handlers that take `action`, in the order that its element was given them.
    fn handlers_of(&self, action: &Action) -> impl Iterator<Item = &Handler> {
        let handlers = action.element.and_then(|id| match self.held(id) {
            Some(held) => Some(&held.handlers),
            None => {
                let mut departed = self.lives.departed.iter();
                departed.find(|(each, _)| *each == id).map(|(_, held)| held)
            }
        });
        let handlers = handlers.into_iter().flatten();
        handlers.filter(|handler| handler.takes(action))
    }

    fn is_handled(&self, action: &Action) -> bool {
        self.handlers_of(action).next().is_some()
    }

    fn awaits_handler(&self) -> bool {
        (self.interaction.actions.iter()).any(|queued| self.is_handled(&queued.action))
    }

    /// Gives each action that waits to the handlers that take it, in the order that they came; the others
    /// wait for the program. It stops, and gives so, before a handler that would answer for another: what
    /// someone else wrote waits to run first.
    ///
    /// # Panics
    ///
    /// Where the handlers do such actions themselves, each time, without an end.
    pub(super) fn run_handlers(&mut self) -> bool {
        if self.lives.turning && !self.lives.graph.waits() {
            // What follows another's act is counted anew: it goes round nothing.
            self.lives.graph.settle();
        }
        // What the interface's own fields and parts did is its own, or their well's.
        self.drop_palette_actions();
        self.settle_picker_actions();
        // A round for those that wait, then one for those that their handlers did, and so on.
        let (mut round, mut answers, mut stopped) = (0, self.lives.turns, false);
        while !stopped && self.awaits_handler() {
            let actions = std::mem::take(&mut self.interaction.actions);
            // Each with how many of the program's own came before it.
            let mut handled = Vec::new();
            for queued in actions {
                if self.is_handled(&queued.action) {
                    handled.push((self.interaction.actions.len(), queued));
                } else {
                    self.interaction.actions.push(queued);
                }
            }
            let mut given_back = 0;
            for (before, queued) in handled {
                let Queued { action, by } = &queued;
                let handlers: Vec<Handler> = self.handlers_of(action).cloned().collect();
                self.mark_asked();
                stopped = stopped || self.lives.graph.turns_for(*by);
                let given = action.element.filter(|_| !stopped && !handlers.is_empty());
                let Some(id) = given else {
                    // Or a handler before it had the element described again, without this one.
                    let waiting = &mut self.interaction.actions;
                    waiting.insert((before + given_back).min(waiting.len()), queued);
                    given_back += 1;
                    continue;
                };
                // The person, or one handler, may do any number of actions at once; and each let another's
                // act have its effect first.
                answers += usize::from(round > 1);
                if round > MOST_ROUNDS || answers > MOST_ANSWERS {
                    let made: Vec<_> = handlers
                        .iter()
                        .map(|each| each.made().to_string())
                        .collect();
                    panic!(
                        "a handler given at {} takes an action that it does itself, or that another handler \
                         does, {MOST_ROUNDS} times in a row or {MOST_ANSWERS} times in all: it goes on \
                         without an end\n  fix: have the element follow a signal, a field \
                         `Element::text_field(move || name.get())`, and write that signal in the handler by \
                         `update`",
                        made.join(" or ")
                    );
                }
                self.as_caused_by(*by, |ui| {
                    for handler in handlers {
                        ui.within_lasting(id, Reader::None, |ui| match handler {
                            Handler::Press { run, .. } => run(ui),
                            Handler::Action { run, .. } => run(ui, action),
                        });
                    }
                });
            }
            round += 1;
        }
        self.lives.turns += usize::from(stopped);
        self.lives.turning = stopped;
        !stopped
    }

    /// Commits the field that holds the focus of each target, which keeps it: for a host whose run ends,
    /// so that what was typed last reaches the program.
    pub fn commit_fields(&mut self) {
        let targets: Vec<TargetId> = self.interaction.targets().collect();
        for target in targets {
            if let Some(field) = self.focused_field(target) {
                self.commit(field);
            }
        }
    }
}

/// What an element was given to run, its closures watched.
pub(super) struct Watched {
    values: Apart<(Id, Follow)>,
    handlers: Apart<Handler>,
}

/// A value that a closure gave again.
enum Given {
    Name(Option<String>),
    Tooltip(Option<Tooltip>),
    Placeholder(Option<String>),
}

impl Element {
    /// The element, whose kind's value `put` writes: `value`, or what it gives each time that a signal
    /// which it reads changes.
    #[track_caller]
    pub(super) fn with_value<T: 'static, M>(
        mut self,
        value: impl crate::signals::Given<T, M>,
        put: fn(&mut Kind, T),
    ) -> Self {
        match value.value() {
            crate::signals::Value::Still(value) => put(&mut self.kind, value),
            crate::signals::Value::Follows(value) => {
                let give = move |kind: &mut Kind| put(kind, value());
                self.follow(Followed::Kind(Rc::new(give)));
            }
            crate::signals::Value::Live(value, of) => self.follow(Followed::Live {
                value,
                put: Rc::new(move |kind, given| put(kind, of(given))),
            }),
        }
        self
    }

    #[track_caller]
    pub(super) fn follow(&mut self, value: Followed) {
        self.follow_at(Location::caller(), value);
    }

    /// The same, for a value given at `made`.
    pub(super) fn follow_at(&mut self, made: At, value: Followed) {
        let bound = self.bound.get_or_insert_default();
        bound.values.push(Follow { made, value });
    }

    pub(super) fn handle(&mut self, handler: Handler) {
        self.bound.get_or_insert_default().handlers.push(handler);
    }

    /// Puts in it what its closures give, for the comparison with another.
    pub(super) fn settled(mut self) -> Self {
        if let Some(bound) = self.bound.take() {
            for follow in &bound.values {
                follow.give(&mut self);
            }
        }
        self
    }
}
