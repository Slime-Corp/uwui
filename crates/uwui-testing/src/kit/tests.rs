//! The kit on widgets that keep what it asks, and on some that do not.

use std::panic::catch_unwind;

use uwui::action::{ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, Handled, InputCx, KindSpec, Lent, MeaningCx,
    MountCx, Refused,
};
use uwui::color::Color;
use uwui::display::ImageKey;
use uwui::input::{Key, NamedKey};
use uwui::signals::Signal;
use uwui::style::Dimension;
use uwui::tasks;
use uwui::text::Fonts;
use uwui::theme::{StyleSheet, Theme};
use uwui::tree::{Element, ItemMark, Role, Ui, ValueRange};

use super::{AGENT, Kit, Takes, Tried, Way};

fn interface() -> Ui {
    let mut fonts = Fonts::new();
    for font in [
        include_bytes!("../../../uwui/tests/look/Geist.ttf").as_slice(),
        include_bytes!("../../../uwui/tests/look/GeistMono.ttf"),
    ] {
        fonts.register(font).expect("a font that reads");
    }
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
            "Accept: Intent(Accept)",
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
            "Accept: true true!",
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
            "Accept: Press",
            "Space: Press",
            "Escape: Intent(Cancel)",
            "ReaderPress: Press",
            "AgentPress: Press",
            "AgentAccept: Press",
        ]
    );
}

/// Each widget of the core's that a press or a key reaches.
#[test]
fn every_kind_of_the_core_that_is_acted_on_keeps_it() {
    type Made = fn() -> Element;
    let kinds: [(&str, Made); 13] = [
        ("word", || Element::text_field("abc")),
        ("word", || Element::search_field("abc")),
        ("word", || Element::secret_field("abc")),
        ("word", || Element::text_area("abc")),
        ("7", || Element::number_field(5.0, 1.0)),
        ("7", || Element::slider(5.0, 0.0, 10.0, 1.0)),
        ("1", || Element::toggle_button("Loop", false)),
        ("1", || Element::section("Sound", true)),
        ("b", || Element::choice(["a", "b"], 0)),
        ("0.7", || Element::split(true, 0.3)),
        ("#ff0000", || Element::color_well(Color::WHITE)),
        ("1", || Element::menu_item("Cut", "", ItemMark::None)),
        ("1", || Element::surface(ImageKey(7))),
    ];
    std::thread::scope(|threads| {
        for (value, made) in kinds {
            threads.spawn(move || Kit::new(interface, || sized(made())).value(value).run());
        }
    });
}

/// As a program writes one: the value that it shows lives in a signal that is made with it.
#[test]
fn a_widget_whose_function_makes_a_signal_is_tried() {
    let widget = || {
        let on = Signal::new(false);
        let button = Element::toggle_button("Loop", move || on.get());
        sized(button).on_action(move |_, action| {
            if let ActionKind::Changed(FieldValue::Checked(checked)) = action.kind {
                on.set(checked);
            }
        })
    };
    Kit::new(interface, widget).run();
}

/// How long it has stood: a task of its own moves what it shows at each frame.
#[derive(Clone, Debug, PartialEq)]
struct Elapsed;

static ELAPSED: KindSpec = KindSpec::new("kit.elapsed").press();

impl Behaviour for Elapsed {
    type State = Signal<u32>;
    const KIND: &'static KindSpec = &ELAPSED;

    fn mount(&self, _: &mut MountCx<'_>) -> Signal<u32> {
        let frames = Signal::new(0);
        tasks::spawn(async move {
            loop {
                tasks::sleep(crate::FRAME).await;
                frames.update(|frames| *frames += 1);
            }
        });
        frames
    }

