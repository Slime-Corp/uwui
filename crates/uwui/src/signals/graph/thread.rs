//! The graphs of a thread's interfaces, by which a signal's handle, copied anywhere on it, finds its own.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::Graph;

// `RefCell::default`, which is no `const`: clippy asks for `const` again on Android where it is written.
thread_local! {
    /// The graphs of this thread's interfaces.
    static GRAPHS: RefCell<Vec<(u32, Weak<Graph>)>> = RefCell::default();
    /// The graph of the interface that calls the program now.
    static CURRENT: RefCell<Option<Rc<Graph>>> = RefCell::default();
    /// The graph of the interface in which something runs under a cause, the program's or not.
    static ACTING: RefCell<Option<Rc<Graph>>> = RefCell::default();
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

/// The graphs of this thread's interfaces.
#[inline(never)]
pub(super) fn of_this_thread() -> Vec<Rc<Graph>> {
    let upgraded = |graphs: &RefCell<Vec<(u32, Weak<Graph>)>>| {
        let graphs = graphs.borrow();
        graphs
            .iter()
            .filter_map(|(_, each)| each.upgrade())
            .collect()
    };
    GRAPHS.try_with(upgraded).unwrap_or_default()
}

#[inline(never)]
pub(super) fn register(number: u32, graph: Weak<Graph>) {
    GRAPHS.with(|graphs| graphs.borrow_mut().push((number, graph)));
}

#[inline(never)]
pub(super) fn unregister(number: u32) {
    let _ = GRAPHS.try_with(|graphs| graphs.borrow_mut().retain(|(each, _)| *each != number));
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
