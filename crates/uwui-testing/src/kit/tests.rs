//! The kit on widgets that keep what it asks, and on some that do not.

use std::panic::catch_unwind;

use uwui::action::{ActionKind, FieldValue};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, Handled, InputCx, KindSpec, Lent, MeaningCx,
    MountCx, Refused,
};
use uwui::color::Color;
use uwui::input::{Key, NamedKey};
use uwui::style::Dimension;
use uwui::tasks;
use uwui::text::Fonts;
use uwui::theme::{StyleSheet, Theme};
use uwui::tree::{Element, Role, Ui, ValueRange};

use super::{Kit, Tried, Way};

fn interface() -> Ui {
    let mut fonts = Fonts::new();
    let font = include_bytes!("../../../uwui/tests/look/Geist.ttf");
    fonts.register(font).expect("a font that reads");
    let mut ui = Ui::new(fonts);
    let sheet = include_str!("../../../uwui/tests/look/tests.style.kdl");
    let base = include_str!("../../../uwui/tests/look/base.theme.kdl");
    let dark = include_str!("../../../uwui/tests/look/dark.theme.kdl");
    ui.declare_kinds(uwui_components::KINDS)
        .expect("declared once");
    ui.set_style(
        &[StyleSheet::from_text("tests.style", sheet)],
        &[("base", base), ("dark", dark)].map(|(name, text)| Theme::from_text(name, text)),
    )
    .expect("the look of uwui's tests reads");
    ui
}

/// What each way that tells something tells.
fn told(tried: &[Tried]) -> Vec<String> {
    let told = tried.iter().filter(|each| !each.told.is_empty());
    told.map(|Tried { way, told }| {
        let told = told.iter().map(|action| match &action.kind {
            ActionKind::Changed(FieldValue::Number(value)) => format!("{value}"),
            ActionKind::Committed(FieldValue::Number(value)) => format!("{value}!"),
            ActionKind::Changed(FieldValue::Checked(checked)) => format!("{checked}"),
            ActionKind::Committed(FieldValue::Checked(checked)) => format!("{checked}!"),
            kind => format!("{kind:?}"),
        });
        format!("{way:?}: {}", told.collect::<Vec<_>>().join(" "))
    })
    .collect()
}

fn sized(element: Element) -> Element {
    element.style(|s| {
        s.width(Dimension::Pixels(100.0))
            .height(Dimension::Pixels(20.0))
            .shrink(0.0)
    })
}

/// A handle turned by the pointer, by the arrows and by a value given, 0 to 100.
#[derive(Clone, Debug, PartialEq)]
struct Knob {
    /// What is wrong with it.
    fault: Fault,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    None,
    /// What it holds panics as its interface goes.
    PanicsAsItGoes,
    /// It panics by itself on a key.
    PanicsOnAKey,
}

struct Turned {
    value: f64,
    from: Option<f64>,
    unsettled: bool,
    _wire: Option<Wire>,
}

/// A connection that tells its end by a task, which no interface runs once its own goes.
struct Wire;

impl Drop for Wire {
    fn drop(&mut self) {
        tasks::spawn(async {});
    }
}

static KNOB: KindSpec = KindSpec::new("kit.knob").focus().sets_value();

impl Behaviour for Knob {
    type State = Turned;
    const KIND: &'static KindSpec = &KNOB;

    fn mount(&self, _: &mut MountCx<'_>) -> Turned {
        Turned {
            value: 50.0,
            from: None,
            unsettled: false,
            _wire: (self.fault == Fault::PanicsAsItGoes).then_some(Wire),
        }
    }

    fn draw(&self, state: &Turned, cx: &mut DrawCx<'_>) {
        let mut mark = cx.content();
        mark.width *= state.value as f32 / 100.0;
        cx.fill(mark, 0.0, Color::WHITE);
    }

    fn meaning(&self, state: &Turned, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.name("Knob");
        cx.value(state.value.to_string());
        cx.range(ValueRange::new(0.0, 100.0, 1.0));
    }

