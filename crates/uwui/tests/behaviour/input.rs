//! The input that a widget is given, and what it tells the program.

use std::time::Duration;

use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, Handled, InputCx, KindSpec, Lent, MeaningCx,
    MountCx, Refused, World,
};
use uwui::color::Color;
use uwui::host::{self, Input, Person as _, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey, Pointer, PointerId};
use uwui::style::Dimension;
use uwui::text::literal;
use uwui::time::{EventTime, Instant};
use uwui::tree::{Element, ElementAction, ElementId, Role, RootSettings, ValueRange};

use super::{AGENT, App, Log, MAIN};

/// A handle turned by the pointer, by the arrows and by a value given: 0 to 100, committed as it is let go.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Knob {
    pub(super) log: Log,
}

pub(super) struct Turned {
    value: f64,
    /// The value as it was pressed, while the pointer holds it.
    from: Option<f64>,
    /// Whether the program was told of a value that it was not told settled.
    unsettled: bool,
}

pub(super) static KNOB: KindSpec = KindSpec::new("tried.knob").sets_value();

impl Behaviour for Knob {
    type State = Turned;
    const KIND: &'static KindSpec = &KNOB;

    fn mount(&self, _: &mut MountCx<'_>) -> Turned {
        Turned {
            value: 50.0,
            from: None,
            unsettled: false,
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
                let by = match key.logical {
                    Key::Named(NamedKey::ArrowUp) => 1.0,
                    Key::Named(NamedKey::ArrowDown) => -1.0,
                    _ => return Handled::No,
                };
                state.value = (state.value + by).clamp(0.0, 100.0);
                cx.changed(FieldValue::Number(state.value));
                cx.committed(FieldValue::Number(state.value));
            }
            Event::Pressed { at, .. } => {
                self.log.note(format!("pressed {at:?}"));
                assert!(state.from.is_none(), "one press at a time");
                state.from = Some(state.value);
            }
            Event::Dragged { at, moved, .. } => {
                self.log.note(format!("dragged {at:?} {moved:?}"));
                let from = state.from.expect("pressed before it is dragged");
                state.value = (from + f64::from(moved[0])).clamp(0.0, 100.0);
                state.unsettled = true;
                cx.changed(FieldValue::Number(state.value));
            }
            Event::Released { at, over, .. } => {
                self.log.note(format!("released {at:?} {over}"));
                state.from.take().expect("pressed before it is let go");
                state.unsettled = false;
                cx.committed(FieldValue::Number(state.value));
            }
            Event::PressLost => {
                self.log.note(format!("lost by {:?}", cx.origin()));
                not_the_persons(cx);
                state.value = state.from.take().expect("pressed before it is lost");
                state.unsettled = false;
                cx.changed(FieldValue::Number(state.value));
            }
            Event::FocusLost => {
                self.log.note(format!("focus lost by {:?}", cx.origin()));
                not_the_persons(cx);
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
        self.log.note("unmounted");
        if state.unsettled {
            cx.committed(FieldValue::Number(state.value));
        }
    }
}

/// Nobody but the program and its agents disables a widget, and what that takes from it is theirs.
fn not_the_persons(cx: &mut InputCx<'_>) {
    let by = cx.origin();
    assert!(!cx.disabled() || by != Origin::Person, "taken by {by:?}");
}

pub(super) fn knob(log: &Log) -> Element {
    Element::behaviour(Knob { log: log.clone() }, |values| values).style(|s| {
        s.width(Dimension::Pixels(100.0))
            .height(Dimension::Pixels(20.0))
            .shrink(0.0)
    })
}

fn turned() -> (App, Log) {
    let log = Log::default();
    (App::of(knob(&log).style(|s| s.margin(10.0))), log)
}

fn button(app: &mut App, state: ButtonState) {
    app.ui.pointer_button(MouseButton::Left, state);
}

fn press_at(app: &mut App, x: f32, y: f32) {
    app.ui.pointer_moved(x, y);
    button(app, ButtonState::Pressed);
}

fn key(app: &mut App, key: NamedKey) -> bool {
    let key = KeyEvent::new(KeyCode::Unidentified, Key::Named(key), ButtonState::Pressed);
    app.ui.key(&key)
}

fn value(app: &App) -> String {
    let meaning = app.ui.meaning_of(app.widget()).expect("a knob");
    meaning.value.expect("a value")
}

#[test]
fn a_drag_gives_places_in_the_widgets_own_box_until_it_is_let_go() {
    let (mut app, log) = turned();
    press_at(&mut app, 30.0, 20.0);
    app.ui.pointer_moved(35.0, 21.0);
    app.ui.pointer_moved(300.0, 200.0);
    button(&mut app, ButtonState::Released);
    // Held no more.
    app.ui.pointer_moved(31.0, 21.0);
    assert_eq!(
        log.take(),
        [
            "pressed [20.0, 10.0]",
            "dragged [25.0, 11.0] [5.0, 1.0]",
            "dragged [290.0, 190.0] [270.0, 180.0]",
            "released [290.0, 190.0] false",
        ]
    );
    assert_eq!(
        app.told(),
        [
            "changed 55 by Person",
            "changed 100 by Person",
            "committed 100 by Person"
        ]
    );
    press_at(&mut app, 30.0, 20.0);
    button(&mut app, ButtonState::Released);
    assert_eq!(
        log.take(),
        ["pressed [20.0, 10.0]", "released [20.0, 10.0] true"]
    );
    assert_eq!(app.told(), ["committed 100 by Person"]);
}

/// What takes the pointer from a widget, and who.
type Takes = (&'static str, fn(&mut App, &Log), Origin);

const TAKES: [Takes; 6] = [
    (
        "the program disables it",
        |app, _| disabled(app, Origin::Program),
        Origin::Program,
    ),
    ("an agent disables it", |app, _| disabled(app, AGENT), AGENT),
    (
        "the program hides it",
        |app, log| {
            let hidden = knob(log).style(|s| s.display(uwui::style::Display::None));
            app.give(hidden);
        },
        Origin::Program,
    ),
    (
        "another press",
        // The release of the first never came.
        |app, _| {
            app.ui.pointer_left();
            button(app, ButtonState::Pressed);
        },
        Origin::Person,
    ),
    (
        "its root goes to another window",
        |app, _| {
            let other = TargetId(1);
            let size = TargetSize::new([400, 300], 1.0).expect("a size");
            app.ui.set_target_size(other, size);
            app.ui.as_origin(Origin::Program, |ui| {
                ui.set_root(app.root, RootSettings::on(other))
            });
        },
        Origin::Program,
    ),
    (
        "an agent opens a dialog over it",
        |app, _| {
            app.ui.as_origin(AGENT, |ui| {
                ui.add_root("dialog", RootSettings::on(MAIN).modal(), |s| s)
            });
        },
        AGENT,
    ),
];

fn disabled(app: &mut App, by: Origin) {
    let widget = app.widget();
    let mut state = app.ui.state(widget).expect("there");
    state.disabled = true;
    app.ui.as_origin(by, |ui| ui.set_state(widget, state));
}

#[test]
fn a_press_taken_from_a_widget_is_told_once_because_of_who_took_it() {
    // Found by the next frame, or by what the person does before it.
    let finds: [fn(&mut App); 3] = [
        |app| {
            app.frame();
        },
        |app| app.ui.pointer_moved(45.0, 20.0),
        |app| button(app, ButtonState::Released),
    ];
    for (what, take, by) in TAKES {
        for (nth, find) in finds.iter().enumerate() {
            // One hidden is there until the frame that hides it.
            if nth > 0 && what.contains("hides") {
                continue;
            }
            let (mut app, log) = turned();
            press_at(&mut app, 30.0, 20.0);
            app.ui.pointer_moved(40.0, 20.0);
            assert_eq!(value(&app), "60");
            log.take();
            app.told();
            take(&mut app, &log);
            find(&mut app);
            app.frame();
            app.frame();
            let lost = |line: &String| !line.starts_with("focus lost");
            let told: Vec<String> = log.take().into_iter().filter(lost).collect();
            assert_eq!(told, [format!("lost by {by:?}")], "{what}, {nth}");
            // What follows is no longer its own.
            app.ui.pointer_moved(45.0, 20.0);
            button(&mut app, ButtonState::Released);
            app.frame();
            let told: Vec<String> = log.take().into_iter().filter(lost).collect();
            assert!(told.is_empty(), "{what}, {nth}: {told:?}");
        }
    }
}

#[test]
fn a_focus_taken_from_a_widget_is_told_because_of_who_took_it() {
    for by in [Origin::Program, AGENT] {
        // Found by the next frame, or as the person takes the focus elsewhere before it.
        for before_a_frame in [false, true] {
            let (mut app, log) = turned();
            let widget = app.widget();
            app.ui.set_focus(Some(widget));
            app.frame();
            log.take();
            disabled(&mut app, by);
            if before_a_frame {
                press_at(&mut app, 300.0, 200.0);
            }
            app.frame();
            assert_eq!(log.take(), [format!("focus lost by {by:?}")]);
        }
    }
}

#[test]
fn a_press_in_another_window_comes_after_the_end_of_the_first() {
    for removed in [false, true] {
        let (mut app, log) = turned();
        press_at(&mut app, 30.0, 20.0);
        log.take();
        let (_, moves, _) = TAKES[4];
        moves(&mut app, &log);
        if removed {
            app.ui.remove_target(MAIN);
        }
        let other = TargetId(1);
        app.ui.frame(other);
        let time = EventTime::simulated(Instant::ZERO);
        let pointer = Pointer::MOUSE;
        for input in [
            Input::PointerMoved {
                pointer,
                x: 30.0,
                y: 20.0,
            },
            Input::PointerButton {
                pointer,
                button: MouseButton::Left,
                state: ButtonState::Pressed,
            },
        ] {
            let _ = app.ui.event(host::Event::new(other, time, input));
        }
        app.ui.frame(MAIN);
        let mut told = log.take();
        told.retain(|line| !line.starts_with("focus lost"));
        assert_eq!(told, ["lost by Program", "pressed [20.0, 10.0]"]);
    }
}

#[test]
fn a_touch_given_up_and_a_drag_started_take_the_press() {
    let log = Log::default();
    let mut app = App::of(knob(&log).draggable());
    let finger = Pointer::finger(PointerId(3));
    let send = |app: &mut App, input: Input<'_>| {
        let time = EventTime::simulated(Instant::ZERO);
        let _ = app.ui.event(host::Event::new(MAIN, time, input));
    };
    send(
        &mut app,
        Input::PointerMoved {
            pointer: finger,
            x: 5.0,
            y: 5.0,
        },
    );
    let pressed = Input::PointerButton {
        pointer: finger,
        button: MouseButton::Left,
        state: ButtonState::Pressed,
    };
    send(&mut app, pressed);
    send(&mut app, Input::PointerLeft { pointer: finger });
    assert_eq!(log.take(), ["pressed [5.0, 5.0]", "lost by Person"]);
    press_at(&mut app, 5.0, 5.0);
    app.ui.pointer_moved(6.0, 5.0);
    app.ui.pointer_moved(60.0, 5.0);
    assert_eq!(
        log.take(),
        [
            "pressed [5.0, 5.0]",
            "dragged [6.0, 5.0] [1.0, 0.0]",
            "lost by Person"
        ]
    );
    assert!(app.ui.dragging().is_some());
}

#[test]
fn a_widget_that_goes_tells_what_it_was_not_let_settle() {
    let (mut app, log) = turned();
    press_at(&mut app, 30.0, 20.0);
    app.ui.pointer_moved(40.0, 20.0);
    let gone = app.widget();
    app.told();
    log.take();
    app.give(Element::container());
    app.frame();
    assert_eq!(log.take(), ["unmounted"]);
    assert_eq!(app.told(), ["committed 60 by Person"]);
    assert!(app.ui.element(gone).is_none());
    button(&mut app, ButtonState::Released);
    assert!(log.take().is_empty());
}

#[test]
fn a_key_that_a_widget_takes_reaches_nobody_else_and_the_others_go_on() {
    let (mut app, log) = turned();
    let widget = app.widget();
    // Without the focus, none reaches it.
    assert!(!key(&mut app, NamedKey::Home));
    app.ui.take_actions();
    app.ui.set_focus(Some(widget));
    assert!(key(&mut app, NamedKey::ArrowUp));
    assert_eq!(
        app.told(),
        ["changed 51 by Person", "committed 51 by Person"]
    );
    // Enter is not its own: the program reads it.
    key(&mut app, NamedKey::Enter);
    assert_eq!(app.told(), ["Intent(Accept) by Person"]);
    app.ui.set_focus(None);
    assert_eq!(log.take(), ["focus lost by Person"]);
    // A focus that a press gave leaves the keys to the program.
    press_at(&mut app, 30.0, 20.0);
    button(&mut app, ButtonState::Released);
    app.told();
    key(&mut app, NamedKey::ArrowUp);
    assert!(!app.told().iter().any(|told| told.starts_with("changed")));
}

#[test]
fn a_value_given_is_taken_or_refused_whoever_gives_it() {
    let (mut app, _) = turned();
    let widget = app.widget();
    let meaning = app.ui.meaning_of(widget).expect("a knob");
    assert_eq!(
        (meaning.role, meaning.name.as_str()),
        (Role::Slider, "Knob")
    );
    assert_eq!(
        meaning.actions,
        [ElementAction::Focus, ElementAction::SetValue]
    );
    assert_eq!(meaning.range, Some(ValueRange::new(0.0, 100.0, 1.0)));
    assert!(app.ui.as_origin(AGENT, |ui| ui.set_value(widget, "70")));
    assert_eq!(
        app.told(),
        ["changed 70 by Agent(7)", "committed 70 by Agent(7)"]
    );
    assert_eq!(value(&app), "70");
    assert!(!app.ui.set_value(widget, "much"));
    disabled(&mut app, Origin::Program);
    app.frame();
    assert!(!app.ui.set_value(widget, "80"));
    assert_eq!((value(&app), app.told()), ("70".to_owned(), Vec::new()));
}

#[test]
fn what_an_agent_may_not_touch_stays_as_it_is() {
    let log = Log::default();
    let guarded = Element::container().guarded(1);
    let mut app = App::viewed(|children| {
        children.add("guard", guarded, |children| {
            children.add("knob", knob(&log), |_| {});
        });
    });
    let knob: ElementId = app.id("guard/knob");
    let (person, agent) = (Origin::Person, AGENT);
    for by in [agent, person] {
        app.ui.as_origin(by, |ui| {
            assert!(
                !ui.set_value(knob, "70"),
                "nor the person's in the first half second"
            );
        });
    }
    app.ui.set_focus(Some(knob));
    assert!(app.ui.state(knob).expect("there").focus_visible);
    key(&mut app, NamedKey::ArrowUp);
    let shown = app.ui.meaning_of(knob).expect("a knob").value;
    assert_eq!(
        shown.as_deref(),
        Some("50"),
        "nothing shows what the program is not told"
    );
    assert!(app.told().is_empty());
}

/// A widget that is pressed: it keeps the press, or leaves it to the program.
#[derive(Clone, Debug, PartialEq)]
struct Pad {
    keeps: bool,
}

static PAD: KindSpec = KindSpec::new("tried.pad").press();

impl Behaviour for Pad {
    type State = ();
    const KIND: &'static KindSpec = &PAD;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let shade = if cx.pressed() {
            Color::BLACK
        } else {
            Color::WHITE
        };
        let content = cx.content();
        cx.fill(content, 0.0, shade);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
    }

    fn act(&self, _: &mut Lent<'_, ()>, act: &Act<'_>, _: &mut ActCx<'_>) -> Result<(), Refused> {
        match act {
            Act::Press if self.keeps => Ok(()),
            _ => Err(Refused::Unknown),
        }
    }
}

