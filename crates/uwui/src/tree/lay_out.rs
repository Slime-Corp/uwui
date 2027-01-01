//! What a frame lays out again: the roots and the lists that changed, and the places of what scrolled.

use super::{ElementId, FrameStats, Ui};
use crate::host::TargetId;
use crate::layout;

impl Ui {
    /// Lays out the roots and the lists of `t` that changed, and places again what scrolled and what follows it; adds
    /// the lists that may show other rows to `lists`.
    pub(super) fn lay_out_changed(
        &mut self,
        t: TargetId,
        stats: &mut FrameStats,
        lists: &mut Vec<ElementId>,
    ) {
        self.note_scrolled_from();
        let mut laid_out = Vec::new();
        for root in self.roots.clone() {
            if self
                .node(root)
                .is_some_and(|node| node.drawn_on == t && node.changed.layout)
            {
                lists.extend(layout::lay_out(self, root, &mut stats.visits));
                stats.layouts += 1;
                laid_out.push(root);
            }
        }
        for list in std::mem::take(&mut self.relaid) {
            match self.target_of(list) {
                Some(on) if on != t => self.relaid.push(list),
                // A list of a root laid out above has had its rows laid out with it.
                Some(_)
                    if self
                        .root_of(list)
                        .is_some_and(|root| !laid_out.contains(&root)) =>
                {
                    lists.extend(layout::lay_out_list(self, list, &mut stats.visits));
                    stats.lists += 1;
                }
                _ => {}
            }
        }
        for id in std::mem::take(&mut self.scrolled) {
            match self.target_of(id) {
                Some(on) if on == t => {
                    layout::place_below(self, id, &mut stats.visits);
                    lists.push(id);
                }
                Some(_) => self.scrolled.push(id),
                None => {}
            }
        }
        // A layer follows its anchor, which a layout or a scroll may have moved.
        let followed = self.follow_anchors(t, &mut stats.visits);
        stats.layouts += followed.len();
        lists.extend(followed);
    }
}
