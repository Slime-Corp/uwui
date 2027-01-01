//! A box that is checked or not, with its label.

use std::sync::Arc;

use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, GivenCx, KindSpec, LayOut, Lent, MeaningCx, MeasureCx,
    Measured, MountCx, PartSpec, Refused, Room, StyleLeaf, World,
};
use uwui::signals::Given;
use uwui::style::PaintStyle;
use uwui::text::{Text, TextBounds, TextLayout};
use uwui::theme::{ACCENT, BUTTON_FACE, CANVAS_TEXT, HIGHLIGHT_TEXT};
use uwui::tree::{Element, Role};

/// The kind of a [check box](check_box), for a look that draws it with [pieces of its own](uwui::behaviour::Parts):
/// its parts are `box`, its square, whose size a rule may set, `tick`, the mark in it once it is checked, and
/// `label`.
pub static CHECK_BOX: KindSpec = KindSpec::new("CheckBox").press().parts(PARTS).reads(&[
    StyleLeaf::color("text", CANVAS_TEXT),
    StyleLeaf::new("control.size"),
    StyleLeaf::new("control.radius"),
    StyleLeaf::color("control.track", BUTTON_FACE),
    StyleLeaf::color("control.fill", ACCENT),
    StyleLeaf::color("control.mark", HIGHLIGHT_TEXT),
    StyleLeaf::new("icons.font"),
    StyleLeaf::new("icons.tick"),
]);

/// The square, its mark once it is checked, and the label beside.
const PARTS: &[PartSpec] = &[
    PartSpec::new("box").sized(),
    PartSpec::new("tick").reads(&["control.mark", "icons.font", "icons.tick"]),
    PartSpec::new("label").reads(&["text"]),
];

/// A check box with its label, a [message](uwui::message!) or a [literal](uwui::text::literal), checked or not, each a value or a closure that gives one, which follows the
/// [signals](uwui::signals) that it reads.
///
/// A press turns it. What the person made of it stays until the program gives another value than the one it
/// gave before; the program reads each turn as
/// [`Changed`](uwui::action::ActionKind::Changed), then
/// [`Committed`](uwui::action::ActionKind::Committed), of a
/// [`FieldValue::Checked`].
///
/// ```
/// use uwui::action::{ActionKind, FieldValue};
/// use uwui::message;
/// use uwui::signals::Signal;
/// use uwui::tree::Element;
/// use uwui_components::check_box;
///
/// fn loops(looped: Signal<bool>) -> Element {
///     check_box(message!("loop", "Loop"), move || looped.get()).on_action(move |_, action| {
///         if let ActionKind::Committed(FieldValue::Checked(on)) = action.kind {
///             looped.set(on);
///         }
///     })
/// }
/// ```
#[track_caller]
pub fn check_box<L, C>(label: impl Given<Text, L>, checked: impl Given<bool, C>) -> Element {
    let described = CheckBox {
        label: Text::default(),
        checked: false,
    };
    Element::behaviour(described, |values| {
        values
            .give(label, |described, label| described.label = label)
            .give(checked, |described, checked| described.checked = checked)
    })
}

#[derive(Clone, Debug, PartialEq)]
struct CheckBox {
    label: Text,
    checked: bool,
}

/// What the program gave last; whether it is checked is the element's.
struct State {
    given: bool,
}

impl CheckBox {
    /// Its label, its lines broken at `width` pixels of the screen, for one that has a width.
    fn layout(&self, width: Option<f32>, cx: &mut impl LayOut) -> Arc<TextLayout> {
        let scale = cx.scale();
        let bounds = width.map_or(TextBounds::default(), |width| {
            TextBounds::width(width / scale)
        });
        cx.within_part("label", |cx| cx.lay_out_own(&self.label, bounds))
    }

    /// The width and height of its square, in pixels of the screen, and the gap between it and the label.
    fn square(cx: &mut impl World) -> ([f32; 2], f32) {
        let (size, scale) = (cx.control().size, cx.scale());
        let square = cx.part_size("box", [size; 2]).map(|side| side * scale);
        (square, size * scale / 2.0)
    }
}

