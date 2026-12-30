//! In what order the observers to look at take their turn: what is around before what is inside, and the
//! effects once the elements are built.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use super::nodes::{Kind, Slot, State, node};
use super::{Id, Rank};

/// The turn of an observer that waits. The lowest comes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Turn {
    rank: Rank,
    /// The observer's own rank, where `rank` puts it off.
    own: Rank,
    /// The order that they were marked in.
    marked: u64,
    observer: Id,
}

/// What an element's closure or builder has to wait for.
enum Around {
    Nothing,
    /// This effect around it, which is to run too, and may have it go.
    Effect(Id),
    /// An effect around it went, of which only this depth is known: the one that came in its place may have
    /// it go.
    Gone {
        effects: u16,
    },
}

/// The observers to look at.
#[derive(Default)]
pub(super) struct Queue {
    turns: BinaryHeap<Reverse<Turn>>,
    /// Those that wait for an effect around them, by that effect.
    held: HashMap<Id, Vec<Reverse<Turn>>>,
    marked: u64,
}

impl Queue {
    pub(super) fn push(&mut self, rank: Rank, observer: Id) {
        self.marked += 1;
        self.turns.push(Reverse(Turn {
            rank,
            own: rank,
            marked: self.marked,
            observer,
        }));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// The next observer to look at, of the nodes `slots`.
    pub(super) fn pop(&mut self, slots: &[Slot]) -> Option<Id> {
        loop {
            let Reverse(turn) = self.turns.pop()?;
            let (after_the_elements, ..) = turn.rank;
            if after_the_elements {
                // What it held takes its turn as soon as it has run.
                let held = self.held.remove(&turn.observer);
                self.turns.extend(held.into_iter().flatten());
                return Some(turn.observer);
            }
            match around(slots, turn.observer) {
                Around::Nothing => return Some(turn.observer),
                Around::Effect(effect) => {
                    self.held.entry(effect).or_default().push(Reverse(turn));
                }
                // After every effect that may be the one.
                Around::Gone { effects } => self.turns.push(Reverse(Turn {
                    rank: (true, effects - 1, u16::MAX),
                    ..turn
                })),
            }
        }
    }
}

fn around(slots: &[Slot], observer: Id) -> Around {
    let Some(Kind::Observer(inner)) = node(slots, observer).map(|node| &node.kind) else {
        return Around::Nothing;
    };
    let mut depth = inner.depth;
    while depth.effects > 0 {
        let Some(Kind::Observer(effect)) = node(slots, depth.effect).map(|node| &node.kind) else {
            return Around::Gone {
                effects: depth.effects,
            };
        };
        if effect.state != State::Clean {
            return Around::Effect(depth.effect);
        }
        depth = effect.depth;
    }
    Around::Nothing
}
