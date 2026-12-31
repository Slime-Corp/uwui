//! What a program's code compiles to and that would stay silent: a press that nothing gives, a signal read
//! once, a builder given again that would build something else. Each is told where it was written.

use std::rc::Rc;

use super::{At, Builder, Handler};
use crate::document::Fault;
use crate::drops::Apart;
use crate::problem::{Cause, Problem, Silent};
use crate::signals::graph::ReadOnce;
use crate::tree::{Children, Element, ElementId, Key, Kind, Ui, kind_name};

/// What a builder tried beside what is there gives.
pub(in crate::tree) struct Trial {
    /// Each child, by its path from the builder's element, in the order given; one with nothing for a list
    /// of children that ends.
    pub(in crate::tree) given: Apart<(String, Option<Element>)>,
    /// Whether all is as it is there.
    pub(in crate::tree) as_there: bool,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            given: Apart::default(),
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

impl Handler {
    /// Where the element was given it, for a closure of [`Element::on_press`].
    fn pressed(&self) -> Option<At> {
        match self {
            Self::Press { made, .. } => Some(*made),
            Self::Action { .. } => None,
        }
    }
}

/// Whether an element of `kind` may give the program a press: whether a behaviour that is pressed keeps
/// its presses is known at the first ([`Ui::tell_press_taken`]).
fn gives_press(kind: &Kind) -> bool {
    matches!(kind, Kind::Button { .. } | Kind::MenuItem { .. })
        || kind
            .behaviour()
            .is_some_and(|behaviour| behaviour.kind().press)
}

impl Ui {
    /// Tells of an [`Element::on_press`] that nothing ever runs.
    pub(super) fn tell_vain_press(&mut self, id: ElementId, handlers: &[Handler]) {
        let Some(made) = handlers.iter().find_map(Handler::pressed) else {
            return;
        };
        let element = &self.node(id).expect("an element there").element;
        let fault = match &element.kind {
            kind if gives_press(kind) && element.runs.is_none() => return,
            kind if gives_press(kind) => Fault::new(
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

    /// Tells of an [`Element::on_press`] of `id`, whose behaviour did what a press does itself.
    pub(in crate::tree) fn tell_press_taken(&mut self, id: ElementId) {
        let handlers = self.held(id).map_or(&[][..], |held| &held.handlers);
        let Some(made) = handlers.iter().find_map(Handler::pressed) else {
            return;
        };
        let kind = kind_name(&self.node(id).expect("holds handlers").element.kind);
        let fault = Fault::new(
            format!("a `{kind:?}` keeps its press: this closure never runs"),
            "take what it gives by `on_action`",
        );
        self.tell_silent(Silent::VainPress, made, fault);
    }

    /// Tells that a builder that runs once asks, at `at`, what changes as the person acts.
    pub(in crate::tree) fn tell_asked_once(&mut self, at: At, asked: &str) {
        let fault = Fault::new(
            format!("a view, which runs once, asks {asked}: it never shows another"),
            "ask it in the builder of a `Children::live`, which runs again as it changes",
        );
        self.tell_silent(Silent::AskedOnce, at, fault);
    }

    /// Tells that the children given to `parent` hold two of `key`, the second given at `made`.
    pub(in crate::tree) fn tell_same_key(&mut self, parent: ElementId, key: &Key, made: At) {
        let persons = self.is_persons(parent);
        // Apart from the interface, which the message reads.
        let mut problems = std::mem::take(&mut self.problems);
        let tell = || {
            let path = self.path_text(parent).unwrap_or_default();
            let fault = Fault::new(
                format!(
                    "two children of `{path}` have the key `{key}`: what the second keeps, its focus and what is \
                     typed there, follows its rank"
                ),
                "give each a key of its own, what names it in the program's data, never its text",
            );
            Problem::in_code(made, fault)
        };
        let cause = Cause::Code(Silent::SameKey, made);
        problems.tell(cause, persons, tell);
        self.problems = problems;
    }

    /// Tells that `parent`, a widget with slots, is given at `made` a child of `key`, which names none.
    pub(in crate::tree) fn tell_no_slot(&mut self, parent: ElementId, key: &Key, made: At) {
        let behaviour = self
            .node(parent)
            .and_then(|node| node.element.kind.behaviour());
        let Some(kind) = behaviour.map(|behaviour| behaviour.kind()) else {
            return;
        };
        if kind.slots.is_empty() || kind.slots.iter().any(|slot| key.is_named(slot)) {
            return;
        }
        let slots: Vec<String> = kind.slots.iter().map(|slot| format!("`{slot}`")).collect();
        let fault = Fault::new(
            format!(
                "`{}` has no slot `{key}`: this child lies among those of its slots, and nothing is drawn for it",
                kind.name()
            ),
            format!("give it the key of one of them, {}", slots.join(", ")),
        );
        self.tell_silent(Silent::NoSlot, made, fault);
    }

    /// Tells of the signals that builders that run once read.
    pub(super) fn tell_read_once(&mut self) {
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
    pub(super) fn try_later(&mut self) {
        let graph = Rc::clone(&self.lives.graph);
        let later = std::mem::take(&mut self.lives.later);
        for &(id, made, ref builder) in &later {
            let live = self.held(id).and_then(|held| held.live.as_ref());
            let Some((observer, first)) = live.map(|live| (live.observer, live.builder.clone()))
            else {
                continue;
            };
            let mut gives = |builder: &Builder| {
                self.lives.trial = Trial::default();
                graph.tried(observer, || self.try_builder(id, builder));
                std::mem::take(&mut self.lives.trial)
            };
            let later = gives(builder);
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
    pub(in crate::tree) fn try_builder(&mut self, id: ElementId, builder: &Builder) {
        let mut children = Children::new(self, id, id);
        builder(&mut children);
        children.finish();
    }

    /// Tries `builder`, given to the live child `id` within a builder tried itself.
    pub(in crate::tree) fn try_live(&mut self, id: ElementId, builder: &Builder) {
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
