//! What runs now in a graph: whose what it makes is, and what follows what it reads.

use std::panic::Location;
use std::rc::Rc;

use super::nodes::{Kind, Node, Scope, node};
use super::queue::Rank;
use super::thread::replace_current;
use super::{Acts, Graph, Id, Reader};
use crate::tree::ElementId;

/// What runs within the graph, and what it makes belongs to.
#[derive(Clone, Copy)]
pub(super) struct Within {
    pub(super) scope: Id,
    pub(super) reader: Reader,
    /// What it lies directly within, an observer or a scope; `Id::NONE` for nothing.
    pub(super) around: Id,
    /// The element whose it is, by which a task started there finds its root and its window; none for the
    /// interface's own scope.
    pub(super) place: Option<ElementId>,
}

/// Puts back, as it goes, what ran before a call: by a panic too.
pub(super) struct Entered {
    graph: Rc<Graph>,
    before: Within,
    outer: Option<Rc<Graph>>,
    pub(super) made: Made,
    /// The host's own code, where nothing else has it run.
    _acts: Option<Acts>,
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
            Made::NoOne if scope == Id::NONE => {}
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
            _acts: self.acts_for_host(),
        }
    }

    /// A scope that nothing holds yet, which lies within `around`: what gives the element that will hold it,
    /// and what calls for the view that it is made for; and within those of `callers` that are still there.
    #[track_caller]
    pub(crate) fn scope(&self, around: [Id; 2], mut callers: Vec<Id>) -> Id {
        callers.retain(|&id| !around.contains(&id) && self.is_there(id));
        self.insert(Node {
            made: Location::caller(),
            kind: Kind::Scope(Box::new(Scope {
                owned: Vec::new(),
                around,
                callers,
            })),
        })
    }

    /// The effects that called for the view whose scope is `run`, or for those before it in its place.
    pub(crate) fn callers(&self, run: Id) -> Vec<Id> {
        let slots = self.slots.borrow();
        let Some(Kind::Scope(scope)) = node(&slots, run).map(|node| &node.kind) else {
            return Vec::new();
        };
        let mut callers = scope.callers.clone();
        if let Some(Kind::Observer(caller)) = node(&slots, scope.around[1]).map(|node| &node.kind)
            && caller.rank == Rank::Effect
        {
            callers.push(scope.around[1]);
        }
        callers
    }
}
