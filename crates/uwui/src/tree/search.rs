//! The search of the element at a point, and how many elements it visits.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::interact::inside;
use super::{ElementId, Node, Ui};
use crate::style::Display;

/// How many elements the searches of a point visited since it was last asked. A search only reads
/// the interface, which several threads may do at once: hence the atomic.
#[derive(Debug, Default)]
pub(super) struct Searched(AtomicUsize);

impl Searched {
    /// The elements visited since the last call.
    pub(super) fn take(&mut self) -> usize {
        std::mem::take(self.0.get_mut())
    }
}

impl Ui {
    /// The deepest element below `id`, itself included, drawn at `x` and `y`.
    pub(super) fn hit(&self, id: ElementId, x: f32, y: f32) -> Option<ElementId> {
        let mut visited = 0;
        let hit = self.deepest(id, [x, y], &mut visited);
        self.interaction
            .searched
            .0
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
}

/// Whether `node`'s box holds the point `x` and `y`, in pixels of the screen, its clip holding it
/// too.
fn holds(node: &Node, [x, y]: [f32; 2]) -> bool {
    inside(node.rect, x, y) && node.clip.is_none_or(|clip| inside(clip, x, y))
}