/// Draws the mark of a box checked, in `square`: the tick of the look's font of icons, or a smaller square for a
/// look that has none.
fn draw_tick(square: Rect, cx: &mut DrawCx<'_>) {
    let has_icon = cx.within_part("tick", |cx| {
        let icons = cx.icons();
        !icons.font.is_empty() && !icons.tick.is_empty()
    });
    let size = square.width.min(square.height);
    if has_icon {
        cx.part("tick", square, PaintStyle::default(), |cx| {
            let (tick, mark) = (cx.icons().tick.clone(), cx.control().mark);
            cx.icon(&tick, square, size * 0.8, mark);
        });
        return;
    }
    let side = size - 2.0 * size * 0.3;
    let mark = Rect::new(
        square.x + (square.width - side) / 2.0,
        square.y + (square.height - side) / 2.0,
        side,
        side,
    );
    let control = cx.within_part("tick", |cx| cx.control());
    let rest = PaintStyle::filled(control.mark).rounded(control.radius / 2.0);
    cx.part("tick", mark, rest, |_| {});
}

impl Behaviour for CheckBox {
    type State = State;

    const KIND: &'static KindSpec = &CHECK_BOX;

    fn mount(&self, cx: &mut MountCx<'_>) -> State {
        cx.set_checked(self.checked);
        State {
            given: self.checked,
        }
    }

    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        if state.given != self.checked {
            state.given = self.checked;
            cx.set_checked(self.checked);
        }
    }

    fn measure(&self, _: &State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let ([square, height], gap) = Self::square(cx);
        let beside = square + gap;
        let width = match room {
            Room::Width(width) => Some((width - beside).max(0.0)),
            Room::Least => Some(0.0),
            Room::Most => None,
        };
        let layout = self.layout(width, cx);
        Measured::new([
            layout.width().ceil() + beside,
            layout.height().ceil().max(height),
        ])
    }

    fn draw(&self, _: &State, cx: &mut DrawCx<'_>) {
        let content = cx.content();
        let control = cx.control();
        let rtl = cx.right_to_left();
        let ([size, height], gap) = Self::square(cx);
        // The box at the start of the line, the label after it.
        let start = if rtl {
            content.x + content.width - size
        } else {
            content.x
        };
        let top = content.y + (content.height - height) / 2.0;
        let square = Rect::new(start, top, size, height);
        let checked = cx.checked();
        let ground = if checked { control.fill } else { control.track };
        let rest = PaintStyle::filled(ground).rounded(control.radius);
        let draw_box = |cx: &mut DrawCx<'_>| {
            cx.part("box", square, rest, |_| {});
            if checked {
                draw_tick(square, cx);
            }
        };
        // Cut only where it has no room, but for a pixel that a layout rounds: a look may draw around it.
        if size < content.width + 1.0 && height < content.height + 1.0 {
            draw_box(cx);
        } else {
            cx.clipped(content, draw_box);
        }
        let width = (content.width - size - gap).max(0.0);
        let layout = self.layout(Some(width), cx);
        // Its letters against the side that faces the box, whatever its lines' own alignment.
        let drawn = layout.drawn_box();
        let x = if rtl {
            content.x + width - drawn.x - drawn.width
        } else {
            content.x + size + gap - drawn.x
        };
        let y = content.y + (content.height - layout.height()) / 2.0;
        let label = Rect::new(x, y, layout.width(), layout.height());
        cx.clipped(content, |cx| {
            cx.part("label", label, PaintStyle::default(), |cx| {
                let color = cx.text_look().color;
                cx.text([x, y], layout, color);
            });
        });
    }

    fn meaning(&self, _: &State, cx: &mut MeaningCx<'_>) {
        cx.role(Role::CheckBox);
        cx.name(&self.label);
    }

    fn act(
        &self,
        _: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        if *act != Act::Press {
            return Err(Refused::Unknown);
        }
        let checked = !cx.checked();
        cx.set_checked(checked);
        cx.changed(FieldValue::Checked(checked));
        cx.committed(FieldValue::Checked(checked));
        Ok(())
    }
}
