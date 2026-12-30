//! In what order the observers to look at take their turn: what is around before what is inside, so that
//! nothing runs for a part about to go, and the effects once the elements are built.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::rc::Rc;

use super::nodes::{Kind, Slot, State, node};
use super::{Graph, Id};

/// What an observer runs. Among those that wait, the lowest goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rank {
    /// A closure that gives a value of an element: how many rows a list has, which its builder asks.
    Value,
    /// What makes an element's children.
    Builder,
    /// It finds the elements built.
    Effect,
}

/// When a turn comes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// What gives the elements.
    Elements,
    /// What waits for an effect that may not have to run: its memos are worked out only now, once no
    /// builder may take them back.
    Checks,
    Effects,
}

/// The turn of an observer that waits. The lowest comes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Turn {
    stage: Stage,
    rank: Rank,
    /// The order that they were marked in.
    marked: u64,
    observer: Id,
}

/// The observers to look at.
#[derive(Default)]
pub(super) struct Queue {
    turns: BinaryHeap<Reverse<Turn>>,
    /// Those that wait for another around them, by that one.
    held: HashMap<Id, Vec<Turn>>,
    /// Those that something around went, each with the outermost that did: another may take its place.
    orphans: Vec<(Id, Turn)>,
    /// Whether the orphans looked around again since something last ran.
    looked: bool,
    marked: u64,
}

impl Queue {
    pub(super) fn push(&mut self, rank: Rank, observer: Id) {
        self.marked += 1;
        let stage = match rank {
            Rank::Value | Rank::Builder => Stage::Elements,
            Rank::Effect => Stage::Effects,
        };
        self.turns.push(Reverse(Turn {
            stage,
            rank,
            marked: self.marked,
            observer,
        }));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.turns.is_empty() && self.held.is_empty() && self.orphans.is_empty()
    }

    /// `observer` runs now: what waits for it takes its turn again, to look around once more.
    fn release(&mut self, observer: Id) {
        self.looked = false;
        let held = self.held.remove(&observer).into_iter().flatten();
        self.turns.extend(held.map(Reverse));
    }

    /// Of those that wait for one another, the first that another waits for.
    fn pop_circle(&mut self) -> Option<Turn> {
        let held = self.held.values().flatten();
        let first = *held
            .filter(|turn| self.held.contains_key(&turn.observer))
            .min()?;
        for held in self.held.values_mut() {
            held.retain(|turn| *turn != first);
        }
        self.held.retain(|_, held| !held.is_empty());
        Some(first)
    }
}

/// What is around an observer.
struct Around {
    /// The outermost that may have to run.
    waits: Option<Id>,
    /// The outermost that went since all was last still.
    gone: Option<Id>,
}

impl Graph {
    /// The next observer whose turn it is, nothing around it being to run.
    pub(super) fn next_turn(self: &Rc<Self>) -> Option<Id> {
        loop {
            let turn = self.queue.borrow_mut().turns.pop();
            if let Some(Reverse(turn)) = turn {
                if !self.put_off(turn) {
                    self.queue.borrow_mut().release(turn.observer);
                    return Some(turn.observer);
                }
                continue;
            }
            let mut queue = self.queue.borrow_mut();
            let orphans = std::mem::take(&mut queue.orphans);
            if let Some(&(gone, _)) = orphans.iter().min_by_key(|(_, turn)| *turn) {
                // The outermost that is still gone once they have looked again has no other in its place.
                if queue.looked {
                    self.went.borrow_mut().remove(&gone);
                }
                queue.looked = !queue.looked;
                let turns = orphans.into_iter().map(|(_, turn)| Reverse(turn));
                queue.turns.extend(turns);
                continue;
            }
            let turn = queue.pop_circle()?;
            queue.release(turn.observer);
            return Some(turn.observer);
        }
    }

    /// Puts `turn` off where something around its observer has to run first; whether it did.
    fn put_off(self: &Rc<Self>, turn: Turn) -> bool {
        loop {
            let around = around(&self.slots.borrow(), &self.went.borrow(), turn.observer);
            let Some(outer) = around.waits else {
                let Some(gone) = around.gone else {
                    return false;
                };
                self.queue.borrow_mut().orphans.push((gone, turn));
                return true;
            };
            let may_not_run = match node(&self.slots.borrow(), outer).map(|node| &node.kind) {
                Some(Kind::Observer(outer)) => {
                    outer.rank == Rank::Effect && outer.state == State::Check
                }
                _ => false,
            };
            if may_not_run {
                if let Some(gone) = around.gone {
                    self.queue.borrow_mut().orphans.push((gone, turn));
                    return true;
                }
                if turn.stage == Stage::Elements {
                    let stage = Stage::Checks;
                    let turn = Reverse(Turn { stage, ..turn });
                    self.queue.borrow_mut().turns.push(turn);
                    return true;
                }
                if !self.must_run(outer) {
                    continue;
                }
            }
            let mut queue = self.queue.borrow_mut();
            queue.held.entry(outer).or_default().push(turn);
            return true;
        }
    }
}

/// What `id` lies directly within: one for an observer; for a scope, what gives its element, and what
/// called for its view.
fn links(slots: &[Slot], id: Id) -> [Id; 2] {
    match node(slots, id).map(|node| &node.kind) {
        Some(Kind::Observer(observer)) => [observer.around, Id::NONE],
        Some(Kind::Scope(scope)) => scope.around,
        _ => [Id::NONE; 2],
    }
}

fn around(slots: &[Slot], went: &HashSet<Id>, observer: Id) -> Around {
    let mut walk = Walk {
        slots,
        went,
        // Its own view may lie around it, where it gives again the part that it is in.
        from: observer,
        forks: Vec::new(),
        gone: None,
    };
    let waits = walk.outermost(links(slots, observer));
    Around {
        waits,
        gone: walk.gone,
    }
}

/// A walk outwards.
struct Walk<'a> {
    slots: &'a [Slot],
    went: &'a HashSet<Id>,
    from: Id,
    /// What has two ways out, and was passed. It alone leads twice to one place, or back to itself: the
    /// first way always goes up the tree of the elements.
    forks: Vec<Id>,
    /// The outermost that went.
    gone: Option<Id>,
}

impl Walk<'_> {
    /// The outermost observer that waits, among `within` and what is around them.
    fn outermost(&mut self, within: [Id; 2]) -> Option<Id> {
        within.into_iter().find_map(|id| {
            if id == Id::NONE || id == self.from || self.forks.contains(&id) {
                return None;
            }
            let Some(node) = node(self.slots, id) else {
                if self.went.contains(&id) {
                    self.gone.get_or_insert(id);
                }
                return None;
            };
            let further = links(self.slots, id);
            if further[1] != Id::NONE {
                self.forks.push(id);
            }
            let waits = node.state().is_some_and(|state| state != State::Clean);
            self.outermost(further).or(waits.then_some(id))
        })
    }
}
