//! For tests, with the feature `test-input` alone: the texts that a target shows, with the elements that draw them.

use super::{ElementId, Kind, Ui};
use crate::Rect;
use crate::display::{Primitive, TextPrimitive};
use crate::host::TargetId;
use crate::layout::intersect;
use crate::style::Display;

/// A text that an element draws ([`Ui::texts_drawn`]), in pixels of the screen.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TextDrawn {
    /// The element that draws it.
    pub element: ElementId,
    /// The text, where it is drawn.
    pub text: TextPrimitive,
    /// The rectangle that its own element cuts it to, where it does.
    pub cut_to: Option<Rect>,
    /// The part of its element's box that lies in each of those that hold it, and in the window: where it may be
    /// read whole. Past a box that scrolls, which brings into view what lies out of it, none counts.
    pub room: Rect,
}

impl Ui {
    /// The texts that `target` shows after its last [`Ui::frame`], those of its layers too, and those that a box that
    /// scrolls keeps out of sight.
    pub fn texts_drawn(&self, target: TargetId) -> Vec<TextDrawn> {
        let [width, height] = self.laid_out_size(target).pixels().map(|side| side as f32);
        let window = Some(Rect::new(0.0, 0.0, width, height));
        let mut texts = Vec::new();
        for root in self.roots_on(target) {
            let mut stack = vec![(root, window)];
            while let Some((element, around)) = stack.pop() {
                let Some(node) = self.node(element) else {
                    continue;
                };
                if node.style.layout.display == Display::None {
                    continue;
                }
                let room = intersect(around, node.rect);
                for (primitive, cut_to) in node.drawn() {
                    if let Primitive::Text(text) = primitive.into_owned() {
                        texts.push(TextDrawn {
                            element,
                            text,
                            cut_to,
                            room,
                        });
                    }
                }
                let scrolls = matches!(node.element.kind, Kind::Scroll | Kind::List { .. });
                let around = (!scrolls).then_some(room);
                stack.extend(node.children.iter().rev().map(|&child| (child, around)));
            }
        }
        texts
    }
}
