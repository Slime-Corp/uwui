//! How the handle that a program holds reaches the source that it names.

use std::rc::Rc;

use super::thread::numbered;
use super::{At, Graph, Id, Value};

/// A signal, a memo or a list of signals, as its handle names it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Handle {
    pub(super) graph: u32,
    pub(super) id: Id,
    /// Where it was made, which outlives it.
    pub(super) made: At,
}

impl PartialEq for Handle {
    fn eq(&self, other: &Self) -> bool {
        (self.graph, self.id) == (other.graph, other.id)
    }
}

impl Eq for Handle {}

impl Handle {
    pub(crate) fn made(&self) -> At {
        self.made
    }

    /// Its graph, while the source is there.
    pub(crate) fn graph(&self) -> Option<Rc<Graph>> {
        numbered(self.graph).filter(|graph| graph.is_there(self.id))
    }

    /// Its graph, for the read at `at`.
    pub(crate) fn graph_read(&self, at: At) -> Rc<Graph> {
        self.graph().unwrap_or_else(|| {
            panic!(
                "a signal made at {} is read at {at} once what made it is gone\n  fix: make it where it \
                 lasts, in `Children::once` for as long as its element, or in `Ui::in_scope` for as \
                 long as the interface; or read it by `try_get`, which then gives none",
                self.made
            )
        })
    }

    /// Its value, up to date, which what runs now follows where `follows` asks it.
    pub(crate) fn value(&self, at: At, follows: bool) -> Value {
        let graph = self.graph_read(at);
        graph.refresh(self.id);
        if follows {
            graph.followed(self.id, self.made, at);
        }
        if let Some(written) = graph.written(self.id) {
            graph.read(written);
        }
        graph.held(self.id)
    }

    /// What a signal holds, for what reads nothing of it: a write, or a list, whose entries each say who
    /// wrote them.
    pub(crate) fn held(&self, graph: &Graph) -> Value {
        graph.held(self.id)
    }

    /// What runs now changes its value in place, and so reads what is there.
    pub(crate) fn read_in_place(&self) {
        if let Some(graph) = self.graph()
            && let Some(written) = graph.written(self.id)
        {
            graph.read(written);
        }
    }

    /// What runs now gave it another value: what read it is told.
    pub(crate) fn changed(&self) {
        if let Some(graph) = self.graph() {
            graph.wrote(self.id);
            graph.changed(self.id);
        }
    }

    /// What runs now changed a part of it: the program leaves the rest to who wrote it.
    pub(crate) fn changed_in_part(&self) {
        if let Some(graph) = self.graph() {
            graph.wrote_in_part(self.id);
            graph.changed(self.id);
        }
    }

    /// What runs now gave it the value that it held: an agent's is its own no more, but another's.
    pub(crate) fn confirmed(&self) {
        if let Some(graph) = self.graph()
            && let Some(mut written) = graph.written(self.id)
        {
            written.confirmed(graph.written_now());
            graph.set_written(self.id, written);
        }
    }
}