    fn draw(&self, _: &Signal<u32>, _: &mut DrawCx<'_>) {}

    fn meaning(&self, frames: &Signal<u32>, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name("Stop");
        cx.value(frames.get().to_string());
    }
}

#[test]
fn a_widget_that_moves_by_itself_is_not_taken_for_one_that_answers() {
    let widget = || sized(Element::behaviour(Elapsed, |values| values));
    let tried = Kit::new(interface, widget).run();
    assert!(
        told(&tried).contains(&"Click: Press".to_owned()),
        "{tried:?}"
    );
}

/// The faults that one trial finds, each by its first line.
fn faults(trial: impl FnOnce(&Kit<'_>, &mut Vec<String>)) -> Vec<String> {
    let kit = Kit::new(interface, || knob(Fault::None)).value("70");
    let mut faults = Vec::new();
    trial(&kit, &mut faults);
    let first = |fault: String| fault.lines().next().unwrap_or_default().to_owned();
    faults.into_iter().map(first).collect()
}

/// An interface that guards nothing: what a trial would say of one that let an act through.
#[test]
fn a_guard_that_holds_nothing_back_is_told_for_each_way() {
    for way in Way::ALL {
        let told = faults(|kit, faults| {
            let free = kit.free(way, faults);
            assert_eq!(faults[..], [""; 0]);
            kit.guarded(&free, |element| element, faults);
        });
        let taken = |when: &str| {
            let fault = format!("guarded, it takes {way:?} {when}");
            told.iter().any(|told| told.starts_with(&fault))
        };
        // Those by which a knob changes or tells something.
        let answers = !matches!(
            way,
            Way::Letter | Way::FocusLost | Way::ReaderPress | Way::AgentPress | Way::AgentFocus
        );
        assert_eq!(taken("as it shows"), answers, "{way:?}: {told:#?}");
        assert_eq!(taken("later"), answers && way.is_agents(), "{told:#?}");
        let focus = told.iter().any(|told| told.contains("takes the focus"));
        assert_eq!(focus, way == Way::AgentAccept, "{told:#?}");
    }
    // One that lets nothing through once it stood either.
    let told = faults(|kit, faults| {
        let free = kit.free(Way::Click, faults);
        kit.guarded(&free, |_| sized(Element::container()), faults);
    });
    assert!(
        matches!(&told[..], [told] if told.starts_with("guarded, Click tells [] later, and [Action")),
        "{told:#?}"
    );
}

#[test]
fn a_widget_that_answers_though_it_is_disabled_is_told() {
    let told = faults(|kit, faults| {
        for way in [Way::Click, Way::Arrows, Way::ReaderValue, Way::AgentValue] {
            kit.disabled(way, |_, _| {}, faults);
        }
    });
    assert_eq!(told.len(), 4, "{told:#?}");
    assert!(
        told.iter()
            .all(|told| told.starts_with("disabled, it takes ")),
        "{told:#?}"
    );
}

#[test]
fn what_the_person_held_told_as_an_agent_s_is_told() {
    let by_the_agent: Takes = ("changed", |stage, _, by| {
        stage
            .ui
            .as_origin(by, |ui| ui.set_value(stage.widget, "70"));
    });
    let told = faults(|kit, faults| kit.taken_away(AGENT, by_the_agent, faults));
    assert!(
        matches!(&told[..], [told] if told.starts_with("changed by Agent(7) as the person holds it")),
        "{told:#?}"
    );
}

/// The program's own handler, which runs for who acts, takes the focus from the person.
#[test]
fn a_focus_taken_for_an_agent_is_told() {
    let widget = || knob(Fault::None).on_action(|ui, action| ui.set_focus(action.element));
    let kit = Kit::new(interface, widget).value("70");
    let mut faults = Vec::new();
    kit.free(Way::AgentValue, &mut faults);
    assert!(
        matches!(&faults[..], [fault] if fault.starts_with("AgentValue takes the focus")),
        "{faults:#?}"
    );
}

/// The program answers what the person did by an act of its own, on the widget itself.
#[test]
fn an_act_told_as_another_s_is_told() {
    let widget = || {
        knob(Fault::None).on_action(|ui, action| {
            let committed = matches!(action.kind, ActionKind::Committed(_));
            if committed && action.origin != Origin::Program {
                let knob = action.element.expect("the knob's");
                ui.as_origin(Origin::Program, |ui| ui.set_value(knob, "3"));
            }
        })
    };
    let kit = Kit::new(interface, widget).value("70");
    let mut faults = Vec::new();
    kit.free(Way::Click, &mut faults);
    assert!(
        matches!(&faults[..], [fault] if fault.starts_with("Click is told as the act of Program, not of Person")),
        "{faults:#?}"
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
    // As it first shows, and as it last does.
    let drawn = why.matches("after a panic in `draw`").count();
    assert_eq!(drawn, 2, "{why}");
}

#[test]
fn a_widget_that_panics_by_itself_ends_its_test_with_its_own_words() {
    assert_eq!(refusal(Fault::PanicsOnAKey), "a key too many");
}
