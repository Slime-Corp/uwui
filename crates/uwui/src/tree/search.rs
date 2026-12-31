//! The searches of the element at a point and of those that can hold the focus, how many elements
//! they visit, and the walks over every element.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::interact::inside;
use super::{ElementId, Node, Ui, Visits};
use crate::style::Display;

/// How many elements the searches visited since it was last asked. A search only reads the
/// interface, which several threads may do at once: hence the atomics.
#[derive(Debug, Default)]
pub(super) struct Searched {
    point: AtomicUsize,
    focus: AtomicUsize,
}

impl Searched {
    /// Tells `visits` the elements visited since the last call.
    pub(super) fn take(&mut self, visits: &mut Visits) {
        visits.pointer = std::mem::take(self.point.get_mut());
        visits.focus = std::mem::take(self.focus.get_mut());
    }
}

impl Ui {
    /// Every element, in no order, with its node.
    pub(super) fn nodes(&self) -> impl Iterator<Item = (ElementId, &Node)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            let id = ElementId {
                index: index as u32,
                generation: slot.generation,
            };
            Some((id, slot.node.as_ref()?))
        })
    }

    /// The elements whose press runs an action ([`Element::runs`]).
    pub(super) fn running(&self) -> impl Iterator<Item = (ElementId, &Node)> {
        self.nodes().filter(|(_, node)| node.element.runs.is_some())
    }

    /// The deepest element below `id`, itself included, drawn at `x` and `y`.
    pub(super) fn hit(&self, id: ElementId, x: f32, y: f32) -> Option<ElementId> {
        let mut visited = 0;
        let hit = self.deepest(id, [x, y], &mut visited);
        self.interaction
            .searched
            .point
            .fetch_add(visited, Ordering::Relaxed);
        hit
    }

    /// What [`Ui::hit`] gives, adding the elements that it reaches to `visited`.
    fn deepest(&self, id: ElementId, at: [f32; 2], visited: &mut usize) -> Option<ElementId> {
        let node = self.node(id)?;
        *visited += 1;
        if node.style.layout.display == Display::None {
            return None;
        }
        // Children drawn later lie on top.
        for &child in node.children.iter().rev() {
            if let Some(hit) = self.deepest(child, at, visited) {
                return Some(hit);
            }
        }
        holds(node, at).then_some(id)
    }

    /// The elements below `root` that can hold the focus, in the order of the tree.
    pub(super) fn focusables(&self, root: ElementId) -> Vec<ElementId> {
        let mut found = Vec::new();
        let mut stack = vec![root];
        let mut visited = 0;
        while let Some(id) = stack.pop() {
            visited += 1;
            let Some(node) = self.node(id) else {
                continue;
            };
            if node.style.layout.display == Display::None {
                continue;
            }
            if node.element.kind.takes_pointer() && !node.state.shows_disabled() {
                found.push(id);
            }
            stack.extend(node.children.iter().rev().copied());
        }
        self.interaction
            .searched
            .focus
            .fetch_add(visited, Ordering::Relaxed);
        found
    }
}

/// Whether `node`'s box holds the point `x` and `y`, in pixels of the screen, its clip holding it
/// too.
fn holds(node: &Node, [x, y]: [f32; 2]) -> bool {
    inside(node.rect, x, y) && node.clip.is_none_or(|clip| inside(clip, x, y))
}
