//! In what order the observers to look at take their turn: what is around before what is inside, so that
//! nothing runs for a part about to go, and the effects once the elements are built.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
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

/// The turn of an observer that waits. The lowest comes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Turn {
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
    /// Those that wait to know whether an effect around them, named beside each, runs: its memos are worked
    /// out only once no builder may take them back.
    asks: VecDeque<(Id, Turn)>,
    /// Those that something around went, each with the outermost that did: another may take its place.
    orphans: Vec<(Id, Turn)>,
    /// Whether the orphans looked around again since something last ran.
    looked: bool,
    marked: u64,
}

impl Queue {
    pub(super) fn push(&mut self, rank: Rank, observer: Id) {
        self.marked += 1;
        self.turns.push(Reverse(Turn {
            rank,
            marked: self.marked,
            observer,
        }));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.turns.is_empty()
            && self.held.is_empty()
            && self.asks.is_empty()
            && self.orphans.is_empty()
    }

    /// `observer` runs now: what waits for it takes its turn again, to look around once more.
    fn release(&mut self, observer: Id) {
        self.looked = false;
        let held = self.held.remove(&observer).into_iter().flatten();
        self.turns.extend(held.map(Reverse));
    }

    /// The next turn; none where the elements are not known to be built, some still waiting to ask.
    fn pop(&mut self) -> Option<Turn> {
        let Reverse(first) = self.turns.peek()?;
        if first.rank == Rank::Effect && !self.asks.is_empty() {
            return None;
        }
        self.turns.pop().map(|Reverse(turn)| turn)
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
            let turn = self.queue.borrow_mut().pop();
            if let Some(turn) = turn {
                if !self.put_off(turn) {
                    self.queue.borrow_mut().release(turn.observer);
                    return Some(turn.observer);
                }
                continue;
            }
            let asks = self.queue.borrow_mut().asks.pop_front();
            if let Some((outer, turn)) = asks {
                let runs = self.must_run(outer);
                let mut queue = self.queue.borrow_mut();
                if runs {
                    queue.held.entry(outer).or_default().push(turn);
                } else {
                    queue.turns.push(Reverse(turn));
                }
                continue;
            }
            if self.look_again() {
                continue;
            }
            let mut queue = self.queue.borrow_mut();
            let turn = queue.pop_circle()?;
            queue.release(turn.observer);
            return Some(turn.observer);
        }
    }

    /// Has the orphans look around again, nothing else being left to run; whether there are any. Where they
    /// just did, what they still lack has no other in its place: they wait for it no more.
    fn look_again(&self) -> bool {
        let mut queue = self.queue.borrow_mut();
        let orphans = std::mem::take(&mut queue.orphans);
        let Some(last) = orphans.iter().map(|(_, turn)| turn.rank).max() else {
            return false;
        };
        if queue.looked {
            // The effects first, then the builders: they may take the places that the others wait for.
            let mut went = self.went.borrow_mut();
            for (gone, _) in orphans.iter().filter(|(_, turn)| turn.rank == last) {
                went.remove(gone);
            }
        }
        queue.looked = !queue.looked;
        let turns = orphans.into_iter().map(|(_, turn)| Reverse(turn));
        queue.turns.extend(turns);
        true
    }

    /// Puts `turn` off where something around its observer has to run first; whether it did.
    fn put_off(&self, turn: Turn) -> bool {
        let slots = self.slots.borrow();
        let around = around(&slots, &self.went.borrow(), turn.observer);
        let mut queue = self.queue.borrow_mut();
        let may_not_run = |outer| match node(&slots, outer).map(|node| &node.kind) {
            Some(Kind::Observer(outer)) => {
                outer.rank == Rank::Effect && outer.state == State::Check
            }
            _ => false,
        };
        match (around.waits, around.gone) {
            (None, None) => return false,
            (Some(outer), _) if !may_not_run(outer) => {
                queue.held.entry(outer).or_default().push(turn);
            }
            (_, Some(gone)) => queue.orphans.push((gone, turn)),
            (Some(outer), None) => queue.asks.push_back((outer, turn)),
        }
        true
    }
}

/// What `id` lies directly within: one for an observer; for a scope, what gives its element, and what
/// called for its view; and, apart, the effects that called for those before it.
fn links(slots: &[Slot], id: Id) -> ([Id; 2], &[Id]) {
    match node(slots, id).map(|node| &node.kind) {
        Some(Kind::Observer(observer)) => ([observer.around, Id::NONE], &[]),
        Some(Kind::Scope(scope)) => (scope.around, &scope.callers),
        _ => ([Id::NONE; 2], &[]),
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
    /// What has several ways out, and was passed. It alone leads twice to one place, or back to itself: the
    /// first way always goes up the tree of the elements.
    forks: Vec<Id>,
    /// The outermost that went.
    gone: Option<Id>,
}

impl Walk<'_> {
    /// The outermost observer that waits, among `within` and what is around them.
    fn outermost(&mut self, (within, callers): ([Id; 2], &[Id])) -> Option<Id> {
        within
            .into_iter()
            .chain(callers.iter().copied())
            .find_map(|id| {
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
                if further.0[1] != Id::NONE || !further.1.is_empty() {
                    self.forks.push(id);
                }
                let waits = node.state().is_some_and(|state| state != State::Clean);
                self.outermost(further).or(waits.then_some(id))
            })
    }
}
