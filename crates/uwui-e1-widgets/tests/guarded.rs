//! What waits for the person, a guard's half second, moves no control written outside uwui.
//! (`crates/uwui/src/tree/guarded_control_tests.rs`), asked of the widgets of the other crate, beside
//! uwui's own in the same place. A control writes what it holds only where the program is told.

use std::time::Duration;

use slime_input::{ButtonState, Ime, Key, KeyCode, KeyEvent, MouseButton, NamedKey, ScrollDelta};
use uwui::action::{ActionKind, FieldValue};
use uwui::host::{Input, Person, TargetId, TargetSize};
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, ElementId, PERSON_ROOT_DELAY, RootSettings, Ui, ValueRange};
use uwui_e1_widgets::field;
use uwui_e1_widgets::knob::Knob;

const SHOWN: Instant = Instant::from_nanos(1_000_000_000);

struct Shown {
    ui: Ui,
    now: Duration,
}

impl Shown {
    fn of(element: Element) -> Self {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([800, 600], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let sized = element.style(|s| {
            s.width(Dimension::Pixels(200.0))
                .height(Dimension::Pixels(40.0))
                .shrink(0.0)
        });
        ui.build(root, 1, |children| {
            children.add("it", sized.guarded(1), |_| {});
        });
        let mut shown = Self {
            ui,
            now: Duration::ZERO,
        };
        shown.after(Duration::ZERO);
        shown
    }

    fn after(&mut self, later: Duration) {
        self.now += later;
        let at = FrameShown::simulated(SHOWN + self.now);
        self.ui.set_frame_shown(TargetId::MAIN, at);
        self.ui.frame(TargetId::MAIN);
    }

    fn it(&self) -> ElementId {
        self.ui.element_by_path("main/it").expect("built")
    }

    fn value(&self) -> Option<String> {
        self.ui
            .meaning_of(self.it())
            .and_then(|meaning| meaning.value)
    }

    fn key(&mut self, logical: Key, text: Option<&str>) {
        self.ui.key(&KeyEvent {
            physical: KeyCode::Unidentified,
            logical,
            text: text.map(str::to_owned),
            state: ButtonState::Pressed,
            repeat: false,
        });
    }

    fn told(&mut self) -> Vec<ActionKind> {
        let actions = self.ui.take_actions().into_iter();
        actions.map(|action| action.kind).collect()
    }

    fn point(&mut self, down: f32) {
        let rect = self.ui.rect(self.it()).expect("laid out");
        let at = [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0 + down];
        self.ui.pointer_moved(at[0], at[1]);
    }
}

fn knob() -> Element {
    Element::from(Knob {
        name: "Gain".to_owned(),
        value: 0.0,
        range: ValueRange {
            min: 0.0,
            max: 10.0,
            step: 1.0,
        },
    })
}

fn slider() -> Element {
    Element::slider(0.0, 0.0, 10.0, 1.0)
}

/// `no_key_moves_a_control_that_waits`: what it shows, then what the program was told.
fn a_key_too_early(control: Element) -> (Option<String>, Vec<ActionKind>) {
    let mut shown = Shown::of(control);
    let it = shown.it();
    shown.ui.set_focus(Some(it));
    shown.key(Key::Named(NamedKey::ArrowRight), None);
    shown.after(Duration::from_millis(16));
    let holds = shown.value();
    (holds, shown.told())
}

#[test]
fn no_key_moves_uwui_s_slider_that_waits() {
    assert_eq!(a_key_too_early(slider()), (Some("0".to_owned()), vec![]));
}

#[test]
fn no_key_moves_the_other_crate_s_knob_that_waits() {
    assert_eq!(a_key_too_early(knob()), (Some("0".to_owned()), vec![]));
}

/// The key too early, then Enter once the wait is over: what the program is told of a turn that it
/// was never told of.
#[test]
fn a_key_too_early_is_not_committed_later() {
    let mut shown = Shown::of(knob());
    let it = shown.it();
    shown.ui.set_focus(Some(it));
    shown.key(Key::Named(NamedKey::ArrowRight), None);
    shown.after(PERSON_ROOT_DELAY);
    shown.key(Key::Named(NamedKey::Enter), None);
    assert_eq!(shown.told(), vec![]);
}

/// The wheel over it, too early.
fn the_wheel_too_early(control: Element) -> (Option<String>, Vec<ActionKind>) {
    let mut shown = Shown::of(control);
    let it = shown.it();
    shown.ui.set_focus(Some(it));
    shown.point(0.0);
    shown.ui.wheel(ScrollDelta::Lines { x: 0.0, y: 1.0 });
    shown.after(Duration::from_millis(16));
    let holds = shown.value();
    (holds, shown.told())
}

#[test]
fn no_wheel_moves_the_other_crate_s_knob_that_waits() {
    assert_eq!(the_wheel_too_early(knob()), (Some("0".to_owned()), vec![]));
}

/// `nothing_dragged_moves_once_its_element_waits_again`, the window's focus come back meanwhile.
#[test]
fn nothing_dragged_moves_once_the_knob_waits_again() {
    let mut shown = Shown::of(knob());
    shown.after(PERSON_ROOT_DELAY);
    shown.point(0.0);
    shown
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    shown.point(-60.0);
    let dragged = shown.value();
    assert_ne!(dragged.as_deref(), Some("0"));
    let at = uwui::time::EventTime::simulated(SHOWN + shown.now);
    let focus = uwui::host::Event::new(TargetId::MAIN, at, Input::Focus(true));
    shown.ui.event(focus);
    shown.point(-160.0);
    assert_eq!(shown.value(), dragged, "it moved while it waits");
}

/// `no_control_shows_a_value_that_the_program_is_not_told`, through `Ui::set_value`.
#[test]
fn a_value_given_too_early_shows_nowhere() {
    for (name, control, value) in [
        ("knob", knob(), "4"),
        ("field", field::text_field("before"), "after"),
    ] {
        let mut shown = Shown::of(control);
        let it = shown.it();
        let before = shown.value();
        assert!(!shown.ui.set_value(it, value), "{name}, too early");
        shown.ui.as_origin(uwui::action::Origin::Agent(7), |ui| {
            assert!(!ui.set_value(it, value), "{name}, by an agent");
        });
        assert_eq!((shown.value(), shown.told()), (before, vec![]), "{name}");
    }
}

/// `a_field_that_waits_keeps_what_was_typed_for_a_later_commit`: its keys type, Enter commits nothing
/// yet and loses nothing.
#[test]
fn a_field_of_the_other_crate_that_waits_keeps_what_was_typed() {
    let mut shown = Shown::of(field::text_field(""));
    let it = shown.it();
    shown.ui.set_focus(Some(it));
    assert!(shown.ui.restore_typed(it, "typed"));
    shown.key(Key::Named(NamedKey::Enter), None);
    assert_eq!(shown.told(), vec![], "too early");
    assert_eq!(shown.value().as_deref(), Some("typed"));
    shown.after(PERSON_ROOT_DELAY);
    shown.key(Key::Named(NamedKey::Enter), None);
    let typed = FieldValue::Text("typed".to_owned());
    assert_eq!(shown.told(), vec![ActionKind::Committed(typed)], "later");
}

/// `a_field_that_waits_keeps_what_was_composed_as_the_focus_leaves`.
#[test]
fn a_field_of_the_other_crate_that_waits_keeps_what_was_composed_as_the_focus_leaves() {
    for control in [Element::text_field(""), field::text_field("")] {
        let mut shown = Shown::of(control);
        let it = shown.it();
        shown.ui.set_focus(Some(it));
        assert!(shown.ui.ime(&Ime::Preedit {
            text: "か".to_owned(),
            cursor: None,
        }));
        shown.ui.set_focus(None);
        assert_eq!(shown.told(), vec![], "too early");
        assert_eq!(shown.ui.field_text(it), Some("か"));
        shown.after(PERSON_ROOT_DELAY);
        shown.ui.set_focus(Some(it));
        shown.key(Key::Named(NamedKey::Enter), None);
        let kept = FieldValue::Text("か".to_owned());
        assert_eq!(shown.told(), vec![ActionKind::Committed(kept)], "later");
    }
}

/// The same of a field of numbers, whose arrows change the number.
#[test]
fn no_key_steps_a_field_of_numbers_that_waits() {
    let mut holds = Vec::new();
    for control in [
        Element::number_field(1.0, 1.0),
        field::number_field(1.0, 1.0),
    ] {
        let mut shown = Shown::of(control);
        let it = shown.it();
        shown.ui.set_focus(Some(it));
        shown.key(Key::Named(NamedKey::ArrowUp), None);
        holds.push((shown.value(), shown.told()));
    }
    assert_eq!(holds[1], holds[0], "the other crate's, beside uwui's");
}