#[test]
fn a_press_that_a_widget_leaves_is_the_programs_and_one_that_it_keeps_is_told() {
    let pressed = Log::default();
    let pad = |keeps| {
        let pressed = pressed.clone();
        Element::behaviour(Pad { keeps }, |values| values)
            .on_press(move |_| pressed.note("pressed"))
    };
    let act = |app: &mut App| {
        let press = Action::new(Some(app.widget()), ActionKind::Press, Origin::Person);
        app.ui.act(press);
        app.frame();
    };
    let mut app = App::viewed(|children| {
        children.add("widget", pad(false), |_| {});
    });
    act(&mut app);
    assert_eq!(pressed.take(), ["pressed"]);
    assert!(app.problems().is_empty());
    let mut app = App::viewed(|children| {
        children.add("widget", pad(true), |_| {});
    });
    act(&mut app);
    assert!(pressed.take().is_empty());
    let problems = app.problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("a `tried.pad` keeps its press: this closure never runs"),
        "{problems:?}"
    );
}

#[test]
fn a_press_lost_presses_nothing_though_the_widget_is_enabled_again_under_the_pointer() {
    let pressed = Log::default();
    let mut app = App::viewed(|children| {
        let noted = pressed.clone();
        let pad = Element::behaviour(Pad { keeps: false }, |values| values)
            .on_press(move |_| noted.note("pressed"))
            .style(|s| {
                s.width(Dimension::Pixels(50.0))
                    .height(Dimension::Pixels(50.0))
            });
        children.add("widget", pad, |_| {});
    });
    for lost in [false, true] {
        press_at(&mut app, 10.0, 10.0);
        if lost {
            disabled(&mut app, Origin::Program);
            app.frame();
            let widget = app.widget();
            let enabled = app.ui.state(widget).expect("there").disabled(false);
            app.ui
                .as_origin(Origin::Program, |ui| ui.set_state(widget, enabled));
            app.frame();
            assert!(!app.ui.state(widget).expect("there").pressed);
        }
        button(&mut app, ButtonState::Released);
        app.frame();
        assert_eq!(pressed.take().is_empty(), lost);
    }
}

