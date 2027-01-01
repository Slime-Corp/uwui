//! A crate of widgets as anybody writes one: a fader, with the shape of a slider, and a chooser, with that of a
//! list to choose from, whose options are widgets of their own. It knows no look.

use uwui::Rect;
use uwui::action::{ActionKind, FieldValue};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LayOut, Lent,
    MeaningCx, MeasureCx, Measured, MountCx, PartSpec, Refused, Room, StyleLeaf, World,
};
use uwui::input::{Key, NamedKey};
use uwui::signals::Signal;
use uwui::style::{FlexDirection, PaintStyle};
use uwui::text::{TextBounds, literal};
use uwui::theme::{ACCENT, BUTTON_FACE, CANVAS_TEXT};
use uwui::tree::{Children, Element, Role, ValueRange};

pub static FADER: KindSpec = KindSpec::new("mixer.fader")
    .sets_value()
    .states(&["held"])
    .parts(&[
        PartSpec::new("rail"),
        PartSpec::new("filled"),
        PartSpec::new("knob").sized(),
    ])
    .reads(&[
        StyleLeaf::color("control.track", BUTTON_FACE),
        StyleLeaf::color("control.fill", ACCENT),
        StyleLeaf::color("control.mark", CANVAS_TEXT),
    ]);

pub static CHOOSER: KindSpec = KindSpec::new("mixer.chooser")
    .press()
    .states(&["open"])
    .slots(&["chosen", "options"])
    .parts(&[PartSpec::new("chevron")])
    .reads(&[StyleLeaf::color("control.mark", CANVAS_TEXT)]);

pub static OPTION: KindSpec = KindSpec::new("mixer.option")
    .press()
    .parts(&[
        PartSpec::new("ground"),
        PartSpec::new("mark"),
        PartSpec::new("label").reads(&["text"]),
    ])
    .reads(&[
        StyleLeaf::color("text", CANVAS_TEXT),
        StyleLeaf::color("control.track", BUTTON_FACE),
        StyleLeaf::color("control.mark", ACCENT),
    ]);

pub const KINDS: &[&KindSpec] = &[&FADER, &CHOOSER, &OPTION];

/// A value from 0 to 1, that the person drags.
#[derive(Clone, Debug, PartialEq)]
struct Fader {
    value: f64,
}

pub struct Moved {
    given: f64,
    value: f64,
    /// Where it was as the person took it.
    from: Option<f64>,
}

pub fn fader(value: f64) -> Element {
    Element::behaviour(Fader { value }, |values| values)
}

impl Fader {
    /// The width and height of its knob, in pixels of the screen.
    fn knob(cx: &mut impl World) -> [f32; 2] {
        let scale = cx.scale();
        cx.part_size("knob", [12.0, 12.0]).map(|side| side * scale)
    }

    /// The value where the pointer is.
    fn at(x: f32, cx: &mut InputCx<'_>) -> f64 {
        let ([knob, _], content, rtl) = (Self::knob(cx), cx.content(), cx.right_to_left());
        let share = (x - content.x - knob / 2.0) / (content.width - knob).max(1.0);
        let share = f64::from(share.clamp(0.0, 1.0));
        if rtl { 1.0 - share } else { share }
    }
}

impl Behaviour for Fader {
    type State = Moved;
    const KIND: &'static KindSpec = &FADER;

    fn mount(&self, _: &mut MountCx<'_>) -> Moved {
        Moved {
            given: self.value,
            value: self.value,
            from: None,
        }
    }

    fn given(&self, state: &mut Lent<'_, Moved>, _: &mut GivenCx<'_>) {
        if state.given != self.value {
            (state.given, state.value) = (self.value, self.value);
        }
    }

    fn measure(&self, _: &Moved, _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let ([_, height], scale) = (Self::knob(cx), cx.scale());
        Measured::new([120.0 * scale, height])
    }

