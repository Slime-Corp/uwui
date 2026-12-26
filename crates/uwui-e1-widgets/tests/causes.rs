//! Part 2 of the contract, on widgets written out of uwui: who caused what, carried through
//! signals, tasks and timers, and what an agent may not do.

use std::cell::Cell;
use std::rc::Rc;
use std::task::Waker;
use std::time::Duration;

use slime_input::{ButtonState, Ime, Key, KeyCode, KeyEvent, NamedKey};
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, Behaviour, DrawCx, Event, Handled, InputCx, KindSpec, LayOut, Lent, MeaningCx,
    MountCx, Refused, World,
};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signals};
use uwui::style::{Dimension, StyleBuilder};
use uwui::text::{Fonts, TextBounds};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, ElementId, PERSON_ROOT_DELAY, Role, RootSettings, Ui, ValueRange};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::knob::Knob;

const AGENT: Origin = Origin::Agent(7);
const SHOWN: Instant = Instant::from_nanos(1_000_000_000);

fn sized(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(100.0))
        .height(Dimension::Pixels(40.0))
        .shrink(0.0)
}

fn knob(value: f64) -> Knob {
    Knob {
        name: "Gain".to_owned(),
        value,
        range: ValueRange {
            min: 0.0,
            max: 10.0,
            step: 1.0,
        },
    }
}

/// An interface of a button *Share*, a field, a terminal and a knob, all written out of uwui, and
/// its graph of signals.
struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    at: Instant,
}

impl App {
    fn new() -> Self {
        let mut ui = Ui::new(Fonts::new());
        ui.check_frames(true);
        let size = TargetSize::new([800, 600], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        ui.build(root, 0, |children| {
            children.add("share", button("Share").style(sized), |_| {});
            children.add("field", field::text_field("").style(sized), |_| {});
            let terminal = Element::behaviour(Terminal).style(sized);
            children.add("terminal", terminal, |_| {});
            children.add("knob", Element::from(knob(5.0)).style(sized), |_| {});
            children.add("guarded", Element::container().guarded(1), |children| {
                children.add("knob", Element::from(knob(5.0)).style(sized), |_| {});
            });
        });
        let mut app = Self {
            ui,
            signals: Signals::new(Waker::noop().clone()),
            root,
            at: SHOWN,
        };
        app.after(Duration::ZERO);
        app.after(PERSON_ROOT_DELAY);
        app
    }

    /// A frame `later` than the last, the handlers and what they woke run before it.
    fn after(&mut self, later: Duration) {
        self.at = self.at + later;
        self.ui
            .set_frame_shown(TargetId::MAIN, FrameShown::simulated(self.at));
        self.signals.dispatch(&mut self.ui);
        self.signals.update(&mut self.ui, self.at);
        self.ui.frame(TargetId::MAIN);
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{path}"))
            .expect("there")
    }

    fn press(&mut self, path: &str, origin: Origin) {
        let element = Some(self.id(path));
        self.ui.act(Action {
            element,
            kind: ActionKind::Press,
            origin,
        });
    }

    fn typed(&mut self, text: &str) {
        self.ui
            .key(&key(Key::Character(text.to_owned()), Some(text)));
    }

    fn number(&self, path: &str) -> String {
        let meaning = self.ui.meaning_of(self.id(path)).expect("shown");
        meaning.value.expect("a value")
    }
}

fn key(logical: Key, text: Option<&str>) -> KeyEvent {
    KeyEvent {
        physical: KeyCode::Unidentified,
        logical,
        text: text.map(str::to_owned),
        state: ButtonState::Pressed,
        repeat: false,
    }
}

/// A terminal that commits each key at once: it says nothing of a text under way.
#[derive(Clone, Debug, PartialEq)]
struct Terminal;

static TERMINAL: KindSpec = KindSpec::new("test.terminal").focus();

impl Behaviour for Terminal {
    type State = String;
    const KIND: &'static KindSpec = &TERMINAL;

    fn mount(&self, _: &mut MountCx<'_>) -> String {
        String::new()
    }

    fn draw(&self, state: &String, cx: &mut DrawCx<'_>) {
        let style = cx.text_style().clone();
        let layout = cx.lay_out(state, &style, TextBounds::default());
        let color = cx.text_look().color;
        cx.text([0.0; 2], layout, color);
    }

    fn input(
        &self,
        state: &mut Lent<'_, String>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match event {
            Event::Key(KeyEvent {
                text: Some(text), ..
            }) => {
                state.push_str(text);
                cx.committed(FieldValue::Text(text.clone()));
                Handled::Yes
            }
            _ => Handled::No,
        }
    }

    fn meaning(&self, state: &String, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Group);
        cx.value(state.clone());
    }
}

