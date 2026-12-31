//! How a graph goes with its interface.

use super::nodes::{Kind, Node};
use super::{Graph, Work};
use crate::drops::Drops;

impl Graph {
    /// Drops every value, closure and task, each apart. The signals last: what holds one may read it as it
    /// goes.
    pub(crate) fn let_go(&self, drops: &mut Drops) {
        for signals in [false, true] {
            let mut place = 0;
            while let Some(node) = self.take_from(&mut place, signals) {
                node.let_go(drops);
            }
        }
    }

    /// Takes out the first node from `place` on, which then names the one after it: any, or, without
    /// `signals`, one that is no signal.
    fn take_from(&self, place: &mut usize, signals: bool) -> Option<Node> {
        let mut slots = self.slots.borrow_mut();
        while let Some(slot) = slots.get_mut(*place) {
            *place += 1;
            let goes = |node: &mut Node| signals || !matches!(node.kind, Kind::Signal { .. });
            if let Some(node) = slot.node.take_if(goes) {
                return Some(node);
            }
        }
        None
    }
}

impl Node {
    /// Whether it holds a closure or a task of the program's, to be dropped.
    pub(super) fn holds_code(&self) -> bool {
        match &self.kind {
            Kind::Memo(_) | Kind::Task(_) => true,
            Kind::Observer(observer) => matches!(observer.work, Some(Work::Effect(..))),
            Kind::Signal { .. } | Kind::Entry { .. } | Kind::Scope(_) => false,
        }
    }

    /// Drops what it holds of the program's, each apart.
    pub(super) fn let_go(self, drops: &mut Drops) {
        match self.kind {
            Kind::Memo(memo) => {
                drops.let_go(memo.work);
                drops.let_go(memo.value);
            }
            kind => drops.let_go(kind),
        }
    }
}
