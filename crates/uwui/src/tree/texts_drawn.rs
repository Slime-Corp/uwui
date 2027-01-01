//! For tests, with the feature `test-input` alone: the texts that a target shows, with the elements that draw them.

use super::{ElementId, Kind, LayoutDirection, Ui};
use crate::Rect;
use crate::display::{Primitive, TextPrimitive};
use crate::host::TargetId;
use crate::layout::{intersect, scroll_most};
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
    /// read whole, at once or once a box that holds it scrolls as far as it does.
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
                let around = match node.element.kind {
                    Kind::Scroll | Kind::List { .. } => self.reached_by_scroll(element, root, room),
                    _ => room,
                };
                stack.extend(
                    node.children
                        .iter()
                        .rev()
                        .map(|&child| (child, Some(around))),
                );
            }
        }
        texts
    }

    /// Where the content of `id`, a box that scrolls below `root`, may lie now for a scroll to bring it into `room`,
    /// the part of the box in sight.
    fn reached_by_scroll(&self, id: ElementId, root: ElementId, room: Rect) -> Rect {
        let Some(node) = self.node(id) else {
            return room;
        };
        // No scroll shows what a box out of sight holds.
        if room.width <= 0.0 || room.height <= 0.0 {
            return room;
        }
        let scale = self.scale_of(id);
        let most = scroll_most(self, id);
        let [x, y] = node.scroll.map(|offset| (offset * scale).round());
        let settings = self.root_settings(root);
        let mirrored = settings.is_some_and(|root| root.direction == LayoutDirection::RightToLeft);
        // What lies at the left: what was scrolled past, or, laid out from right to left, what is still to come.
        let left = if mirrored { most[0] - x } else { x };
        Rect::new(
            room.x - left,
            room.y - y,
            room.width + most[0],
            room.height + most[1],
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::host::{TargetId, TargetSize};
    use crate::layout::intersect;
    use crate::style::{Dimension, FlexDirection};
    use crate::text::Fonts;
    use crate::tree::{Element, LayoutDirection, RootSettings, Ui};

    /// Four labels of 80 by 20, side by side or one above the other, in a box of 100 by 30 that scrolls, have their
    /// whole box for room however far it is scrolled, and whichever the side that they are laid out from, but the
    /// first, which starts before the box: no scroll shows that part.
    fn rooms(direction: LayoutDirection, scale: f32, down: bool) {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([600, 300], scale).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let mut settings = RootSettings::on(TargetId::MAIN);
        settings.direction = direction;
        let root = ui.add_root("main", settings, |s| s);
        let sized = |element: Element, width: f32, height: f32| {
            element.style(|s| {
                s.width(Dimension::Pixels(width))
                    .height(Dimension::Pixels(height))
                    .shrink(0.0)
            })
        };
        let (mut scroll, mut first) = (root, root);
        ui.build(root, 0, |children| {
            let along = match down {
                true => FlexDirection::Column,
                false => FlexDirection::Row,
            };
            let content = sized(Element::scroll(), 100.0, 30.0).style(|s| s.direction(along));
            scroll = children.add("scroll", content, |children| {
                let before = sized(Element::label("before"), 80.0, 20.0).style(|s| match down {
                    true => s.margin_top(-10.0),
                    false => s.margin_start(-30.0),
                });
                first = children.add("before", before, |_| {});
                for row in 0..3_u64 {
                    children.add(row, sized(Element::label("song"), 80.0, 20.0), |_| {});
                }
            });
        });
        for offset in [0.0, 24.0, 1000.0] {
            let offset = if down { [0.0, offset] } else { [offset, 0.0] };
            ui.scroll_to(scroll, offset);
            ui.frame(TargetId::MAIN);
            let texts = ui.texts_drawn(TargetId::MAIN);
            assert_eq!(texts.len(), 4);
            for text in texts {
                let rect = ui.rect(text.element).expect("laid out");
                let whole = intersect(Some(text.room), rect) == rect;
                assert_eq!(
                    whole,
                    text.element != first,
                    "{direction:?} {scale} {offset:?}: {text:?}"
                );
            }
        }
    }

    #[test]
    fn a_text_has_the_room_that_its_box_scrolls_to() {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            for scale in [1.0, 1.5] {
                rooms(direction, scale, false);
                rooms(direction, scale, true);
            }
        }
    }
}
