//! A call of a behaviour: how the signals that it reads are followed, and what it leaves once it ended.

use std::cell::Cell;
use std::rc::Rc;

use crate::action::Origin;
use crate::behaviour::{Ask, Drawn, Facts, Reads};
use crate::signals::graph::{At, Graph, Id, Rank, Work};
use crate::tree::ElementId;

/// What a call that is made again as what it read changes read.
pub(super) struct Read {
    pub(super) reads: Reads,
    /// What follows the signals that it read, and holds what it made; none where it did neither.
    pub(super) observer: Option<Id>,
    /// Whether one of these signals changed.
    pub(super) stale: bool,
    /// Whether the call is made again though nothing that it read changed: a part that it drew moves.
    pub(super) again: bool,
}

impl Read {
    pub(super) fn new(reads: Reads, observer: Option<Id>) -> Self {
        Self {
            reads,
            observer,
            stale: false,
            again: false,
        }
    }

    pub(super) fn holds(&self, now: &Facts) -> bool {
        !self.again && self.others_hold(now) && self.reads.style_holds(now)
    }

    /// Whether everything that it read but its widget's style is as it was.
    pub(super) fn others_hold(&self, now: &Facts) -> bool {
        !self.stale && self.reads.others_hold(now)
    }
}

/// How the signals that a call reads by their own `get` are followed.
pub(super) enum Follows {
    /// The call is made again as they change, by what followed them before.
    Again(Option<Id>),
    /// The call is made once, or by the program's builds: it follows none, and a read is told.
    Never,
    /// The call answers something that was done, and wants them as they are.
    Now,
}

/// What a call left once it ended.
pub(super) struct Called<R> {
    pub(super) done: R,
    pub(super) written: bool,
    pub(super) asks: Vec<Ask>,
    pub(super) reads: Reads,
    pub(super) drawn: Drawn,
    pub(super) observer: Option<Id>,
}

/// Runs `run`, a call of the element `id` whose kind was written at `made`, which `before` followed the
/// signals of; gives what follows them now.
pub(super) fn follow<R>(
    graph: &Rc<Graph>,
    spare: &Cell<Option<Id>>,
    before: Option<Id>,
    (id, made, by): (ElementId, At, Origin),
    run: impl FnOnce() -> R,
) -> (R, Option<Id>) {
    let observer = {
        // Not of whoever a frame makes the call again for, whose all that it follows later would be.
        let _acts = graph.acts(by);
        graph.observer(before.or_else(|| spare.take()), Rank::Value, made)
    };
    graph.set_work(observer, Work::Element(id));
    let done = graph.observe_uncounted(observer, Some(id), run);
    if graph.follows_or_owns(observer) {
        return (done, Some(observer));
    }
    if let Some(other) = spare.replace(Some(observer)) {
        graph.leave(other);
    }
    (done, None)
}
