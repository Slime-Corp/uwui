//! How what an element keeps of the program's to run goes, each closure and each value apart
//! ([`Drops`]).

use super::{At, Bound, Builder, Held, Lives};
use crate::drops::{Apart, Drops};
use crate::tree::{ElementId, Ui};

impl Bound {
    pub(in crate::tree) fn let_go(self, drops: &mut Drops) {
        self.values.let_go(drops);
        self.handlers.let_go(drops);
    }
}

impl Held {
    pub(in crate::tree) fn let_go(self, drops: &mut Drops) {
        drops.let_go(self.live);
        self.kept.let_go(drops);
        self.values.let_go(drops);
        self.handlers.let_go(drops);
    }
}

impl Lives {
    /// Lets go of all that the interface still runs, then of its signals.
    pub(in crate::tree) fn let_go(&mut self, drops: &mut Drops) {
        self.let_departed_go(drops);
        std::mem::take(&mut self.later).let_go(drops);
        std::mem::take(&mut self.trial.given).let_go(drops);
        self.graph.let_go(drops);
    }

    /// Takes out the builders given again to `id`, which are not to be tried.
    pub(super) fn take_later(&mut self, id: ElementId) -> Apart<(ElementId, At, Builder)> {
        let taken = self.later.extract_if(.., |(later, _, _)| *later == id);
        Apart::from(taken.collect::<Vec<_>>())
    }

    /// Lets go of the handlers of the elements that went, whose last actions came.
    pub(super) fn let_departed_go(&mut self, drops: &mut Drops) {
        for (_, handlers) in self.departed.drain(..) {
            handlers.let_go(drops);
        }
    }
}

impl Ui {
    /// What `id`, removed, kept to run goes; its handlers once its last actions reached them.
    pub(in crate::tree) fn let_go(&mut self, id: ElementId, mut held: Held, drops: &mut Drops) {
        let live = held.live.as_ref().map(|live| live.observer);
        let values = held.values.iter().map(|(observer, _)| *observer);
        let leaving = values
            .chain(live)
            .chain(held.run)
            .chain(held.scope)
            .collect();
        self.lives.graph.leave_into(leaving, drops);
        self.hide_live(id, &held.values);
        if !held.handlers.is_empty() {
            self.lives.graph.note_leaving();
            let handlers = std::mem::take(&mut held.handlers);
            self.lives.departed.push((id, handlers));
        }
        self.lives.take_later(id).let_go(drops);
        held.let_go(drops);
    }
}