/// Has a press of *Share* open a dialog by `way`, whose one button takes a press.
fn shares_by(app: &mut App, way: &str) {
    let share = app.id("share");
    let opened = app.signals.clone();
    opened.enter(|| {
        let asked = signals::signal(0);
        let way = way.to_owned();
        let doubled = signals::memo(move || asked.get() * 2);
        let through_memo = way == "a memo";
        let (sender, receiver) = signals::channel::<()>();
        if way == "a message" {
            signals::spawn(receiver.each(move |()| asked.set(1)));
        }
        signals::on_press(share, move |_| match &*way {
            "a signal" | "a memo" => asked.set(1),
            "a task" => signals::spawn(async move { asked.set(1) }),
            "a timer" => signals::spawn(async move {
                signals::sleep(Duration::from_millis(50)).await;
                asked.set(1);
            }),
            "a message" => sender.by(signals::cause()).send(()),
            other => unreachable!("{other}"),
        });
        signals::effect(move |ui| {
            let asked = if through_memo {
                doubled.get()
            } else {
                asked.get()
            };
            if asked == 0 {
                return;
            }
            let settings = RootSettings {
                modal: true,
                ..RootSettings::on(TargetId::MAIN)
            };
            let dialog = ui.add_root("dialog", settings, |s| s);
            ui.build(dialog, 1, |children| {
                children.add("send", button("Send").style(sized), |_| {});
            });
        });
    });
}

/// The presses that the person's next Enter gives.
fn next_enter(app: &mut App) -> usize {
    app.ui.take_actions();
    app.ui.key(&key(Key::Named(NamedKey::Enter), None));
    let actions = app.ui.take_actions().into_iter();
    actions
        .filter(|action| action.kind == ActionKind::Press)
        .count()
}

const WAYS: [&str; 5] = ["a signal", "a memo", "a task", "a timer", "a message"];

/// Rule 1.
#[test]
fn a_dialog_that_an_agent_opened_takes_no_focus_whatever_woke_it() {
    for way in WAYS {
        let mut app = App::new();
        shares_by(&mut app, way);
        app.press("share", AGENT);
        for _ in 0..4 {
            app.after(Duration::from_millis(300));
        }
        let send = app.ui.element_by_path("dialog/send").expect(way);
        assert_ne!(app.ui.focus(), Some(send), "by {way}");
        assert_eq!(next_enter(&mut app), 0, "by {way}");
        assert_ne!(app.ui.focus(), Some(send), "by {way}, after a key");
    }
}

/// Rule 1's other side: what the person opened is theirs.
#[test]
fn a_dialog_that_the_person_opened_takes_the_focus_whatever_woke_it() {
    for way in WAYS {
        let mut app = App::new();
        shares_by(&mut app, way);
        app.ui.set_focus(Some(app.id("share")));
        app.ui.key(&key(Key::Named(NamedKey::Enter), None));
        for _ in 0..4 {
            app.after(Duration::from_millis(300));
        }
        let send = app.ui.element_by_path("dialog/send").expect(way);
        assert_eq!(app.ui.focus(), Some(send), "by {way}");
        assert_eq!(next_enter(&mut app), 1, "by {way}");
    }
}

/// Rule 1: of several causes, the least trusted, in whichever order they came.
#[test]
fn what_several_woke_takes_the_least_trusted_cause() {
    for order in [
        [Origin::Person, AGENT],
        [AGENT, Origin::Person],
        [Origin::Program, AGENT],
    ] {
        let mut app = App::new();
        let seen = Rc::new(Cell::new(Origin::Person));
        let signals = app.signals.clone();
        let (a, b) = signals.enter(|| {
            let (a, b) = (signals::signal(0), signals::signal(0));
            let seen = Rc::clone(&seen);
            signals::effect(move |_| {
                a.get();
                b.get();
                seen.set(signals::cause());
            });
            (a, b)
        });
        app.after(Duration::ZERO);
        for (signal, cause) in [a, b].into_iter().zip(order) {
            signals.caused_by(cause, || signal.set(1));
        }
        app.after(Duration::ZERO);
        assert_eq!(seen.get(), AGENT, "{order:?}");
        signals.caused_by(Origin::Person, || a.set(2));
        app.after(Duration::ZERO);
        assert_eq!(seen.get(), Origin::Person, "the next change's own");
    }
}