    fn draw(&self, state: &Moved, cx: &mut DrawCx<'_>) {
        let (content, control, scale) = (cx.content(), cx.control(), cx.scale());
        let [width, height] = Self::knob(cx);
        let (middle, rail) = (content.y + content.height / 2.0, 4.0 * scale);
        let share = state.value as f32;
        let share = if cx.right_to_left() {
            1.0 - share
        } else {
            share
        };
        let x = content.x + (content.width - width) * share;
        let along = Rect::new(content.x, middle - rail / 2.0, content.width, rail);
        let round = |color| PaintStyle::filled(color).rounded(2.0);
        cx.part("rail", along, round(control.track), |_| {});
        let knob_at = x + width / 2.0;
        let filled = if cx.right_to_left() {
            Rect::new(knob_at, along.y, content.x + content.width - knob_at, rail)
        } else {
            Rect::new(content.x, along.y, knob_at - content.x, rail)
        };
        cx.part("filled", filled, round(control.fill), |_| {});
        let knob = Rect::new(x, middle - height / 2.0, width, height);
        let rest = PaintStyle::filled(control.mark).rounded(height / scale / 2.0);
        cx.part("knob", knob, rest, |_| {});
    }

    fn meaning(&self, state: &Moved, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.name(&literal("Volume"));
        cx.value(&literal(format!("{:.2}", state.value)));
        cx.number(state.value);
        cx.range(ValueRange::new(0.0, 1.0, 0.1));
    }

    fn input(
        &self,
        state: &mut Lent<'_, Moved>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match *event {
            Event::Pressed { at, .. } => {
                state.from = Some(state.value);
                state.value = Self::at(at[0], cx);
                cx.set_state("held", true);
                cx.changed(FieldValue::Number(state.value));
            }
            Event::Dragged { at, .. } => {
                state.value = Self::at(at[0], cx);
                cx.changed(FieldValue::Number(state.value));
            }
            Event::Released { .. } => {
                state.from = None;
                cx.set_state("held", false);
                cx.committed(FieldValue::Number(state.value));
            }
            Event::PressLost => {
                if let Some(from) = state.from.take() {
                    state.value = from;
                    cx.changed(FieldValue::Number(from));
                }
                cx.set_state("held", false);
            }
            Event::Key(key) => {
                let by = match key.logical {
                    Key::Named(NamedKey::ArrowUp) => 0.1,
                    Key::Named(NamedKey::ArrowDown) => -0.1,
                    _ => return Handled::No,
                };
                state.value = (state.value + by).clamp(0.0, 1.0);
                cx.changed(FieldValue::Number(state.value));
                cx.committed(FieldValue::Number(state.value));
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    fn act(
        &self,
        state: &mut Lent<'_, Moved>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let Act::SetValue(text) = act else {
            return Err(Refused::Unknown);
        };
        let value = cx.locale().read_number(text).ok_or(Refused::Value)?;
        if !(0.0..=1.0).contains(&value) {
            return Err(Refused::Value);
        }
        state.value = value;
        cx.changed(FieldValue::Number(value));
        cx.committed(FieldValue::Number(value));
        Ok(())
    }

    fn unmount(&self, state: &mut Lent<'_, Moved>, cx: &mut ActCx<'_>) {
        if state.from.is_some() {
            cx.committed(FieldValue::Number(state.value));
        }
    }
}

/// What opens the options: the one chosen, which the program puts in its slot, and a chevron beside.
#[derive(Clone, Debug, PartialEq)]
struct Chooser;

/// A chooser among `names`, whose place `chosen` holds, put under `key`.
pub fn chooser(
    children: &mut Children<'_>,
    key: &str,
    names: &'static [&str],
    chosen: Signal<usize>,
) {
    let open = children.once("open", || Signal::new(false));
    let toggles = head().on_action(move |_, action| {
        if let ActionKind::Changed(FieldValue::Checked(opens)) = action.kind {
            open.set(opens);
        }
    });
    children.live(key, toggles, move |children| {
        children.add("chosen", Element::label(names[chosen.get()]), |_| {});
        if !open.get() {
            return;
        }
        let column = Element::container().style(|s| s.direction(FlexDirection::Column));
        children.add("options", column, |children| {
            for (place, name) in names.iter().enumerate() {
                let choice = option(name, chosen.get() == place).on_action(move |_, action| {
                    if let ActionKind::Committed(_) = action.kind {
                        chosen.set(place);
                    }
                });
                children.add(*name, choice, |_| {});
            }
        });
    });
}

/// What the person presses to open it.
pub fn head() -> Element {
    Element::behaviour(Chooser, |values| values)
}

impl Behaviour for Chooser {
    type State = ();
    const KIND: &'static KindSpec = &CHOOSER;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let (content, mark, scale) = (cx.content(), cx.control().mark, cx.scale());
        let size = 6.0 * scale;
        let middle = cx.slot("chosen").map_or(content.height / 2.0, |chosen| {
            chosen.y + chosen.height / 2.0
        });
        let x = if cx.right_to_left() {
            content.x
        } else {
            content.x + content.width - size
        };
        let chevron = Rect::new(x, middle - size / 2.0, size, size);
        cx.part("chevron", chevron, PaintStyle::filled(mark), |_| {});
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name(&literal("Color"));
    }

