//! What runs now in a graph: whose what it makes is, and what follows what it reads.

use std::rc::Rc;

use super::thread::replace_current;
use super::{Graph, Id, Reader};

/// What runs within the graph, and what it makes belongs to.
#[derive(Clone, Copy)]
pub(super) struct Within {
    pub(super) scope: Id,
    pub(super) reader: Reader,
    pub(super) depth: Depth,
}

/// What runs around something, which runs after all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Depth {
    /// How many effects.
    pub(super) effects: u16,
    /// How many other observers, within the innermost effect.
    pub(super) others: u16,
    /// The place of the innermost of these effects, that of `Id::UNMADE` where there is none; without its
    /// generation, which would make every signal larger. Another node may have taken it since.
    pub(super) effect: u32,
}

impl Default for Depth {
    fn default() -> Self {
        Self {
            effects: 0,
            others: 0,
            effect: Id::UNMADE.index,
        }
    }
}

impl Depth {
    /// Within `effect`, of this depth.
    pub(super) fn in_effect(self, effect: Id) -> Self {
        Self {
            effects: self.effects.saturating_add(1),
            others: 0,
            effect: effect.index,
        }
    }

    /// Within what an element runs, of this depth.
    pub(crate) fn in_element(self) -> Self {
        Self {
            others: self.others.saturating_add(1),
            ..self
        }
    }
}

/// Puts back, as it goes, what ran before a call: by a panic too.
pub(super) struct Entered {
    graph: Rc<Graph>,
    before: Within,
    outer: Option<Rc<Graph>>,
    pub(super) made: Made,
}

/// Whose a scope made during a call is, as the call ends.
pub(super) enum Made {
    /// What made the call, which takes it once the call has returned.
    Caller,
    /// No one's: it goes once all is still.
    NoOne,
    /// What ran before.
    Outer,
}

impl Drop for Entered {
    fn drop(&mut self) {
        let scope = self.graph.within.replace(self.before).scope;
        match self.made {
            Made::Caller => {}
            Made::NoOne if scope == Id::UNMADE => {}
            Made::NoOne => self.graph.strays.borrow_mut().push(scope),
            Made::Outer => self.graph.within.set(Within {
                scope,
                ..self.before
            }),
        }
        drop(replace_current(self.outer.take()));
    }
}

impl Graph {
    /// Has what is made and read from now on be `within`, until what it gives goes.
    pub(super) fn enter(self: &Rc<Self>, within: Within) -> Entered {
        let outer = replace_current(Some(Rc::clone(self)));
        Entered {
            graph: Rc::clone(self),
            before: self.within.replace(within),
            outer,
            made: Made::Caller,
        }
    }
}