    fn input(
        &self,
        state: &mut Lent<'_, Turned>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match *event {
            Event::Key(key) => {
                assert!(self.fault != Fault::PanicsOnAKey, "a key too many");
                let by = match key.logical {
                    Key::Named(NamedKey::ArrowUp) => 1.0,
                    Key::Named(NamedKey::ArrowDown) => -2.0,
                    _ => return Handled::No,
                };
                state.value += by;
                cx.changed(FieldValue::Number(state.value));
                cx.committed(FieldValue::Number(state.value));
            }
            Event::Pressed { .. } => state.from = Some(state.value),
            Event::Dragged { moved, .. } => {
                let from = state.from.expect("pressed before it is dragged");
                state.value = (from + f64::from(moved[0])).clamp(0.0, 100.0);
                state.unsettled = true;
                cx.changed(FieldValue::Number(state.value));
            }
            Event::Released { .. } => {
                state.from = None;
                state.unsettled = false;
                cx.committed(FieldValue::Number(state.value));
            }
            Event::PressLost => {
                state.value = state.from.take().expect("pressed before it is lost");
                state.unsettled = false;
                cx.changed(FieldValue::Number(state.value));
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    fn act(
        &self,
        state: &mut Lent<'_, Turned>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let Act::SetValue(text) = act else {
            return Err(Refused::Unknown);
        };
        let value: f64 = text.parse().map_err(|_| Refused::Value)?;
        state.value = value.clamp(0.0, 100.0);
        cx.changed(FieldValue::Number(state.value));
        cx.committed(FieldValue::Number(state.value));
        Ok(())
    }

    fn unmount(&self, state: &mut Lent<'_, Turned>, cx: &mut ActCx<'_>) {
        if state.unsettled {
            cx.committed(FieldValue::Number(state.value));
        }
    }
}

fn knob(fault: Fault) -> Element {
    sized(Element::behaviour(Knob { fault }, |values| values))
}

/// What the kit says of a knob with `fault`.
fn refusal(fault: Fault) -> String {
    let tried = catch_unwind(|| Kit::new(interface, || knob(fault)).value("70").run());
    let what = tried.expect_err("the kit refuses it");
    let text = what.downcast_ref::<&str>().map(ToString::to_string);
    text.or(what.downcast_ref::<String>().cloned())
        .expect("a message")
}

#[test]
fn a_widget_written_outside_uwui_keeps_an_agent_out_by_each_way() {
    let tried = Kit::new(interface, || knob(Fault::None)).value("70").run();
    assert_eq!(tried.len(), Way::ALL.len());
    assert_eq!(
        told(&tried),
        [
            "Click: 50!",
            "Tap: 50!",
            "Drag: 51 59 50 50!",
            "DragAway: 51 59 0 0!",
            "PressLost: 50",
            "Enter: Intent(Accept)",
            "Space: Intent(Accept)",
            "Arrows: 51 51! 49 49!",
            "Escape: Intent(Cancel)",
            "ReaderValue: 70 70!",
            "AgentValue: 70 70!",
            "AgentAccept: Intent(Accept)",
        ]
    );
}

#[test]
fn a_component_of_uwui_s_keeps_it_too() {
    let check_box = || sized(uwui_components::check_box("Loop", false));
    let tried = Kit::new(interface, check_box).run();
    assert_eq!(
        told(&tried),
        [
            "Click: true true!",
            "Tap: true true!",
            "Drag: true true!",
            "Enter: true true!",
            "Space: true true!",
            "Escape: Intent(Cancel)",
            "ReaderPress: true true!",
            "AgentPress: true true!",
            "AgentAccept: true true!",
        ]
    );
}

#[test]
fn a_kind_of_the_core_keeps_it_too() {
    let button = || sized(Element::button("Save"));
    let tried = Kit::new(interface, button).run();
    assert_eq!(
        told(&tried),
        [
            "Click: Press",
            "Tap: Press",
            "Drag: Press",
            "Enter: Press",
            "Space: Press",
            "Escape: Intent(Cancel)",
            "ReaderPress: Press",
            "AgentPress: Press",
            "AgentAccept: Press",
        ]
    );
}

#[test]
fn a_widget_whose_state_panics_as_it_goes_is_told() {
    let why = refusal(Fault::PanicsAsItGoes);
    assert!(
        why.contains("after a panic in `draw`, 1 of the things that it holds panic too"),
        "{why}"
    );
    assert!(why.contains("\n  fix: "), "{why}");
}

#[test]
fn a_widget_that_panics_by_itself_ends_its_test_with_its_own_words() {
    assert_eq!(refusal(Fault::PanicsOnAKey), "a key too many");
}
