//! The kit on widgets that keep what it asks, and on some that do not.

use std::cell::Cell;
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use uwui::action::{ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, Handled, InputCx, KindSpec, LayOut, Lent,
    MeaningCx, MeasureCx, Measured, MountCx, Refused, Room, World,
};
use uwui::color::Color;
use uwui::display::ImageKey;
use uwui::input::{Key, NamedKey};
use uwui::message;
use uwui::signals::Signal;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tasks;
use uwui::text::{Fonts, Locale, Text, TextBounds, literal};
use uwui::theme::{StyleSheet, Theme};
use uwui::tree::{Along, Children, Element, ItemMark, Layer, Place, Role, Side, Ui, ValueRange};

use super::{Holds, Kit, Tried, Way};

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
        cx.name(&literal("Knob"));
        cx.number(state.value);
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
        let value = cx.locale().read_number(text).ok_or(Refused::Value)?;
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
    let check_box = || sized(uwui_components::check_box(literal("Loop"), false));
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

/// The faults that the kit finds in `widget` on interfaces that hold it as `holds` says, each by its first line.
fn faults(holds: Holds, widget: impl Fn() -> Element) -> Vec<String> {
    let mut kit = Kit::new(interface, widget).value("70");
    kit.holds = holds;
    let first = |fault: String| fault.lines().next().unwrap_or_default().to_owned();
    kit.tried().1.into_iter().map(first).collect()
}

/// The ways that the faults tell which start by `start` and hold `then`, each told once.
fn ways(faults: &[String], start: &str, then: &str) -> Vec<Way> {
    let named: Vec<&str> = faults
        .iter()
        .filter(|fault| fault.contains(then))
        .filter_map(|fault| fault.strip_prefix(start))
        .filter_map(|rest| rest.split(|c: char| !c.is_alphanumeric()).next())
        .collect();
    let told = |way: &Way| named.contains(&format!("{way:?}").as_str());
    Way::ALL.into_iter().filter(told).collect()
}

/// Those by which a knob changes or tells something.
fn answered() -> Vec<Way> {
    let nothing = [
        Way::Letter,
        Way::FocusLost,
        Way::ReaderPress,
        Way::AgentPress,
        Way::AgentFocus,
    ];
    let answers = Way::ALL.into_iter().filter(|way| !nothing.contains(way));
    answers.collect()
}

#[test]
fn an_interface_whose_guard_holds_nothing_is_refused_for_each_way() {
    let mut holds = Holds::ALL;
    holds.guard = |element| element;
    let told = faults(holds, || knob(Fault::None));
    let taken = "guarded, it takes ";
    assert_eq!(ways(&told, taken, "as it shows"), answered(), "{told:#?}");
    let agents: Vec<Way> = answered()
        .into_iter()
        .filter(|way| way.is_agents())
        .collect();
    assert_eq!(ways(&told, taken, " later:"), agents, "{told:#?}");
    let focus = ways(&told, "guarded, ", "takes the focus");
    assert_eq!(focus, [Way::AgentAccept], "{told:#?}");
}

#[test]
fn an_interface_whose_guard_lets_nothing_through_ever_is_refused() {
    let mut holds = Holds::ALL;
    holds.guard = |_| sized(Element::container());
    let told = faults(holds, || knob(Fault::None));
    let own: Vec<Way> = answered()
        .into_iter()
        .filter(|way| !way.is_agents())
        .collect();
    assert_eq!(
        ways(&told, "guarded, ", "tells [] later, and"),
        own,
        "{told:#?}"
    );
}

#[test]
fn an_interface_that_disables_nothing_is_refused_for_each_way() {
    let mut holds = Holds::ALL;
    holds.disable = |_, _| {};
    let told = faults(holds, || knob(Fault::None));
    assert_eq!(
        ways(&told, "disabled, it takes ", ""),
        answered(),
        "{told:#?}"
    );
}

#[test]
fn what_the_person_held_told_as_an_agent_s_is_refused() {
    let mut holds = Holds::ALL;
    holds.take[2] = ("changed", |stage, _, by| {
        let widget = stage.widget;
        stage.ui.as_origin(by, |ui| ui.set_value(widget, "70"));
    });
    let told = faults(holds, || knob(Fault::None));
    let by = |who: &str| {
        let start = format!("changed by {who} as the person holds it");
        told.iter().any(|told| told.starts_with(&start))
    };
    assert!(by("Program") && by("Agent(7)"), "{told:#?}");
}