    fn act(&self, _: &mut Lent<'_, ()>, act: &Act<'_>, cx: &mut ActCx<'_>) -> Result<(), Refused> {
        if *act != Act::Press {
            return Err(Refused::Unknown);
        }
        let opens = !cx.state("open");
        cx.set_state("open", opens);
        cx.changed(FieldValue::Checked(opens));
        Ok(())
    }
}

/// One of a chooser's options.
#[derive(Clone, Debug, PartialEq)]
struct Choice {
    name: String,
    chosen: bool,
}

pub fn option(name: &str, chosen: bool) -> Element {
    let name = name.to_owned();
    Element::behaviour(Choice { name, chosen }, |values| values)
}

impl Behaviour for Choice {
    type State = ();
    const KIND: &'static KindSpec = &OPTION;

    fn mount(&self, cx: &mut MountCx<'_>) {
        cx.set_checked(self.chosen);
    }

    fn given(&self, _: &mut Lent<'_, ()>, cx: &mut GivenCx<'_>) {
        cx.set_checked(self.chosen);
    }

    fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let (scale, bounds) = (cx.scale(), TextBounds::default());
        let name = cx.within_part("label", |cx| {
            cx.lay_out_own(&literal(self.name.clone()), bounds)
        });
        Measured::new([name.width().ceil() + 16.0 * scale, name.height().ceil()])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let (content, control, scale) = (cx.content(), cx.control(), cx.scale());
        cx.part("ground", content, PaintStyle::filled(control.track), |_| {});
        let (size, rtl) = (8.0 * scale, cx.right_to_left());
        if cx.checked() {
            let x = if rtl {
                content.x + content.width - size
            } else {
                content.x
            };
            let mark = Rect::new(x, content.y + (content.height - size) / 2.0, size, size);
            cx.part("mark", mark, PaintStyle::filled(control.mark), |_| {});
        }
        let bounds = TextBounds::default();
        let name = cx.within_part("label", |cx| {
            cx.lay_out_own(&literal(self.name.clone()), bounds)
        });
        let x = if rtl {
            content.x + content.width - 2.0 * size - name.width()
        } else {
            content.x + 2.0 * size
        };
        let label = Rect::new(x, content.y, name.width(), name.height());
        cx.part("label", label, PaintStyle::default(), |cx| {
            let color = cx.text_look().color;
            cx.text([label.x, label.y], name, color);
        });
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name(&literal(self.name.clone()));
    }

    fn act(&self, _: &mut Lent<'_, ()>, act: &Act<'_>, cx: &mut ActCx<'_>) -> Result<(), Refused> {
        if *act != Act::Press {
            return Err(Refused::Unknown);
        }
        cx.committed(FieldValue::Checked(true));
        Ok(())
    }
}
