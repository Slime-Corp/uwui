//! The graphs of a thread's interfaces, by which a signal's handle, copied anywhere on it, finds its own.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::Graph;
use crate::host::TargetId;

// `RefCell::default`, which is no `const`: clippy asks for `const` again on Android where it is written.
thread_local! {
    /// The graphs of this thread's interfaces.
    static GRAPHS: RefCell<Vec<(u32, Weak<Graph>)>> = RefCell::default();
    /// The graph of the interface that calls the program now.
    static CURRENT: RefCell<Option<Rc<Graph>>> = RefCell::default();
    /// The graph of the interface in which something runs under a cause, the program's or not.
    static ACTING: RefCell<Option<Rc<Graph>>> = RefCell::default();
    /// The targets drawn in this round of frames, each with its graph's number: it ends as one is drawn again.
    static DRAWN: RefCell<Vec<(u32, TargetId)>> = RefCell::default();
}

// A function reloaded in development would read an empty copy of its own of a thread's local that it
// reached itself (docs/rules/reload.md): those below, neither generic nor inlined, are alone to.

/// The graph numbered `number`, while its interface lives on this thread.
#[inline(never)]
pub(super) fn numbered(number: u32) -> Option<Rc<Graph>> {
    GRAPHS
        .try_with(|graphs| {
            let graphs = graphs.borrow();
            let (_, graph) = graphs.iter().find(|(each, _)| *each == number)?;
            graph.upgrade()
        })
        .ok()
        .flatten()
}

/// Whether an interface lives on this thread.
#[inline(never)]
pub(crate) fn has_interface() -> bool {
    GRAPHS
        .try_with(|graphs| !graphs.borrow().is_empty())
        .unwrap_or(false)
}

/// Whether the interface of the graph numbered `number` is the only one of this thread.
#[inline(never)]
pub(super) fn is_alone(number: u32) -> bool {
    let alone = |graphs: &RefCell<Vec<(u32, Weak<Graph>)>>| matches!(graphs.borrow()[..], [(only, _)] if only == number);
    GRAPHS.try_with(alone).unwrap_or(false)
}

/// What `fold`, which makes no interface nor lets one go, gives of each graph of this thread's interfaces and
/// of what it gave before, from `first` on.
pub(super) fn fold_graphs<T>(first: T, mut fold: impl FnMut(T, Rc<Graph>) -> T) -> T {
    let mut given = first;
    let mut place = 0;
    while let Some(graph) = at_place(&mut place) {
        given = fold(given, graph);
    }
    given
}

/// The first graph of this thread's from `place` on, which then names the one after it.
#[inline(never)]
fn at_place(place: &mut usize) -> Option<Rc<Graph>> {
    let next = GRAPHS.try_with(|graphs| {
        let graphs = graphs.borrow();
        graphs
            .iter()
            .enumerate()
            .skip(*place)
            .find_map(|(at, (_, each))| {
                *place = at + 1;
                each.upgrade()
            })
    });
    next.ok().flatten()
}

#[inline(never)]
pub(super) fn register(number: u32, graph: Weak<Graph>) {
    GRAPHS.with(|graphs| graphs.borrow_mut().push((number, graph)));
}

#[inline(never)]
pub(super) fn unregister(number: u32) {
    let _ = GRAPHS.try_with(|graphs| graphs.borrow_mut().retain(|(each, _)| *each != number));
    let _ = DRAWN.try_with(|drawn| drawn.borrow_mut().retain(|(each, _)| *each != number));
}

/// Puts `graph` in place of the one that calls the program now, which it gives.
#[inline(never)]
pub(super) fn replace_current(graph: Option<Rc<Graph>>) -> Option<Rc<Graph>> {
    CURRENT
        .try_with(|current| std::mem::replace(&mut *current.borrow_mut(), graph))
        .ok()
        .flatten()
}

/// The graph of the interface that calls the program now.
#[inline(never)]
pub(crate) fn current() -> Option<Rc<Graph>> {
    CURRENT
        .try_with(|current| current.borrow().clone())
        .ok()
        .flatten()
}

/// Puts `graph` in place of the one in which something runs under a cause now, which it gives.
#[inline(never)]
pub(super) fn replace_acting(graph: Option<Rc<Graph>>) -> Option<Rc<Graph>> {
    ACTING
        .try_with(|acting| std::mem::replace(&mut *acting.borrow_mut(), graph))
        .ok()
        .flatten()
}

/// The graph of the interface in which something runs under a cause now.
#[inline(never)]
pub(crate) fn acting() -> Option<Rc<Graph>> {
    ACTING
        .try_with(|acting| acting.borrow().clone())
        .ok()
        .flatten()
}

/// `target`, of the graph numbered `number`, was drawn: whether a round of frames ends, and another begins.
#[inline(never)]
pub(super) fn round_ends(number: u32, target: TargetId) -> bool {
    let drew = |drawn: &RefCell<Vec<(u32, TargetId)>>| {
        let mut drawn = drawn.borrow_mut();
        let again = drawn.contains(&(number, target));
        if again {
            drawn.clear();
        }
        drawn.push((number, target));
        again
    };
    DRAWN.try_with(drew).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interface_that_goes_leaves_none_of_its_windows() {
        assert!(!round_ends(7, TargetId::MAIN));
        assert!(round_ends(7, TargetId::MAIN));
        unregister(7);
        assert!(!round_ends(7, TargetId::MAIN));
    }
}