#[test]
fn a_press_lost_becomes_no_drag() {
    for disables in [false, true] {
        let log = Log::default();
        let mut app = App::of(knob(&log).draggable());
        press_at(&mut app, 30.0, 10.0);
        if disables {
            disabled(&mut app, AGENT);
        } else {
            app.ui.as_origin(AGENT, |ui| {
                ui.add_root("dialog", RootSettings::on(MAIN).modal(), |s| s)
            });
        }
        app.frame();
        app.ui.pointer_moved(90.0, 60.0);
        assert!(app.ui.dragging().is_none());
    }
}

#[test]
fn what_an_agent_does_elsewhere_leaves_the_press_of_a_guarded_widget() {
    let log = Log::default();
    let mut app = App::of(knob(&log).guarded(1));
    app.ui.set_now(Instant::ZERO + Duration::from_secs(1));
    press_at(&mut app, 30.0, 10.0);
    let time = EventTime::simulated(Instant::ZERO + Duration::from_secs(1));
    let home = KeyEvent::new(
        KeyCode::Unidentified,
        Key::Named(NamedKey::Home),
        ButtonState::Pressed,
    );
    app.ui.as_origin(AGENT, |ui| {
        let _ = ui.event(host::Event::new(MAIN, time, Input::Key(&home)));
    });
    app.frame();
    assert_eq!(
        app.ui.state(app.widget()).map(|state| state.pressed),
        Some(true)
    );
}

#[test]
fn a_field_that_goes_to_another_window_leaves_the_focus_of_its_own() {
    for by in [Origin::Program, AGENT] {
        let mut app = App::of(Element::text_field(""));
        app.ui.set_focus(Some(app.widget()));
        app.ui.ime(&uwui::input::Ime::Commit("Ada".to_owned()));
        assert!(app.ui.typing_in(MAIN));
        app.told();
        let other = TargetId(1);
        app.ui.as_origin(by, |ui| {
            ui.set_root(app.root, RootSettings::on(other));
        });
        assert_eq!(app.ui.focus_in(MAIN), None);
        assert_eq!(app.told().len(), 1, "what they had typed is told");
    }
}
