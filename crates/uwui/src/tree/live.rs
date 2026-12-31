//! What an element keeps of a program's to run: the closures that give its values, the builder that
//! makes its children again, its handlers, and what its builders made to last as long as it. And what
//! runs them, between a change and the frame that shows it ([`Ui::settle`]).

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::fmt;
use std::panic::Location;
use std::rc::Rc;

use super::children::Changes;
use super::{Children, Element, ElementId, Key, Kind, Tooltip, Ui, kind_name};
use crate::action::{Action, ActionKind};
use crate::document::Fault;
use crate::host::TargetId;
use crate::problem::{Cause, Problem, Silent};
use crate::signals::graph::{At, Graph, Id, Rank, ReadOnce, Reader, Work};

/// How many times over the actions that handlers do themselves are given to handlers, before a program
/// that would never end is told.
const MOST_ROUNDS: usize = 100;
/// How many actions that handlers do in answer to a handler's are given to handlers, before the same: two
/// done for each would double them at each round.
const MOST_ANSWERS: usize = 100_000;

/// A builder that runs again.
pub(super) type Builder = Rc<dyn Fn(&mut Children<'_>)>;

/// What an element was given to run, until the tree holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Bound {
    pub(super) values: Vec<Follow>,
    pub(super) handlers: Vec<Handler>,
}

/// A closure that gives a value of an element, and where it was given.
#[derive(Clone)]
pub(super) struct Follow {
    pub(super) made: At,
    pub(super) value: Followed,
}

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
        matches!(self, Self::Action { .. }) || action.kind == ActionKind::Press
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
        }
    }

    /// Puts in `element`, just described, what the closure gives.
    fn give(&self, element: &mut Element) {
        match &self.value {
            Followed::Kind(give) => give(&mut element.kind),
            Followed::Class { name, held, holds } => {
                held.set(holds());
                if held.get() {
                    element.classes.push(name.to_string());
                }
            }
            Followed::Name(give) => element.name = Some(give()),
            Followed::Tooltip(give) => element.tooltip = Some(Tooltip::new("", give())),
            Followed::Placeholder(give) => element.placeholder = Some(give()),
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
    kept: Vec<(Key, Box<dyn Any>)>,
    /// The closures that give its values, each with what runs it again.
    values: Vec<(Id, Follow)>,
    handlers: Vec<Handler>,
}

struct Live {
    observer: Id,
    /// The type of its builder's closure.
    code: TypeId,
    builder: Builder,
}

/// What the interface runs of the program's.
pub(super) struct Lives {
    pub(super) graph: Rc<Graph>,
    /// The handlers of the elements that went, whose last actions may wait.
    departed: Vec<(ElementId, Vec<Handler>)>,
    /// The builders given again to children that keep their first, to be tried in a debug build.
    later: Vec<(ElementId, At, Builder)>,
    /// What the builder tried now gives, for nothing.
    pub(super) trial: Trial,
}

/// What a builder tried beside what is there gives.
pub(super) struct Trial {
    /// Each child, by its path from the builder's element, in the order given; one with nothing for a list
    /// of children that ends.
    pub(super) given: Vec<(String, Option<Element>)>,
    /// Whether all is as it is there.
    pub(super) as_there: bool,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            given: Vec::new(),
            as_there: true,
        }
    }
}

impl Trial {
    /// The path of the first child that `other` gives otherwise.
    fn differs(&self, other: &Self) -> Option<String> {
        let mut pairs = self.given.iter().zip(&other.given);
        let (one, other) = pairs.find(|(one, other)| one != other)?;
        // Where one ends before the other, the child that only one of them has.
        let child = if other.1.is_some() { other } else { one };
        Some(child.0.clone())
    }
}

impl Lives {
    pub(super) fn new() -> Self {
        Self {
            graph: Graph::new(),
            departed: Vec::new(),
            later: Vec::new(),
            trial: Trial::default(),
        }
    }
}

