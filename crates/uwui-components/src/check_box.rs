//! A box that is checked or not, with its label.

use std::sync::Arc;

use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, GivenCx, KindSpec, LayOut, Lent, MeaningCx, MeasureCx,
    Measured, MountCx, Refused, Room, StyleLeaf, World,
};
use uwui::signals::Given;
use uwui::text::{TextBounds, TextLayout};
use uwui::theme::{ACCENT, BUTTON_FACE, CANVAS_TEXT, HIGHLIGHT_TEXT};
use uwui::tree::{Element, Role};

pub(crate) static KIND: KindSpec = KindSpec::new("CheckBox").press().reads(&[
    StyleLeaf::color("text", CANVAS_TEXT),
    StyleLeaf::new("control.size"),
    StyleLeaf::new("control.radius"),
    StyleLeaf::color("control.track", BUTTON_FACE),
    StyleLeaf::color("control.fill", ACCENT),
    StyleLeaf::color("control.mark", HIGHLIGHT_TEXT),
    StyleLeaf::new("icons.font"),
    StyleLeaf::new("icons.tick"),
]);

/// A check box with its label, checked or not, each a value or a closure that gives one, which follows the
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
/// use uwui::signals::Signal;
/// use uwui::tree::Element;
/// use uwui_components::check_box;
///
/// fn loops(looped: Signal<bool>) -> Element {
///     check_box("Loop", move || looped.get()).on_action(move |_, action| {
///         if let ActionKind::Committed(FieldValue::Checked(on)) = action.kind {
///             looped.set(on);
///         }
///     })
/// }
/// ```
#[track_caller]
pub fn check_box<L, C>(label: impl Given<String, L>, checked: impl Given<bool, C>) -> Element {
    let described = CheckBox {
        label: String::new(),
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
    label: String,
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
        cx.lay_out_own(&self.label, bounds)
    }
}

impl Behaviour for CheckBox {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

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
        let size = cx.control().size * cx.scale();
        // The box, and the gap between it and the label.
        let beside = size * 1.5;
        let width = match room {
            Room::Width(width) => Some((width - beside).max(0.0)),
            Room::Least => Some(0.0),
            Room::Most => None,
        };
        let layout = self.layout(width, cx);
        Measured::new([
            layout.width().ceil() + beside,
            layout.height().ceil().max(size),
        ])
    }

    fn draw(&self, _: &State, cx: &mut DrawCx<'_>) {
        let content = cx.content();
        cx.clipped(content, |cx| {
            let (control, scale) = (cx.control(), cx.scale());
            let rtl = cx.right_to_left();
            let size = control.size * scale;
            let gap = size / 2.0;
            // The box at the start of the line, the label after it.
            let start = if rtl {
                content.x + content.width - size
            } else {
                content.x
            };
            let square = Rect::new(start, content.y + (content.height - size) / 2.0, size, size);
            let radius = control.radius * scale;
            if cx.checked() {
                cx.fill(square, radius, control.fill);
                let tick = cx.icons().tick.clone();
                // A look without a font of icons gets a smaller square.
                if !cx.icon(&tick, square, size * 0.8, control.mark) {
                    let inset = size * 0.3;
                    let side = size - 2.0 * inset;
                    let mark = Rect::new(square.x + inset, square.y + inset, side, side);
                    cx.fill(mark, radius / 2.0, control.mark);
                }
            } else {
                cx.fill(square, radius, control.track);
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
            let color = cx.text_look().color;
            cx.text([x, y], layout, color);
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
