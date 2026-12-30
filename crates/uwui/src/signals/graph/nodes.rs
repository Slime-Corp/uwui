//! What a graph of signals holds: its nodes, in places that are taken again, and the links between them.

use std::rc::Rc;

use super::{At, Depth, Rank, Value, Work};

/// A node of a graph: its place, and the generation of that place, so that the id of a node gone names
/// no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Id {
    pub(super) index: u32,
    pub(super) generation: u32,
}

impl Id {
    /// The scope of a call that made nothing yet: the first thing made there makes it.
    pub(super) const UNMADE: Self = Self {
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
    },
    /// What a list of signals has read of one entry: a source without a value, gone with its last
    /// reader.
    Entry {
        readers: Vec<Link>,
    },
    Memo(Box<Memo>),
    Observer(Box<Observer>),
    /// What a call made, to go together.
    Scope(Box<Scope>),
}

#[derive(Default)]
pub(super) struct Scope {
    pub(super) owned: Vec<Id>,
    /// What runs around it.
    pub(super) depth: Depth,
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
}

pub(super) struct Observer {
    pub(super) work: Option<Work>,
    pub(super) state: State,
    /// What runs around it.
    pub(super) depth: Depth,
    pub(super) sources: Vec<Link>,
    pub(super) owned: Vec<Id>,
    /// How many times it ran in the settling `settling`.
    pub(super) runs: u32,
    pub(super) settling: u32,
}

impl Observer {
    fn is_effect(&self) -> bool {
        matches!(self.work, Some(Work::Effect(_)))
    }

    pub(super) fn rank(&self) -> Rank {
        (self.is_effect(), self.depth.effects, self.depth.others)
    }

    /// The depth of what it, `id`, makes.
    pub(super) fn inside(&self, id: Id) -> Depth {
        if self.is_effect() {
            self.depth.in_effect(id)
        } else {
            self.depth.in_element()
        }
    }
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
            Kind::Observer(_) | Kind::Scope(_) => None,
        }
    }

    pub(super) fn readers_mut(&mut self) -> Option<&mut Vec<Link>> {
        match &mut self.kind {
            Kind::Signal { readers, .. } | Kind::Entry { readers } => Some(readers),
            Kind::Memo(memo) => Some(&mut memo.readers),
            Kind::Observer(_) | Kind::Scope(_) => None,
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
