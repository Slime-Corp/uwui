//! A check box, uwui's own written again out of it.

use std::sync::Arc;

use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, GivenCx, KindSpec, LayOut, Lent, MeaningCx, MeasureCx,
    Measured, MountCx, Refused, Room, World,
};
use uwui::text::{TextBounds, TextLayout};
use uwui::tree::{Element, Role};

/// A check box, as the program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    label: String,
    checked: bool,
}

/// A check box of `label`, checked or not: what the person made of it stays until the program gives
/// another.
pub fn check_box(label: impl Into<String>, checked: bool) -> Element {
    Element::behaviour(Check {
        label: label.into(),
        checked,
    })
}

/// What it keeps.
#[derive(Debug)]
pub struct State {
    checked: bool,
    given: bool,
}

static KIND: KindSpec = KindSpec::new("e1.check_box").press();

impl Check {
    fn layout(&self, width: Option<f32>, cx: &mut impl LayOut) -> Arc<TextLayout> {
        let (style, scale) = (cx.text_style().clone(), cx.scale());
        let bounds = width.map_or(TextBounds::default(), |width| {
            TextBounds::width(width / scale)
        });
        cx.lay_out(&self.label, &style, bounds)
    }
}

impl Behaviour for Check {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, cx: &mut MountCx<'_>) -> State {
        cx.checked(self.checked);
        State {
            checked: self.checked,
            given: self.checked,
        }
    }

    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        if state.given != self.checked {
            state.given = self.checked;
            state.checked = self.checked;
            cx.checked(self.checked);
        }
    }

    fn measure(&self, _: &State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let size = cx.control().size * cx.scale();
        let beside = size * 1.5;
        let width = match room {
            Room::Width(width) => Some((width - beside).max(0.0)),
            Room::Least => Some(0.0),
            Room::Most => None,
        };
        let layout = self.layout(width, cx);
        Measured {
            size: [
                layout.width().ceil() + beside,
                layout.height().ceil().max(size),
            ],
            baseline: None,
        }
    }

    fn draw(&self, state: &State, cx: &mut DrawCx<'_>) {
        let content = cx.content();
        cx.clipped(content, |cx| {
            let (control, scale) = (cx.control(), cx.scale());
            let rtl = cx.right_to_left();
            let (size, tick) = (control.size * scale, cx.icons().tick.clone());
            let gap = size / 2.0;
            let x = if rtl {
                content.x + content.width - size
            } else {
                content.x
            };
            let boxed = Rect::new(x, content.y + (content.height - size) / 2.0, size, size);
            let radius = control.radius * scale;
            let fill = if state.checked {
                control.fill
            } else {
                control.track
            };
            cx.fill(boxed, radius, fill);
            if state.checked && !cx.icon(&tick, boxed, size * 0.8, control.mark) {
                let inset = size * 0.3;
                let side = size - 2.0 * inset;
                let mark = Rect::new(boxed.x + inset, boxed.y + inset, side, side);
                cx.fill(mark, radius / 2.0, control.mark);
            }
            let width = (content.width - size - gap).max(0.0);
            let layout = self.layout(Some(width), cx);
            let area = if rtl {
                content.x
            } else {
                content.x + size + gap
            };
            let origin = [
                beside(rtl, &layout, area, width),
                content.y + (content.height - layout.height()) / 2.0,
            ];
            let color = cx.text_look().color;
            cx.text(origin, layout, color);
        });
    }

    fn meaning(&self, _: &State, cx: &mut MeaningCx<'_>) {
        cx.role(Role::CheckBox);
        cx.name(&self.label);
    }

    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        if !matches!(act, Act::Press { .. }) {
            return Err(Refused::Unknown);
        }
        state.checked = !state.checked;
        cx.checked(state.checked);
        cx.changed(FieldValue::Checked(state.checked));
        cx.committed(FieldValue::Checked(state.checked));
        Ok(())
    }
}

/// The x of `layout`'s origin in the `width` pixels from `area`, its letters against the side that
/// faces a mark.
pub(crate) fn beside(rtl: bool, layout: &TextLayout, area: f32, width: f32) -> f32 {
    let drawn = layout.drawn_box();
    if rtl {
        area + width - drawn.x - drawn.width
    } else {
        area - drawn.x
    }
}