/// Rule 1: a binding that the person's change woke, and that reads then what an agent wrote
/// meanwhile, followed no change of the agent's; nor did one that never ran.
#[test]
fn what_reads_an_agent_s_write_for_the_first_time_is_the_agent_s() {
    let mut app = App::new();
    let signals = app.signals.clone();
    let seen = Rc::new(Cell::new(Origin::Person));
    let (person_s, agent_s) = signals.enter(|| {
        let (person_s, agent_s) = (signals::signal(0), signals::signal(0));
        let seen = Rc::clone(&seen);
        signals::effect(move |_| {
            if person_s.get() > 0 {
                agent_s.get();
            }
            seen.set(signals::cause());
        });
        (person_s, agent_s)
    });
    app.after(Duration::ZERO);
    signals.caused_by(AGENT, || agent_s.set(1));
    signals.caused_by(Origin::Person, || person_s.set(1));
    app.after(Duration::ZERO);
    assert_eq!(seen.get(), AGENT);
}

/// Rule 1: what the person did in the same frame as an agent stays the person's.
#[test]
fn an_agent_s_press_takes_nothing_from_the_person_s_of_the_same_frame() {
    let mut app = App::new();
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (share, signals) = (app.id("share"), app.signals.clone());
    signals.enter(|| {
        let pressed = signals::signal(0);
        signals::on_press(share, move |_| pressed.update(|times| *times += 1));
        let seen = Rc::clone(&seen);
        signals::effect(move |ui| {
            pressed.get();
            ui.as_origin(signals::cause(), |_| {});
            seen.borrow_mut().push(signals::cause());
        });
    });
    app.after(Duration::ZERO);
    seen.borrow_mut().clear();
    for origin in [AGENT, Origin::Person, AGENT] {
        app.press("share", origin);
    }
    app.after(Duration::ZERO);
    assert_eq!(*seen.borrow(), [AGENT, Origin::Person, AGENT]);
}

/// Rule 2.
#[test]
fn an_action_is_the_person_s_unless_declared_for_agents() {
    let mut app = App::new();
    let knob = app.id("knob");
    let ask = |app: &mut App, name: &str| app.ui.as_origin(AGENT, |ui| ui.ask(knob, name));
    assert_eq!(ask(&mut app, "increase"), Ok(()));
    assert_eq!(app.number("knob"), "6");
    assert_eq!(ask(&mut app, "reset"), Err(Refused::ThePersons));
    assert_eq!(ask(&mut app, "explode"), Err(Refused::Unknown));
    assert_eq!(app.number("knob"), "6");
    // A screen reader acts for the person.
    assert_eq!(app.ui.ask(knob, "reset"), Ok(()));
    assert_eq!(app.number("knob"), "0");
}

/// Rule 3.
#[test]
fn what_is_guarded_is_the_person_s_alone() {
    let mut app = App::new();
    let knob = app.id("guarded/knob");
    app.ui.as_origin(AGENT, |ui| {
        assert_eq!(ui.ask(knob, "increase"), Err(Refused::ThePersons));
        assert!(!ui.set_value(knob, "9"));
        ui.set_focus(Some(knob));
    });
    assert_eq!(app.ui.focus(), None);
    assert_eq!(app.number("guarded/knob"), "5");
    assert_eq!(app.ui.ask(knob, "increase"), Ok(()), "the person's");
    assert_eq!(app.number("guarded/knob"), "6");
}

/// Rule 4: judged by the tree, whatever the widget says of itself.
#[test]
fn while_the_person_types_an_agent_changes_nothing_in_that_window() {
    for typed_in in ["field", "terminal", "composing"] {
        let mut app = App::new();
        let path = if typed_in == "terminal" {
            "terminal"
        } else {
            "field"
        };
        app.ui.set_focus(Some(app.id(path)));
        if typed_in == "composing" {
            app.ui.ime(&Ime::Preedit {
                text: "に".to_owned(),
                cursor: None,
            });
        } else {
            app.typed("a");
        }
        app.after(Duration::from_millis(16));
        let knob = app.id("knob");
        let by_agent = |app: &mut App| {
            app.ui.as_origin(AGENT, |ui| {
                let asked = ui.ask(knob, "increase");
                ui.set_value(knob, "9");
                ui.set_focus(Some(knob));
                asked
            })
        };
        assert_eq!(by_agent(&mut app), Err(Refused::PersonTyping), "{typed_in}");
        assert_eq!(app.number("knob"), "5", "{typed_in}");
        assert_eq!(app.ui.focus(), Some(app.id(path)), "{typed_in}");
        // Five seconds on, only what is still under way keeps it out.
        app.after(Duration::from_secs(5));
        let done = by_agent(&mut app);
        if typed_in == "terminal" {
            assert_eq!(done, Ok(()), "a terminal keeps nobody out for ever");
        } else {
            assert_eq!(done, Err(Refused::PersonTyping), "{typed_in}");
        }
        // A field says itself when the person is done: nothing more to wait for.
        if typed_in == "field" {
            app.ui.key(&key(Key::Named(NamedKey::Enter), Some("\r")));
            assert_eq!(by_agent(&mut app), Ok(()));
        }
    }
}