/// A widget that a press stops, without a word to the program, and that says more than what is done to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Watch {
    /// It counts the time by this much, until it is stopped.
    ticks: Option<Duration>,
    /// Each one made bears a number of its own.
    numbered: bool,
    /// It shows its value otherwise while it holds the focus, and once it lost it.
    by_focus: bool,
    /// A press has it tell its number.
    tells: bool,
}

struct Watched {
    number: u32,
    ticks: Signal<u32>,
    stopped: Signal<bool>,
    left: bool,
}

static WATCH: KindSpec = KindSpec::new("kit.watch").press();

impl Behaviour for Watch {
    type State = Watched;
    const KIND: &'static KindSpec = &WATCH;

    fn mount(&self, _: &mut MountCx<'_>) -> Watched {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let (ticks, stopped) = (Signal::new(0), Signal::new(false));
        if let Some(every) = self.ticks {
            tasks::spawn(async move {
                loop {
                    tasks::sleep(every).await;
                    if !stopped.get_untracked() {
                        ticks.update(|ticks| *ticks += 1);
                    }
                }
            });
        }
        Watched {
            number: MADE.fetch_add(1, Ordering::Relaxed),
            ticks,
            stopped,
            left: false,
        }
    }

    fn draw(&self, _: &Watched, _: &mut DrawCx<'_>) {}

    fn meaning(&self, state: &Watched, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        let number = if self.numbered { state.number } else { 0 };
        cx.name(&literal(format!("Watch {number}")));
        let focus = [cx.focused(), state.left].map(|it| self.by_focus && it);
        // One that ticks says that it stopped by standing still.
        let stopped = self.ticks.is_none() && state.stopped.get();
        cx.value(&literal(format!(
            "{} {stopped} {focus:?}",
            state.ticks.get()
        )));
    }

    fn input(
        &self,
        state: &mut Lent<'_, Watched>,
        event: &Event<'_>,
        _: &mut InputCx<'_>,
    ) -> Handled {
        if self.by_focus && matches!(event, Event::FocusLost) {
            state.left = true;
        }
        Handled::No
    }

    fn act(
        &self,
        state: &mut Lent<'_, Watched>,
        _: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        if self.tells {
            cx.committed(FieldValue::Number(f64::from(state.number)));
        }
        state.stopped.set(true);
        Ok(())
    }
}

#[test]
fn what_a_widget_shows_otherwise_than_for_an_act_is_not_taken_for_one() {
    let still = Watch::default();
    let watches = [
        still,
        Watch {
            ticks: Some(crate::FRAME),
            ..still
        },
        Watch {
            ticks: Some(Duration::from_secs(1)),
            ..still
        },
        Watch {
            tells: true,
            ..still
        },
        Watch {
            numbered: true,
            ..still
        },
        Watch {
            by_focus: true,
            ..still
        },
    ];
    for watch in watches {
        let made = || sized(Element::behaviour(watch, |values| values));
        assert_eq!(faults(Holds::ALL, made), [""; 0], "{watch:?}");
        // The act itself is seen in each, where nothing holds it back.
        let mut holds = Holds::ALL;
        holds.disable = |_, _| {};
        let told = faults(holds, made);
        let pressed = ways(&told, "disabled, it takes ", "it tells [");
        for way in [Way::Click, Way::Enter, Way::ReaderPress, Way::AgentPress] {
            assert!(pressed.contains(&way), "{watch:?}, {way:?}: {told:#?}");
        }
    }
    // Both at once: nothing tells what it does by itself from what is done to it, and it is let be.
    let both = Watch {
        ticks: Some(crate::FRAME),
        numbered: true,
        ..still
    };
    let made = || sized(Element::behaviour(both, |values| values));
    assert_eq!(faults(Holds::ALL, made), [""; 0]);
}

/// It tells nothing as it opens.
#[test]
fn a_list_to_choose_from_that_an_agent_opens_is_seen() {
    let choice = || sized(Element::choice(["a", "b"], 0));
    let mut holds = Holds::ALL;
    holds.guard = |element| element;
    let told = faults(holds, choice);
    let opened = ways(&told, "guarded, it takes ", "later: it tells []");
    assert!(opened.contains(&Way::AgentPress), "{told:#?}");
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

/// The faults of the texts of `widget`, whose literals are `literals`, each by its first line.
fn texts_faults(literals: &[&str], widget: fn() -> Element) -> Vec<String> {
    let kit = Kit::new(interface, widget).literals(literals);
    let first = |fault: String| fault.lines().next().unwrap_or_default().to_owned();
    kit.texts_faults().into_iter().map(first).collect()
}

#[test]
fn a_text_that_no_translation_would_change_is_found_wherever_it_shows() {
    let none: [String; 0] = [];
    let ready = || uwui_components::check_box(message!("loop", "Loop the playlist"), false);
    assert_eq!(texts_faults(&[], ready), none);

    // A string of a kind of the core's, drawn and meant.
    assert_eq!(
        texts_faults(&[], || Element::button("Save")),
        [
            "it draws \"Save\", which no translation would change",
            "it means \"Save\", which no translation would change",
        ]
    );
    // A literal, where the test does not expect it, and where it does.
    let file = || uwui_components::check_box(literal("one.flac"), false);
    assert_eq!(texts_faults(&[], file).len(), 2);
    assert_eq!(texts_faults(&["one.flac"], file), none);
    // One that only means it, one that shows once it is pressed, and what its tooltip says.
    let named = || {
        Element::surface(ImageKey(7))
            .named("Cover")
            .style(|s| s.grow(1.0))
    };
    assert_eq!(
        texts_faults(&[], named),
        ["it means \"Cover\", which no translation would change"]
    );
    let pressed = || {
        let on = Signal::new(false);
        let label = move || match on.get() {
            true => literal("Pressed"),
            false => message!("press", "Press"),
        };
        uwui_components::check_box(label, move || on.get()).on_action(move |_, _| on.set(true))
    };
    assert_eq!(
        texts_faults(&[], pressed),
        [
            "it draws \"Pressed\", which no translation would change",
            "it means \"Pressed\", which no translation would change",
        ]
    );
}

/// `text` in the fake language, for a kind that takes a string.
fn fake(text: &Text) -> String {
    let locale = Locale::new("en-XA").expect("a tag");
    text.written(&locale).into_owned()
}

/// A message on one line, which keeps its size.
fn song() -> Element {
    Element::label(fake(&message!("song", "Song"))).style(|s| {
        s.width(Dimension::Pixels(120.0))
            .height(Dimension::Pixels(20.0))
            .shrink(0.0)
    })
}

/// A button that opens a layer that holds what `hold` adds.
fn opens(hold: fn(&mut Children<'_>)) -> Element {
    sized(Element::button("")).on_action(move |ui, action| {
        let place = Place::Beside {
            element: action.element.expect("the button"),
            side: Side::Below,
            along: Along::Start,
        };
        let root = ui.open_layer("menu", Layer::new(place), |s| s);
        ui.build(root, 1, hold);
    })
}

/// A button that says for a second that it was pressed, without the room for it.
fn says_for_a_while() -> Element {
    let said = Signal::new(false);
    sized(Element::button("")).on_action(move |ui, action| {
        said.set(true);
        tasks::spawn(async move {
            tasks::sleep(Duration::from_secs(1)).await;
            said.set(false);
        });
        let place = Place::Beside {
            element: action.element.expect("the button"),
            side: Side::Below,
            along: Along::Start,
        };
        let root = ui.open_layer("said", Layer::new(place), |s| s);
        ui.build(root, 1, |children| {
            let words = move || match said.get() {
                true => fake(&message!("copied", "Copied_to_the_clipboard")),
                false => String::new(),
            };
            let label = Element::label(words).style(|s| {
                s.width(Dimension::Pixels(60.0))
                    .height(Dimension::Pixels(20.0))
                    .shrink(0.0)
            });
            children.add("said", label, |_| {});
        });
    })
}

/// A button that gives a hint by itself, a second after it is made and until it is pressed, without the room for it.
fn hints() -> Element {
    let (waited, pressed) = (Signal::new(false), Signal::new(false));
    tasks::spawn(async move {
        tasks::sleep(Duration::from_secs(1)).await;
        waited.set(true);
    });
    let words = move || match waited.get() && !pressed.get() {
        true => fake(&message!("copied", "Copied_to_the_clipboard")),
        false => String::new(),
    };
    sized(Element::button(words)).on_action(move |_, _| pressed.set(true))
}

/// A text with a word wider than the window.
fn too_wide() -> String {
    fake(&message!("word", "{word}", word = "W".repeat(90)))
}

/// A button whose tooltip is wider than the window.
fn tells_too_much() -> Element {
    sized(Element::button("")).tooltip(too_wide())
}

/// The same, until the button is pressed.
fn tells_too_much_at_first() -> Element {
    let pressed = Signal::new(false);
    let words = move || match pressed.get() {
        true => fake(&message!("short", "Short")),
        false => too_wide(),
    };
    sized(Element::button(""))
        .tooltip(words)
        .on_action(move |_, _| pressed.set(true))
}

/// The same, once the button is pressed.
fn tells_too_much_at_last() -> Element {
    let pressed = Signal::new(false);
    let words = move || match pressed.get() {
        true => too_wide(),
        false => fake(&message!("short", "Short")),
    };
    sized(Element::button(""))
        .tooltip(words)
        .on_action(move |_, _| pressed.set(true))
}

/// A button that opens a layer that holds a section, which it unfolds then folds at each press.
fn unfolds() -> Element {
    let section = Cell::new(None);
    sized(Element::button("")).on_action(move |ui, action| {
        if let Some(section) = section.get()
            && let Some(state) = ui.state(section)
        {
            ui.set_open(section, !state.expanded);
            return;
        }
        let place = Place::Beside {
            element: action.element.expect("the button"),
            side: Side::Below,
            along: Along::Start,
        };
        let root = ui.open_layer("section", Layer::new(place), |s| s);
        ui.build(root, 1, |children| {
            let title = fake(&message!("songs", "Songs"));
            let folded = Element::section(title, false).style(|s| {
                s.direction(FlexDirection::Column)
                    .width(Dimension::Pixels(200.0))
            });
            section.set(Some(children.add("section", folded, |children| {
                for row in 0..4_u64 {
                    children.add(row, song(), |_| {});
                }
            })));
        });
    })
}

/// A box as wide as it is told, whose message lies past where a mark would, in the room that it is told.
#[derive(Clone, Debug, PartialEq)]
struct Board {
    width: f32,
    text: TextBounds,
}

static BOARD: KindSpec = KindSpec::new("tried.board");

impl Behaviour for Board {
    type State = ();
    const KIND: &'static KindSpec = &BOARD;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), _: Room, _: &mut MeasureCx<'_>) -> Measured {
        Measured::new([self.width, 20.0])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let text = cx.lay_out_own(&message!("song", "Song"), self.text);
        cx.text([24.0, 0.0], text, Color::WHITE);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
    }
}

fn board(width: f32) -> Element {
    board_of(width, TextBounds::default())
}

fn board_of(width: f32, text: TextBounds) -> Element {
    Element::behaviour(Board { width, text }, |values| values)
        .style(|s| s.align_self(Some(Align::Start)).shrink(0.0))
}

#[test]
fn a_message_without_room_for_its_translation_is_found_and_a_number_or_a_persons_text_is_not() {
    // As wide as its English, on one line.
    let narrow = || {
        let check = uwui_components::check_box(message!("loop", "Loop the playlist"), false);
        check.style(|s| {
            s.width(Dimension::Pixels(140.0))
                .height(Dimension::Pixels(20.0))
                .shrink(0.0)
        })
    };
    let faults = texts_faults(&[], narrow);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].starts_with("it draws \"[Lóóp"), "{faults:?}");
    assert!(faults[0].contains("cut"), "{faults:?}");

