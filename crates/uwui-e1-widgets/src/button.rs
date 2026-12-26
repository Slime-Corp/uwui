//! A button, uwui's own written again out of it: the tree presses it, by its rules.

use std::sync::Arc;

use uwui::behaviour::{
    Behaviour, Boxed, DrawCx, KindSpec, LayOut, MeaningCx, MeasureCx, Measured, MountCx, Room,
    World,
};
use uwui::text::{TextBounds, TextLayout};
use uwui::tree::{Element, Role};

/// A button, as the program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    label: String,
}

/// A button of `label`.
pub fn button(label: impl Into<String>) -> Element {
    Element::behaviour(Button {
        label: label.into(),
    })
}

static KIND: KindSpec = KindSpec::new("e1.button").press();

impl Button {
    fn layout(&self, bounds: TextBounds, cx: &mut impl LayOut) -> Arc<TextLayout> {
        let style = cx.text_style().clone();
        cx.lay_out(&self.label, &style, bounds)
    }
}

impl Behaviour for Button {
    type State = ();

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let bounds = match room {
            Room::Width(width) => TextBounds::width(width / cx.scale()),
            Room::Least => TextBounds::width(0.0),
            Room::Most => TextBounds::default(),
        };
        let layout = self.layout(bounds, cx);
        Measured {
            size: [layout.width().ceil(), layout.height().ceil()],
            baseline: None,
        }
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let content = cx.content();
        let layout = self.layout(TextBounds::width(content.width / cx.scale()), cx);
        let y = content.y + (content.height - layout.height()) / 2.0;
        let color = cx.text_look().color;
        cx.text([content.x, y], layout, color);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name(&self.label);
    }
}