impl Ui {
    /// Runs `view`, a program's view, which gives `parent` its children, now and once: what they show
    /// follows the [signals](crate::signals) that the closures given them read. Given again, a view
    /// replaces the one before, and what that one made goes.
    ///
    /// # Panics
    ///
    /// If `parent` names nothing, or the view gives two siblings the same key.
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
    /// its signals changed. [`Ui::frame`] does so first; a host does so before it asks whether a frame is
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
        graph.settle();
        loop {
            self.run_handlers();
            self.mark_asked();
            if let Some((observer, work)) = graph.next() {
                match work {
                    Work::Effect(run) => graph.observe(observer, || run(self)),
                    Work::Element(id) => self.run_again(id, observer),
                }
            } else if !self.awaits_handler() {
                self.lives.departed.clear();
                graph.clear_left();
                // What stays and read what went follows it: it runs again, once more.
                if !graph.waits() {
                    break;
                }
            }
        }
        self.try_later();
        self.tell_read_once();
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
        graph.within_scope(&mut run, reader, Id::NONE, || {
            let mut children = Children::new(self, parent, parent);
            build(&mut children);
            children.finish();
        });
        self.node_mut(parent).expect("built above").rebuild = false;
        self.asked.retain(|&asked| asked != parent);
    }

    /// What gives the element `id`: a live builder, or the scope of a view; `Id::NONE` for one that
    /// nothing may run again, or that is gone.
    fn giver(&self, id: ElementId) -> Id {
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
        let mut watched = held
            .map(|held| std::mem::take(&mut held.values))
            .unwrap_or_default();
        let Some(bound) = bound else {
            let graph = &self.lives.graph;
            for (observer, _) in watched.drain(..) {
                graph.leave(observer);
            }
            return None;
        };
        let graph = Rc::clone(&self.lives.graph);
        let Bound { values, handlers } = *bound;
        let mut watched = watched.into_iter();
        let values: Vec<_> = values
            .into_iter()
            .map(|follow| {
                let before = watched.next().map(|(observer, _)| observer);
                let observer = graph.observer(before, Rank::Value, follow.made);
                graph.observe(observer, || follow.give(element));
                (observer, follow)
            })
            .collect();
        for (observer, _) in watched {
            graph.leave(observer);
        }
        Some(Watched { values, handlers })
    }

    /// Gives `id` what [`Ui::watch`] took out of its description.
    pub(super) fn keep_watched(&mut self, id: ElementId, watched: Option<Watched>) {
        let Some(Watched { values, handlers }) = watched else {
            // Its new description handles nothing.
            if let Some(held) = self.held_mut(id) {
                held.handlers.clear();
            }
            return;
        };
        for (observer, _) in &values {
            self.lives.graph.set_work(*observer, Work::Element(id));
        }
        self.tell_vain_press(id, &handlers);
        let held = self.hold(id);
        (held.values, held.handlers) = (values, handlers);
    }

    /// Runs again, for the element `id`, what `observer` watches: its builder, or a closure that gives one
    /// of its values.
    fn run_again(&mut self, id: ElementId, observer: Id) {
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
        let graph = Rc::clone(&self.lives.graph);
        let changes = match follow.value {
            Followed::Kind(give) => {
                let mut kind = self.node(id).expect("held above").element.kind.clone();
                graph.observe(observer, || give(&mut kind));
                self.follow_kind(id, kind);
                return;
            }
            Followed::Class { name, holds, .. } => {
                let holds = graph.observe(observer, || holds());
                return self.follow_class(id, observer, &name, holds);
            }
            Followed::Name(give) => {
                let name = Some(graph.observe(observer, || give()));
                let element = &self.node(id).expect("held above").element;
                (element.name != name).then_some((Changes::of_name(), Given::Name(name)))
            }
            Followed::Tooltip(give) => {
                let text = graph.observe(observer, || give());
                let tooltip = Some(Tooltip::new("", text));
                let element = &self.node(id).expect("held above").element;
                (element.tooltip != tooltip)
                    .then_some((Changes::of_name(), Given::Tooltip(tooltip)))
            }
            Followed::Placeholder(give) => {
                let text = Some(graph.observe(observer, || give()));
                let element = &self.node(id).expect("held above").element;
                (element.placeholder != text)
                    .then_some((Changes::of_placeholder(), Given::Placeholder(text)))
            }
        };
        let Some((changes, given)) = changes else {
            return;
        };
        let meant = self.means(id);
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
            let meant = self.means(id);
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

    /// Notes that the closure watched by `observer` says whether `id` has the class `name`.
    fn follow_class(&mut self, id: ElementId, observer: Id, name: &str, holds: bool) {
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
        let meant = self.means(id);
        let classes = &mut self.node_mut(id).expect("held above").element.classes;
        if holds {
            classes.push(name.to_owned());
        } else if let Some(at) = classes.iter().rposition(|class| class == name) {
            classes.remove(at);
        }
        self.described(id, Changes::of_classes(), meant);
    }

    /// Has `builder`, given at `made`, make the children of `id` now, and again as what it reads changes;
    /// unless one of the same `code`, the type of its closure, does already, which stays; `captures`: whether
    /// it holds anything.
    pub(super) fn make_live(
        &mut self,
        id: ElementId,
        made: At,
        (code, captures): (TypeId, bool),
        builder: Builder,
    ) {
        let live = self.held(id).and_then(|held| held.live.as_ref());
        if live.is_some_and(|live| live.code == code) {
            // Its element described again may show other rows.
            self.update_rows(id);
            // One that captured nothing is the same.
            if cfg!(debug_assertions) && captures {
                self.lives.later.retain(|(later, _, _)| *later != id);
                self.lives.later.push((id, made, builder));
            }
            return;
        }
        let graph = Rc::clone(&self.lives.graph);
        let observer = graph.observer(None, Rank::Builder, made);
        graph.set_work(observer, Work::Element(id));
        self.end_builder(id);
        self.hold(id).live = Some(Live {
            observer,
            code,
            builder,
        });
        self.run_live(id);
    }

    /// Runs the live builder of `id`.
    fn run_live(&mut self, id: ElementId) {
        let Some(live) = self.held(id).and_then(|held| held.live.as_ref()) else {
            return;
        };
        let (observer, builder) = (live.observer, Rc::clone(&live.builder));
        self.built += 1;
        self.node_mut(id).expect("held above").rebuild = false;
        self.asked.retain(|&asked| asked != id);
        let graph = Rc::clone(&self.lives.graph);
        graph.observe(observer, || {
            let mut children = Children::new(self, id, id);
            builder(&mut children);
            children.finish();
        });
    }

    /// The children of `id` are another's to give than its live builder, which goes.
    pub(super) fn end_live(&mut self, id: ElementId) {
        if let Some(live) = self.held_mut(id).and_then(|held| held.live.take()) {
            self.lives.graph.leave(live.observer);
            self.lives.later.retain(|(later, _, _)| *later != id);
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
        let given = graph.within_scope(&mut scope, reader, graph.around(), || run(self));
        // The call may have had the element go, whose scope went then: what it made since goes too.
        if let (None, Some(scope)) = (self.node(id), scope) {
            graph.leave(scope);
        }
        given
    }

    /// What `id`, removed, kept to run goes; its handlers once its last actions reached them.
    pub(super) fn let_go(&mut self, id: ElementId, held: Held) {
        let live = held.live.map(|live| live.observer);
        let values = held.values.iter().map(|(observer, _)| *observer);
        for id in values.chain(live).chain(held.run).chain(held.scope) {
            self.lives.graph.leave(id);
        }
        if !held.handlers.is_empty() {
            self.lives.departed.push((id, held.handlers));
        }
        self.lives.later.retain(|(later, _, _)| *later != id);
    }

    // Handlers.

    /// The actions that the program has not taken yet, in the order they came, taken. Those on a
    /// person's root are the host's ([`Ui::take_person_actions`]), never given here; nor are those that a
    /// handler of their element takes ([`Element::on_press`](Element::on_press),
    /// [`Element::on_action`](Element::on_action)), which runs then.
    pub fn take_actions(&mut self) -> Vec<Action> {
        if !self.lives.graph.runs_now() {
            self.run_handlers();
        }
        // One that a handler takes stays, for a program that asks within another handler.
        let actions = std::mem::take(&mut self.interaction.actions);
        let (handled, others) = actions
            .into_iter()
            .partition(|action| self.is_handled(action));
        self.interaction.actions = handled;
        others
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
        (self.interaction.actions.iter()).any(|action| self.is_handled(action))
    }

    /// Gives each action that waits to the handlers that take it, in the order that they came; the others
    /// wait for the program.
    ///
    /// # Panics
    ///
    /// Where the handlers do such actions themselves, each time, without an end.
    pub(super) fn run_handlers(&mut self) {
        // What the interface's own fields and parts did is its own, or their well's.
        self.drop_palette_actions();
        self.settle_picker_actions();
        // A round for those that wait, then one for those that their handlers did, and so on.
        let (mut round, mut answers) = (0, 0);
        while self.awaits_handler() {
            let actions = std::mem::take(&mut self.interaction.actions);
            // Each with how many of the program's own came before it.
            let mut handled = Vec::new();
            for action in actions {
                if self.is_handled(&action) {
                    handled.push((self.interaction.actions.len(), action));
                } else {
                    self.interaction.actions.push(action);
                }
            }
            let mut given_back = 0;
            for (before, action) in handled {
                if let ActionKind::Run(call) = &action.kind
                    && !self.may_run(call, action.origin)
                {
                    // A handler before it declared other actions.
                    continue;
                }
                let handlers: Vec<Handler> = self.handlers_of(&action).cloned().collect();
                let Some(id) = action.element.filter(|_| !handlers.is_empty()) else {
                    // A handler before it had the element described again, without this one.
                    let waiting = &mut self.interaction.actions;
                    waiting.insert((before + given_back).min(waiting.len()), action);
                    given_back += 1;
                    continue;
                };
                // The person, or one handler, may do any number of actions at once.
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
                self.as_origin(action.origin, |ui| {
                    for handler in handlers {
                        ui.within_lasting(id, Reader::None, |ui| match handler {
                            Handler::Press { run, .. } => run(ui),
                            Handler::Action { run, .. } => run(ui, &action),
                        });
                    }
                });
            }
            round += 1;
        }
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

    // What compiles and would stay silent.

    /// Tells of an [`Element::on_press`] that nothing ever runs.
    fn tell_vain_press(&mut self, id: ElementId, handlers: &[Handler]) {
        let Some(made) = handlers.iter().find_map(|handler| match handler {
            Handler::Press { made, .. } => Some(*made),
            Handler::Action { .. } => None,
        }) else {
            return;
        };
        let element = &self.node(id).expect("an element there").element;
        let fault = match &element.kind {
            Kind::Button { .. } | Kind::MenuItem { .. } if element.runs.is_none() => return,
            Kind::Button { .. } | Kind::MenuItem { .. } => Fault::new(
                "a press here runs the action that `runs` names, never this closure",
                "keep one of the two: `runs` for an action that agents, shortcuts and the palette \
                 run too",
            ),
            kind => Fault::new(
                format!(
                    "a `{:?}` gives no press: this closure never runs",
                    kind_name(kind)
                ),
                "take what it gives by `on_action`, or make it an `Element::button`",
            ),
        };
        self.tell_silent(Silent::VainPress, made, fault);
    }

    /// Tells that a builder that runs once asks, at `at`, what changes as the person acts.
    pub(super) fn tell_asked_once(&mut self, at: At, asked: &str) {
        let fault = Fault::new(
            format!("a view, which runs once, asks {asked}: it never shows another"),
            "ask it in the builder of a `Children::live`, which runs again as it changes",
        );
        self.tell_silent(Silent::AskedOnce, at, fault);
    }

    /// Tells of the signals that builders that run once read.
    fn tell_read_once(&mut self) {
        for ReadOnce { made, at } in self.lives.graph.take_read_once() {
            let fault = Fault::new(
                format!(
                    "the signal made at {made} is read by a builder that does not run again as it changes"
                ),
                "give a closure where the value goes, `move || signal.get()`; add children that depend on it \
                 by `Children::live`; or read it within `signals::untracked`, for its value as it is now",
            );
            self.tell_silent(Silent::ReadOnce, at, fault);
        }
    }

    /// Tries, in a debug build, the builders given again to children that keep their first: one that would
    /// build another thing captured a value that changed since, which nothing shows.
    fn try_later(&mut self) {
        let graph = Rc::clone(&self.lives.graph);
        for (id, made, builder) in std::mem::take(&mut self.lives.later) {
            let live = self.held(id).and_then(|held| held.live.as_ref());
            let Some(observer) = live.map(|live| live.observer) else {
                continue;
            };
            let first = Rc::clone(
                &self
                    .held(id)
                    .and_then(|held| held.live.as_ref())
                    .expect("above")
                    .builder,
            );
            let mut gives = |builder: &Builder| {
                self.lives.trial = Trial::default();
                graph.tried(observer, || self.try_builder(id, builder));
                std::mem::take(&mut self.lives.trial)
            };
            let later = gives(&builder);
            if later.as_there {
                continue;
            }
            // What is there may be of another moment than what a builder reads now: the first one, tried now
            // too, says what the later would change.
            let Some(child) = gives(&first).differs(&later) else {
                continue;
            };
            let key = self.node(id).expect("held above").key.clone();
            let fault = Fault::new(
                format!(
                    "the builder of `{key}` captured a value that changed: the first builder given \
                     stays, and this one would build `{child}` otherwise"
                ),
                "read the value from a signal within the builder, or put the value in the child's key",
            );
            self.tell_silent(Silent::Later, made, fault);
        }
    }

    /// Runs `builder`, given to `id`, comparing what it gives with what is there.
    pub(super) fn try_builder(&mut self, id: ElementId, builder: &Builder) {
        let mut children = Children::new(self, id, id);
        builder(&mut children);
        children.finish();
    }

    /// Tries `builder`, given to the live child `id` within a builder tried itself.
    pub(super) fn try_live(&mut self, id: ElementId, builder: &Builder) {
        let live = self.held(id).and_then(|held| held.live.as_ref());
        match live.map(|live| live.observer) {
            Some(observer) => {
                let graph = Rc::clone(&self.lives.graph);
                graph.tried(observer, || self.try_builder(id, builder));
            }
            None => self.try_builder(id, builder),
        }
    }

    fn tell_silent(&mut self, silent: Silent, at: At, fault: Fault) {
        let tell = || Problem::in_code(at, fault);
        self.problems.tell(Cause::Code(silent, at), false, tell);
    }
}

/// What an element was given to run, its closures watched.
pub(super) struct Watched {
    values: Vec<(Id, Follow)>,
    handlers: Vec<Handler>,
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
        }
        self
    }

    #[track_caller]
    pub(super) fn follow(&mut self, value: Followed) {
        let made = Location::caller();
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