/// Rule 5: what a widget in good faith draws, means and copies of a secret.
#[test]
fn a_secret_shows_its_mask_alone() {
    let mut app = App::new();
    app.ui.build(app.root, 1, |children| {
        children.add("secret", field::secret_field("hunter22"), |_| {});
    });
    app.after(Duration::ZERO);
    let secret = app.id("secret");
    let meaning = app.ui.meaning_of(secret).expect("shown");
    assert_eq!(meaning.value.as_deref(), Some("••••••••"));
    assert_eq!(app.ui.field_runs(secret), None);
}

/// Rule 5: one that forgets is caught by the check that its author runs.
#[test]
#[should_panic(expected = "draws its secret")]
fn a_widget_that_draws_its_secret_is_caught_by_the_check() {
    let mut app = App::new();
    app.ui.build(app.root, 1, |children| {
        children.add("leaky", Element::behaviour(leaky::Leaky), |_| {});
    });
    app.after(Duration::ZERO);
}

/// Rule 6.
#[test]
fn an_agent_acts_on_what_it_read() {
    let mut app = App::new();
    let knob = app.id("knob");
    let read = app.ui.read_mark(knob).expect("shown");
    let ask = |app: &mut App, read| {
        app.ui.as_origin(AGENT, |ui| {
            ui.as_read(knob, read, |ui| ui.ask(knob, "increase"))
        })
    };
    // The pointer and the focus change nothing of what it read.
    app.ui.set_focus(Some(knob));
    assert_eq!(ask(&mut app, read), Ok(Ok(())));
    assert_eq!(ask(&mut app, read), Err(Refused::Changed), "it moved since");
    let read = app.ui.read_mark(knob).expect("shown");
    // The same number, of another entity.
    app.ui.build(app.root, 1, |children| {
        let other = Element::from(knob_again(5.0))
            .style(sized)
            .value_of("other");
        children.add("knob", other, |_| {});
    });
    assert_eq!(app.number("knob"), "6", "the same number");
    assert_eq!(ask(&mut app, read), Err(Refused::Changed));
}

fn knob_again(value: f64) -> Knob {
    knob(value)
}

/// A prompt greys any element that takes a press, one written out of uwui too.
#[test]
fn a_prompt_greys_a_foreign_button_for_its_first_half_second() {
    let mut app = App::new();
    let settings = RootSettings {
        person: true,
        modal: true,
        ..RootSettings::on(TargetId::MAIN)
    };
    let prompt = app.ui.add_root("prompt", settings, |s| s);
    let mut allow = None;
    app.ui.build(prompt, 1, |children| {
        allow = Some(children.add("allow", button("Allow").style(sized), |_| {}));
    });
    let allow = allow.expect("built");
    app.after(Duration::ZERO);
    assert!(app.ui.state(allow).expect("there").disabled);
    app.after(PERSON_ROOT_DELAY);
    app.after(Duration::from_millis(8));
    assert!(!app.ui.state(allow).expect("there").disabled);
}

mod leaky {
    use std::borrow::Cow;

    use uwui::behaviour::{LaidCx, ShownText, Text, TextEdit, TextView};

    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Leaky;

    static KIND: KindSpec = KindSpec::new("test.leaky").focus().text::<Leaky>();

    impl Behaviour for Leaky {
        type State = String;
        const KIND: &'static KindSpec = &KIND;

        fn mount(&self, _: &mut MountCx<'_>) -> String {
            "hunter22".to_owned()
        }

        fn draw(&self, state: &String, cx: &mut DrawCx<'_>) {
            let style = cx.text_style().clone();
            let layout = cx.lay_out(state, &style, TextBounds::default());
            let color = cx.text_look().color;
            cx.text([0.0; 2], layout, color);
        }

        fn meaning(&self, _: &String, _: &mut MeaningCx<'_>) {}

        fn act(
            &self,
            _: &mut Lent<'_, String>,
            _: &Act<'_>,
            _: &mut ActCx<'_>,
        ) -> Result<(), Refused> {
            Ok(())
        }
    }

    impl Text for Leaky {
        fn text<'a>(&self, state: &'a String) -> TextView<'a> {
            TextView {
                text: Cow::Borrowed(state),
                anchor: 0,
                focus: 0,
                composition: None,
                secret: true,
                multiline: false,
                uncommitted: false,
            }
        }

        fn shown(&self, state: &String, cx: &mut LaidCx<'_>) -> ShownText {
            let style = cx.text_style().clone();
            ShownText {
                layout: cx.lay_out(state, &style, TextBounds::default()),
                origin: [0.0; 2],
                caret: uwui::Rect::default(),
            }
        }

        fn edit(&self, _: &mut Lent<'_, String>, _: &TextEdit<'_>, _: &mut ActCx<'_>) -> bool {
            false
        }
    }
}
