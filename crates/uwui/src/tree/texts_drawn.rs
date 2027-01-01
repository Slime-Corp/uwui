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
    use crate::style::Dimension;
    use crate::text::Fonts;
    use crate::tree::{Element, LayoutDirection, RootSettings, Ui};

    /// Three labels side by side in a box of 100 by 20 that scrolls, each 80 wide, have their whole box for room
    /// however far it is scrolled, and whichever the side that they are laid out from; one that stands 30 before the
    /// first has a part of its own that no scroll shows.
    #[test]
    fn a_text_has_the_room_that_its_box_scrolls_to() {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            for scale in [1.0, 1.5] {
                let mut ui = Ui::new(Fonts::new());
                let size = TargetSize::new([600, 300], scale).expect("a size");
                ui.set_target_size(TargetId::MAIN, size);
                let mut settings = RootSettings::on(TargetId::MAIN);
                settings.direction = direction;
                let root = ui.add_root("main", settings, |s| s);
                let sized = |element: Element, width: f32| {
                    element.style(|s| {
                        s.width(Dimension::Pixels(width))
                            .height(Dimension::Pixels(20.0))
                            .shrink(0.0)
                    })
                };
                let (mut scroll, mut first) = (root, root);
                ui.build(root, 0, |children| {
                    scroll = children.add("scroll", sized(Element::scroll(), 100.0), |children| {
                        first = children.add(
                            "before",
                            sized(Element::label("before"), 80.0).style(|s| s.margin_start(-30.0)),
                            |_| {},
                        );
                        for row in 0..3_u64 {
                            children.add(row, sized(Element::label("song"), 80.0), |_| {});
                        }
                    });
                });
                for offset in [0.0, 70.0, 1000.0] {
                    ui.scroll_to(scroll, [offset, 0.0]);
                    ui.frame(TargetId::MAIN);
                    let texts = ui.texts_drawn(TargetId::MAIN);
                    assert_eq!(texts.len(), 4);
                    for text in texts {
                        let rect = ui.rect(text.element).expect("laid out");
                        let whole = intersect(Some(text.room), rect) == rect;
                        assert_eq!(
                            whole,
                            text.element != first,
                            "{direction:?} {scale} {offset}: {text:?}"
                        );
                    }
                }
            }
        }
    }
}