    // One that nothing cuts, and that goes past its box by its end, by both sides, by its bottom, or past the window.
    fn button(width: Option<f32>, height: Option<f32>, words: Text) -> Element {
        let pixels = |size: Option<f32>| size.map_or(Dimension::Auto, Dimension::Pixels);
        Element::button(fake(&words)).style(|s| {
            s.width(pixels(width))
                .height(pixels(height))
                .align_self(Some(Align::Start))
                .shrink(0.0)
        })
    }
    let whole = || button(None, None, message!("save-the-song", "Save the song"));
    let none: [String; 0] = [];
    assert_eq!(texts_faults(&[], whole), none);
    let low = || {
        button(
            Some(90.0),
            Some(20.0),
            message!("save-the-song", "Save the song"),
        )
    };
    let narrow = || button(Some(60.0), None, message!("disconnect", "Disconnect"));
    let wide = || {
        let words = "W".repeat(90);
        button(None, None, message!("long", "{words}", words = words))
    };
    let beside = || board(20.0);
    let in_a_layer = || {
        opens(|children| {
            let narrow = Element::container().style(|s| s.width(Dimension::Pixels(40.0)));
            children.add("narrow", narrow, |children| {
                children.add("save", song(), |_| {});
            });
        })
    };
    // In a box that scrolls, which none of its scrolls shows: past a list that goes up and down alone, in a box that
    // lies out of the window, and past the end of one that is wider than the window.
    let past_a_list = || {
        opens(|children| {
            let list = Element::list(9_usize, 20.0).style(|s| {
                s.width(Dimension::Pixels(60.0))
                    .height(Dimension::Pixels(50.0))
            });
            children.add("rows", list, |children| {
                children.add(0_u64, song(), |_| {});
            });
        })
    };
    let out_of_the_window = || {
        opens(|children| {
            let scroll = Element::scroll().style(|s| {
                s.direction(FlexDirection::Column)
                    .margin_top(500.0)
                    .height(Dimension::Pixels(50.0))
                    .shrink(0.0)
            });
            children.add("rows", scroll, |children| {
                children.add("song", song(), |_| {});
                let below =
                    Element::container().style(|s| s.height(Dimension::Pixels(200.0)).shrink(0.0));
                children.add("below", below, |_| {});
            });
        })
    };
    let wider_than_the_window = || {
        opens(|children| {
            let scroll = Element::scroll().style(|s| s.width(Dimension::Pixels(900.0)).shrink(0.0));
            children.add("rows", scroll, |children| {
                let end = Element::container().style(|s| s.margin_start(700.0).shrink(0.0));
                children.add("end", end, |children| {
                    children.add("song", song(), |_| {});
                });
            });
        })
    };
    for without_room in [
        low as fn() -> Element,
        narrow,
        wide,
        beside,
        in_a_layer,
        past_a_list,
        out_of_the_window,
        wider_than_the_window,
        says_for_a_while,
        hints,
        tells_too_much,
        tells_too_much_at_first,
        tells_too_much_at_last,
    ] {
        let faults = texts_faults(&[], without_room);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("past its box"), "{faults:?}");
    }

    let cut = || board_of(200.0, TextBounds::line(40.0));
    assert!(texts_faults(&[], cut)[0].contains("cut"));

    // Each row that a box scrolls to, those half in sight too; what a field holds, longer than it; each option of a
    // list over its widget; and what a section holds once it is unfolded.
    let rows = || {
        opens(|children| {
            let scroll = Element::scroll().style(|s| {
                s.direction(FlexDirection::Column)
                    .height(Dimension::Pixels(50.0))
            });
            children.add("rows", scroll, |children| {
                for row in 0..9_u64 {
                    children.add(row, song(), |_| {});
                }
            });
        })
    };
    let listed = || {
        opens(|children| {
            let list = Element::list(9_usize, 20.0).style(|s| {
                s.width(Dimension::Pixels(130.0))
                    .height(Dimension::Pixels(50.0))
            });
            children.add("rows", list, |children| {
                for row in 0..3_u64 {
                    children.add(row, song(), |_| {});
                }
            });
        })
    };
    let options = || {
        let option = |number: u32| fake(&message!("option", "Option {number}", number = number));
        Element::choice((0..12).map(option).collect::<Vec<_>>(), 1)
            .style(|s| s.align_self(Some(Align::Start)).shrink(0.0))
    };
    let with_room = || board(200.0);
    let held = || {
        sized(Element::text_field(fake(&message!(
            "name",
            "A name longer than its field"
        ))))
    };
    let helps = || {
        let title = fake(&message!("loop", "Loop"));
        let text = fake(&message!("loop-help", "Plays the song again: once it ends"));
        sized(Element::button("")).help(title, text)
    };
    for whole in [
        rows as fn() -> Element,
        helps,
        listed,
        options,
        with_room,
        held,
        unfolds,
    ] {
        assert_eq!(texts_faults(&[], whole), none);
    }

    let half_translated =
        || sized(Element::button("")).help("Loop", fake(&message!("loop", "Plays it again")));
    let faults = texts_faults(&[], half_translated);
    assert!(
        faults.iter().any(|fault| fault.contains("it means")),
        "{faults:?}"
    );

    // Two messages that a widget joins by itself leave what joins them to no translation.
    let joined = || {
        let [first, last] = [message!("a", "One"), message!("b", "Two")];
        sized(Element::button("")).named(format!("{}: {}", fake(&first), fake(&last)))
    };
    let faults = texts_faults(&[], joined);
    assert!(
        faults.iter().any(|fault| fault.contains("it means")),
        "{faults:?}"
    );

    let none: [String; 0] = [];
    assert_eq!(
        texts_faults(&[], || sized(Element::number_field(5.0, 1.0))),
        none
    );
    assert_eq!(
        texts_faults(&[], || sized(Element::text_field("mine"))),
        none
    );
}
