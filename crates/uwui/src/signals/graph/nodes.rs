//! What a graph of signals holds: its nodes, in places that are taken again, and the links between them.

use std::rc::Rc;

use super::cause::{Cause, Written};
use super::tasks::Task;
use super::{At, Rank, Value, Work};
use crate::tree::ElementId;

/// A node of a graph: its place, and the generation of that place, so that the id of a node gone names
/// no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Id {
    pub(super) index: u32,
    pub(super) generation: u32,
}

impl Id {
    /// No node: nothing around, or the scope of a call that made nothing yet, which the first thing made
    /// there makes.
    pub(crate) const NONE: Self = Self {
        index: u32::MAX,
        generation: u32::MAX,
    };
}

/// One end of a read: the node at the other end, and the place of this read among that node's.
#[derive(Clone, Copy, Debug)]
pub(super) struct Link {
    pub(super) id: Id,
    pub(super) back: u32,
}

/// Whether a reader still holds of what it read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum State {
    /// Nothing that it read changed.
    Clean,
    /// A memo that it read, or one that this memo reads, may change.
    Check,
    /// What it read changed.
    Dirty,
}

pub(super) struct Node {
    pub(super) made: At,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    Signal {
        value: Value,
        readers: Vec<Link>,
        written: Written,
    },
    /// What a list of signals has read of one entry: a source without a value, gone with its last
    /// reader.
    Entry {
        readers: Vec<Link>,
    },
    Memo(Box<Memo>),
    Observer(Box<Observer>),
    Task(Box<Task>),
    /// What a call made, to go together.
    Scope(Box<Scope>),
}

pub(super) struct Scope {
    pub(super) owned: Vec<Id>,
    /// What it lies within, `Id::NONE` for nothing: what gives the element that holds it, then what
    /// called for the view that made it, where that is another.
    pub(super) around: [Id; 2],
    /// The effects that called for the views before it in its place: each gives it again as it runs again.
    pub(super) callers: Vec<Id>,
}

pub(super) struct Memo {
    pub(super) value: Value,
    /// Works the value out again; whether it changed.
    pub(super) work: Rc<dyn Fn() -> bool>,
    pub(super) state: State,
    pub(super) running: bool,
    pub(super) readers: Vec<Link>,
    pub(super) sources: Vec<Link>,
    pub(super) owned: Vec<Id>,
    /// The least trusted cause of what it was last worked out from, and the last moment of it.
    pub(super) written: Written,
    /// Whether it is to say again whose it is, its value the same.
    pub(super) again: bool,
    /// The element whose it is, as what runs within it is; none for the interface's own scope.
    pub(super) place: Option<ElementId>,
}

pub(super) struct Observer {
    pub(super) work: Option<Work>,
    pub(super) state: State,
    pub(super) rank: Rank,
    /// The observer or the scope that it lies directly within, `Id::NONE` for nothing.
    pub(super) around: Id,
    pub(super) sources: Vec<Link>,
    pub(super) owned: Vec<Id>,
    /// How many times it ran in the settling `settling`.
    pub(super) runs: u32,
    pub(super) settling: u32,
    /// Who made it, or gave it again.
    pub(super) by: Cause,
}

pub(super) struct Slot {
    pub(super) generation: u32,
    pub(super) node: Option<Node>,
}

impl Node {
    pub(super) fn readers(&self) -> Option<&Vec<Link>> {
        match &self.kind {
            Kind::Signal { readers, .. } | Kind::Entry { readers } => Some(readers),
            Kind::Memo(memo) => Some(&memo.readers),
            Kind::Observer(_) | Kind::Task(_) | Kind::Scope(_) => None,
        }
    }

    pub(super) fn readers_mut(&mut self) -> Option<&mut Vec<Link>> {
        match &mut self.kind {
            Kind::Signal { readers, .. } | Kind::Entry { readers } => Some(readers),
            Kind::Memo(memo) => Some(&mut memo.readers),
            Kind::Observer(_) | Kind::Task(_) | Kind::Scope(_) => None,
        }
    }

    pub(super) fn sources(&self) -> Option<&Vec<Link>> {
        match &self.kind {
            Kind::Memo(memo) => Some(&memo.sources),
            Kind::Observer(observer) => Some(&observer.sources),
            _ => None,
        }
    }

    pub(super) fn sources_mut(&mut self) -> Option<&mut Vec<Link>> {
        match &mut self.kind {
            Kind::Memo(memo) => Some(&mut memo.sources),
            Kind::Observer(observer) => Some(&mut observer.sources),
            _ => None,
        }
    }

    pub(super) fn state(&self) -> Option<State> {
        match &self.kind {
            Kind::Memo(memo) => Some(memo.state),
            Kind::Observer(observer) => Some(observer.state),
            _ => None,
        }
    }

    pub(super) fn set_state(&mut self, state: State) {
        match &mut self.kind {
            Kind::Memo(memo) => memo.state = state,
            Kind::Observer(observer) => observer.state = state,
            _ => {}
        }
    }
}

/// The readers of a source that changed, to be marked.
pub(super) fn dirty(readers: &[Link]) -> Vec<(Id, State)> {
    readers.iter().map(|link| (link.id, State::Dirty)).collect()
}

pub(super) fn node(slots: &[Slot], id: Id) -> Option<&Node> {
    let slot = slots.get(id.index as usize)?;
    (slot.generation == id.generation)
        .then_some(slot.node.as_ref())
        .flatten()
}

pub(super) fn node_mut(slots: &mut [Slot], id: Id) -> Option<&mut Node> {
    let slot = slots.get_mut(id.index as usize)?;
    (slot.generation == id.generation)
        .then_some(slot.node.as_mut())
        .flatten()
}
