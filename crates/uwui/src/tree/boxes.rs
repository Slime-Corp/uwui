//! What a frame gathers of a target's elements: what they draw, and whether a box that takes a press moved, for
//! a host that delays a press which grants something.

use super::{ElementId, Kind, Ui};
use crate::Rect;
use crate::display::DisplayList;
use crate::host::TargetId;
use crate::layout::intersect;
use crate::paint;

/// The boxes of a target that take a press, in the order that they are drawn: a sum that any change of one
/// changes, by which two frames are compared without keeping either's boxes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Boxes(u64);

impl Boxes {
    fn add(&mut self, word: u32) {
        // FNV's sum, a word at a time, turned so that the last ones reach every bit too.
        self.0 = (self.0 ^ u64::from(word))
            .wrapping_mul(0x0100_0000_01b3)
            .rotate_left(5);
    }

    /// `id` takes a press in `shown`, the part in sight of its box, `rect`.
    fn tell(&mut self, id: ElementId, rect: Rect, shown: Rect) {
        self.add(id.index);
        self.add(id.generation);
        for rect in [rect, shown] {
            for side in [rect.x, rect.y, rect.width, rect.height] {
                self.add(side.to_bits());
            }
        }
    }
}

/// What the last frame of a target showed of them.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shown {
    /// How many times they changed.
    number: u64,
    boxes: Boxes,
}

impl Ui {
    /// A number that moves when a frame of `target` showed a box that takes a press elsewhere, or for the first
    /// time, or no longer: when it was moved, scrolled, cut, enabled or disabled, or when a root or a layer came
    /// over the others or left them, a prompt of the person's own included. A tooltip, which lets a press
    /// through, what only draws and what lies out of the window move nothing; nor does what changed since that
    /// frame ([`Ui::needs_frame`]).
    ///
    /// For a host that delays a press which grants something, and reads it after each frame: a press that began
    /// before what it would land on had stood is refused.
    pub fn boxes_shown(&self, target: TargetId) -> u64 {
        let frame = self.frames.iter().find(|frame| frame.target == target);
        frame.map_or(0, |frame| frame.boxes.number)
    }

    /// Gathers into `list` what the roots of `target` draw, the person's alone or the others, as
    /// `persons` says, and in `boxes` those that take a press; gives the elements that it reached.
    pub(super) fn gather(
        &self,
        target: TargetId,
        persons: bool,
        list: &mut DisplayList,
        boxes: &mut Boxes,
    ) -> usize {
        self.roots
            .iter()
            .filter(|&&root| self.root_target(root) == target && self.is_persons(root) == persons)
            .map(|&root| paint::gather(self, root, list, boxes))
            .sum()
    }

    /// Gathers into `list` what `target` draws, its person's roots left out, and notes the boxes that take a
    /// press, theirs included; gives the elements that it reached.
    pub(super) fn gather_told(&mut self, target: TargetId, list: &mut DisplayList) -> usize {
        let mut boxes = Boxes::default();
        let reached = self.gather(target, false, list, &mut boxes);
        if self.has_person_roots(target) {
            // Drawn apart, over the others.
            self.gather(target, true, &mut DisplayList::new(), &mut boxes);
        }
        self.boxes_drawn(target, boxes);
        reached
    }

    /// The frame of `target` showed `boxes`.
    fn boxes_drawn(&mut self, target: TargetId, boxes: Boxes) {
        let shown = &mut self.frame_record(target).boxes;
        if shown.boxes != boxes {
            *shown = Shown {
                number: shown.number + 1,
                boxes,
            };
        }
    }

    /// Adds to `boxes` the box of `id`, drawn now, if it takes a press or is a root that does.
    pub(crate) fn tell_box_shown(&self, id: ElementId, boxes: &mut Boxes) {
        let Some(node) = self.node(id) else {
            return;
        };
        let kind = &node.element.kind;
        let (takes, modal) = match &node.root {
            Some(root) => (!self.passed_through(id), root.modal),
            // One disabled answers nothing, but keeps the press from what it covers.
            None => (
                kind.takes_pointer() || matches!(kind, Kind::Surface { .. }),
                false,
            ),
        };
        if !takes {
            return;
        }
        // The part of it in the window: nobody presses what lies past its edges.
        let [width, height] = self
            .laid_out_size(node.drawn_on)
            .pixels()
            .map(|side| side as f32);
        let window = Rect::new(0.0, 0.0, width, height);
        let shown = intersect(Some(window), intersect(node.clip, node.rect));
        // One that is modal takes every press on its target, wherever its box lies.
        if modal || (shown.width > 0.0 && shown.height > 0.0) {
            boxes.tell(id, node.rect, shown);
            boxes.add(u32::from(node.state.shows_disabled()));
            if let Some(handle) = self.split_handle(id) {
                boxes.tell(id, handle, shown);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::host::{TargetId, TargetSize};
    use crate::text::Fonts;
    use crate::tree::{Element, RootSettings, Ui};

    /// The prompt that asks whether an agent may drive the program is drawn apart, and covers all the same.
    #[test]
    fn a_prompt_of_the_persons_own_is_told_as_it_comes_and_goes() {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([400, 300], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let mut last = 0;
        let mut moves = |ui: &mut Ui| {
            ui.frame(TargetId::MAIN);
            let before = std::mem::replace(&mut last, ui.boxes_shown(TargetId::MAIN));
            before != last
        };
        assert!(moves(&mut ui) && !moves(&mut ui));
        let prompt = ui.add_person_root("prompt", true, TargetId::MAIN, Element::container());
        assert!(moves(&mut ui) && !moves(&mut ui));
        ui.remove(prompt);
        assert!(moves(&mut ui) && !moves(&mut ui));
    }
}
