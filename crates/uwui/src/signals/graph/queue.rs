//! In what order the observers to look at take their turn: what is around before what is inside, so that
//! nothing runs for a part about to go, and the effects once the elements are built.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::rc::Rc;

use super::nodes::{Kind, Slot, State, node, node_mut};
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

/// How far a turn was put off.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Own,
    /// After the effects: what was around went, and one of them may take its place.
    AfterEffects,
    /// All that is left wait for one another.
    Alone,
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
    marked: u64,
}

impl Queue {
    pub(super) fn push(&mut self, rank: Rank, observer: Id) {
        self.marked += 1;
        self.turns.push(Reverse(Turn {
            stage: Stage::Own,
            rank,
            marked: self.marked,
            observer,
        }));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.turns.is_empty() && self.held.is_empty()
    }

    fn pop(&mut self) -> Option<Turn> {
        if self.turns.is_empty() {
            let left = self.held.drain().flat_map(|(_, held)| held);
            self.turns.extend(left.map(|turn| {
                Reverse(Turn {
                    stage: Stage::Alone,
                    ..turn
                })
            }));
        }
        self.turns.pop().map(|Reverse(turn)| turn)
    }

    /// `observer` runs now: what waits for it takes its turn again, to look around once more.
    fn release(&mut self, observer: Id) {
        let held = self.held.remove(&observer).into_iter().flatten();
        self.turns.extend(held.map(Reverse));
    }
}

/// What is around an observer.
enum Around {
    Still,
    /// This one, the outermost, may have to run.
    Waits(Id),
    /// Something around it went.
    Gone,
}

impl Graph {
    /// The next observer whose turn it is, nothing around it being to run.
    pub(super) fn next_turn(self: &Rc<Self>) -> Option<Id> {
        loop {
            let turn = self.queue.borrow_mut().pop()?;
            if turn.stage == Stage::Alone || !self.put_off(turn) {
                self.queue.borrow_mut().release(turn.observer);
                return Some(turn.observer);
            }
        }
    }

    /// Puts `turn` off where something around its observer has to run first; whether it did.
    fn put_off(self: &Rc<Self>, turn: Turn) -> bool {
        loop {
            let around = around(&self.slots.borrow(), turn.observer);
            match around {
                Around::Still => return false,
                Around::Waits(outer) => {
                    // Where only a memo that it read may have changed, it is known now.
                    if self.must_run(outer) {
                        let mut queue = self.queue.borrow_mut();
                        queue.held.entry(outer).or_default().push(turn);
                        return true;
                    }
                }
                Around::Gone if turn.stage == Stage::Own => {
                    let turn = Turn {
                        stage: Stage::AfterEffects,
                        ..turn
                    };
                    self.queue.borrow_mut().turns.push(Reverse(turn));
                    return true;
                }
                Around::Gone => {
                    // Nothing took its place.
                    forget_gone(&mut self.slots.borrow_mut(), turn.observer);
                    return false;
                }
            }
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

fn around(slots: &[Slot], observer: Id) -> Around {
    let mut walk = Walk {
        slots,
        // Its own view may lie around it, where it gives again the part that it is in.
        from: observer,
        forks: Vec::new(),
        gone: false,
    };
    match walk.outermost(links(slots, observer)) {
        Some(outer) => Around::Waits(outer),
        None if walk.gone => Around::Gone,
        None => Around::Still,
    }
}

/// A walk outwards.
struct Walk<'a> {
    slots: &'a [Slot],
    from: Id,
    /// What has two ways out, and was passed. It alone leads twice to one place, or back to itself: the
    /// first way always goes up the tree of the elements.
    forks: Vec<Id>,
    /// Whether something around went.
    gone: bool,
}

impl Walk<'_> {
    /// The outermost observer that waits, among `within` and what is around them.
    fn outermost(&mut self, within: [Id; 2]) -> Option<Id> {
        within.into_iter().find_map(|id| {
            if id == Id::NONE || id == self.from || self.forks.contains(&id) {
                return None;
            }
            let Some(node) = node(self.slots, id) else {
                self.gone = true;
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

/// Has `observer` lie no more within what went.
fn forget_gone(slots: &mut [Slot], observer: Id) {
    let mut left = vec![observer];
    let mut seen = Vec::new();
    while let Some(id) = left.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let kept = links(slots, id).map(|within| {
            let there = within != Id::NONE && node(slots, within).is_some();
            if there { within } else { Id::NONE }
        });
        match node_mut(slots, id).map(|node| &mut node.kind) {
            Some(Kind::Observer(observer)) => observer.around = kept[0],
            Some(Kind::Scope(scope)) => scope.around = kept,
            _ => {}
        }
        left.extend(kept.into_iter().filter(|&within| within != Id::NONE));
    }
}
