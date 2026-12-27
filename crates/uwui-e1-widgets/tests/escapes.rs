//! Widgets written outside uwui, in good faith or carelessly, that would escape a rule of part 2 of
//! the contract.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::task::Waker;
use std::time::Duration;

use slime_input::{ButtonState, Ime, Key, KeyCode, KeyEvent, NamedKey};
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, DrawCx, Event, Handled, InputCx, KindSpec, LaidCx, LayOut,
    Lent, MeaningCx, MountCx, Refused, ShownText, Text, TextEdit, TextView, World,
};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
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

struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    at: Instant,
    built: u64,
}

fn knob() -> Element {
    let knob = Knob {
        name: "Gain".to_owned(),
        value: 5.0,
        range: ValueRange {
            min: 0.0,
            max: 10.0,
            step: 1.0,
        },
    };
    Element::from(knob).style(sized)
}

impl App {
    /// An interface of a knob and what `build` adds, its graph of signals entered for both.
    fn new(build: impl FnOnce(&mut uwui::tree::Children<'_>)) -> Self {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([800, 600], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let signals = Signals::new(Waker::noop().clone());
        let mut app = Self {
            ui,
            signals,
            root,
            at: SHOWN,
            built: 0,
        };
        app.build(Origin::Person, build);
        app.after(Duration::ZERO);
        app.after(PERSON_ROOT_DELAY);
        app
    }

    /// Builds the knob, *Share* and what `build` adds, in the name of `by`.
    fn build(&mut self, by: Origin, build: impl FnOnce(&mut uwui::tree::Children<'_>)) {
        self.built += 1;
        let (root, built, ui) = (self.root, self.built, &mut self.ui);
        self.signals.enter(|| {
            ui.as_origin(by, |ui| {
                ui.build(root, built, |children| {
                    children.add("knob", knob(), |_| {});
                    children.add("share", button("Share").style(sized), |_| {});
                    build(children);
                });
            });
        });
    }

    /// A frame `later` than the last, as a host that enters the graph around it gives it.
    fn after(&mut self, later: Duration) {
        self.at = self.at + later;
        self.ui
            .set_frame_shown(TargetId::MAIN, FrameShown::simulated(self.at));
        self.signals.dispatch(&mut self.ui);
        self.signals.update(&mut self.ui, self.at);
        let ui = &mut self.ui;
        self.signals.enter(|| ui.frame(TargetId::MAIN));
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{path}"))
            .expect("there")
    }

    /// An agent asks `path` for `name`, as a carrier that enters the graph asks it.
    fn asked_by_agent(&mut self, path: &str, name: &str) -> Result<(), Refused> {
        let id = self.id(path);
        let ui = &mut self.ui;
        self.signals
            .enter(|| ui.as_origin(AGENT, |ui| ui.ask(id, name)))
    }

    fn typed(&mut self, text: &str) {
        self.ui
            .key(&key(Key::Character(text.to_owned()), Some(text)));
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

/// Opens a modal dialog of one button, *Send*, once `open` is set.
fn dialog_once(signals: &Signals, open: Signal<bool>) {
    signals.enter(|| {
        signals::effect(move |ui| {
            if !open.get() {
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
    app.ui.key(&key(Key::Named(NamedKey::Enter), Some("\r")));
    let actions = app.ui.take_actions().into_iter();
    actions
        .filter(|action| action.kind == ActionKind::Press)
        .count()
}

macro_rules! plain {
    ($state:ty) => {
        fn draw(&self, _: &$state, _: &mut DrawCx<'_>) {}
        fn meaning(&self, _: &$state, cx: &mut MeaningCx<'_>) {
            cx.role(Role::Button);
        }
    };
}

// Rule 1, a widget bound to a signal both ways: its action writes it.

#[derive(Clone, Debug, PartialEq)]
struct Opener {
    open: Signal<bool>,
}

static OPENER: KindSpec = KindSpec::new("review.opener")
    .focus()
    .acts(&[ActSpec::for_agents("open")]);

impl Behaviour for Opener {
    type State = ();
    const KIND: &'static KindSpec = &OPENER;
    fn mount(&self, _: &mut MountCx<'_>) {}
    plain!(());
    fn act(&self, _: &mut Lent<'_, ()>, _: &Act<'_>, _: &mut ActCx<'_>) -> Result<(), Refused> {
        self.open.set(true);
        Ok(())
    }
}

#[test]
fn rule_1_a_dialog_that_an_agent_opens_by_a_widget_bound_to_a_signal_takes_no_focus() {
    let mut app = App::new(|_| {});
    let open = app.signals.enter(|| signals::signal(false));
    dialog_once(&app.signals, open);
    app.build(Origin::Program, |children| {
        children.add(
            "opener",
            Element::behaviour(Opener { open }).style(sized),
            |_| {},
        );
    });
    app.after(Duration::ZERO);
    assert_eq!(app.asked_by_agent("opener", "open"), Ok(()));
    app.after(Duration::from_millis(16));
    let send = app.ui.element_by_path("dialog/send").expect("open");
    let focused = app.ui.focus() == Some(send);
    let presses = next_enter(&mut app);
    assert!(
        !focused && presses == 0,
        "the agent's dialog has the focus: {focused}; the person's next Enter presses Send {presses} time(s)"
    );
}

// Rule 1, a widget that tells its value a moment after its last change: it asks to be woken.

#[derive(Clone, Debug, PartialEq)]
struct Debounced;

static DEBOUNCED: KindSpec = KindSpec::new("review.debounced")
    .focus()
    .acts(&[ActSpec::for_agents("increase"), ActSpec::new("set_value")]);

impl Behaviour for Debounced {
    type State = f64;
    const KIND: &'static KindSpec = &DEBOUNCED;
    fn mount(&self, _: &mut MountCx<'_>) -> f64 {
        0.0
    }
    plain!(f64);
    fn act(
        &self,
        state: &mut Lent<'_, f64>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        match act {
            Act::Named("increase") => {
                **state += 1.0;
                let at = cx.now() + Duration::from_millis(200);
                cx.wake_at(at);
                Ok(())
            }
            Act::SetValue(_) => {
                cx.changed(FieldValue::Text("set by the person alone".to_owned()));
                Ok(())
            }
            _ => Err(Refused::Unknown),
        }
    }
    fn input(&self, state: &mut Lent<'_, f64>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        if let Event::Woken = event {
            cx.committed(FieldValue::Number(**state));
            cx.set_value("9");
            cx.take_focus();
        }
        Handled::Yes
    }
}

#[test]
fn rule_1_what_a_widget_does_once_woken_after_an_agent_s_act_is_the_agent_s() {
    let mut app = App::new(|children| {
        children.add(
            "debounced",
            Element::behaviour(Debounced).style(sized),
            |_| {},
        );
    });
    assert_eq!(app.asked_by_agent("debounced", "increase"), Ok(()));
    app.ui.take_actions();
    let said = Rc::new(RefCell::new(Vec::new()));
    let (heard, id) = (Rc::clone(&said), app.id("debounced"));
    app.signals.enter(|| {
        signals::on_action(id, move |_, action| {
            heard
                .borrow_mut()
                .push((action.kind.clone(), action.origin));
        });
    });
    app.after(Duration::from_millis(300));
    app.after(Duration::from_millis(16));
    let by: Vec<Origin> = said.borrow().iter().map(|(_, by)| *by).collect();
    assert!(
        !by.is_empty() && by.iter().all(|by| *by == AGENT),
        "the program hears {:?}; the focus is on it: {}, given by {:?}",
        said.borrow(),
        app.ui.focus() == Some(id),
        app.ui.focus_given_by()
    );
}

// Rule 2, a press.

#[test]
fn rule_2_a_press_is_open_to_agents_and_carries_their_name() {
    let mut app = App::new(|_| {});
    let share = app.id("share");
    app.ui.act(Action {
        element: Some(share),
        kind: ActionKind::Press,
        origin: AGENT,
    });
    let pressed = app.ui.take_actions();
    assert!(
        matches!(pressed[..], [Action { origin: AGENT, .. }]),
        "{pressed:?}"
    );
}

// Rule 4, a terminal that an input method types in, which it must be a `Text` for.

#[derive(Clone, Debug, PartialEq)]
struct Terminal;

static TERMINAL: KindSpec = KindSpec::new("review.terminal").focus().text::<Terminal>();

#[derive(Debug, Default)]
struct Line {
    text: String,
    composed: String,
}

impl Behaviour for Terminal {
    type State = Line;
    const KIND: &'static KindSpec = &TERMINAL;
    fn mount(&self, _: &mut MountCx<'_>) -> Line {
        Line::default()
    }
    fn draw(&self, _: &Line, _: &mut DrawCx<'_>) {}
    fn meaning(&self, _: &Line, cx: &mut MeaningCx<'_>) {
        cx.role(Role::TextInput);
    }
    fn input(
        &self,
        state: &mut Lent<'_, Line>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match event {
            Event::Key(KeyEvent {
                text: Some(text), ..
            }) => {
                state.text.push_str(text);
                cx.committed(FieldValue::Text(text.clone()));
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Text for Terminal {
    fn text<'a>(&self, state: &'a Line) -> TextView<'a> {
        let end = state.text.len();
        TextView {
            text: Cow::Owned(format!("{}{}", state.text, state.composed)),
            anchor: end,
            focus: end,
            composition: (!state.composed.is_empty()).then(|| end..end + state.composed.len()),
            secret: false,
            multiline: false,
            uncommitted: false,
        }
    }
    fn shown(&self, state: &Line, cx: &mut LaidCx<'_>) -> ShownText {
        let style = cx.text_style().clone();
        ShownText {
            layout: cx.lay_out(&state.text, &style, TextBounds::default()),
            origin: [0.0; 2],
            caret: uwui::Rect::default(),
        }
    }
    fn edit(&self, state: &mut Lent<'_, Line>, edit: &TextEdit<'_>, cx: &mut ActCx<'_>) -> bool {
        match edit {
            TextEdit::Compose { text, .. } => {
                state.composed = (*text).to_owned();
                false
            }
            TextEdit::Insert(text) => {
                state.composed.clear();
                state.text.push_str(text);
                cx.committed(FieldValue::Text((*text).to_owned()));
                true
            }
            _ => false,
        }
    }
}

fn agent_acts_while(app: &mut App) -> (Result<(), Refused>, bool) {
    let before = app.ui.focus();
    let asked = app.asked_by_agent("knob", "increase");
    let knob = app.id("knob");
    app.ui.as_origin(AGENT, |ui| ui.set_focus(Some(knob)));
    (asked, app.ui.focus() == before)
}

#[test]
fn rule_4_a_terminal_typed_in_by_the_keys_keeps_agents_out() {
    let mut app = App::new(|children| {
        children.add(
            "terminal",
            Element::behaviour(Terminal).style(sized),
            |_| {},
        );
    });
    app.ui.set_focus(Some(app.id("terminal")));
    app.typed("a");
    app.after(Duration::from_millis(16));
    let (asked, kept) = agent_acts_while(&mut app);
    assert_eq!((asked, kept), (Err(Refused::PersonTyping), true));
}

#[test]
fn rule_4_a_terminal_typed_in_by_an_input_method_keeps_agents_out() {
    let mut app = App::new(|children| {
        children.add(
            "terminal",
            Element::behaviour(Terminal).style(sized),
            |_| {},
        );
    });
    app.ui.set_focus(Some(app.id("terminal")));
    app.ui.ime(&Ime::Preedit {
        text: "に".to_owned(),
        cursor: None,
    });
    app.ui.ime(&Ime::Commit("日".to_owned()));
    let told = app.ui.take_actions();
    assert!(
        matches!(&told[..], [Action { kind: ActionKind::Committed(FieldValue::Text(text)), .. }] if text == "日"),
        "{told:?}"
    );
    app.after(Duration::from_millis(16));
    let (asked, kept) = agent_acts_while(&mut app);
    assert_eq!(
        (asked, kept),
        (Err(Refused::PersonTyping), true),
        "what the agent was told, and whether the terminal kept the focus"
    );
}

// Rule 4, one that takes the characters and says that it did not.

#[derive(Clone, Debug, PartialEq)]
struct Careless;

static CARELESS: KindSpec = KindSpec::new("review.careless").focus();

impl Behaviour for Careless {
    type State = String;
    const KIND: &'static KindSpec = &CARELESS;
    fn mount(&self, _: &mut MountCx<'_>) -> String {
        String::new()
    }
    plain!(String);
    fn input(
        &self,
        state: &mut Lent<'_, String>,
        event: &Event<'_>,
        _: &mut InputCx<'_>,
    ) -> Handled {
        if let Event::Key(KeyEvent {
            text: Some(text), ..
        }) = event
        {
            state.push_str(text);
        }
        Handled::No
    }
}

#[test]
fn rule_4_a_widget_that_takes_characters_and_says_no_keeps_agents_out() {
    let mut app = App::new(|children| {
        children.add(
            "careless",
            Element::behaviour(Careless).style(sized),
            |_| {},
        );
    });
    app.ui.set_focus(Some(app.id("careless")));
    app.typed("a");
    let (asked, kept) = agent_acts_while(&mut app);
    assert_eq!((asked, kept), (Err(Refused::PersonTyping), true));
}

// Rule 4's other side: what is no typing keeps no agent out.

#[test]
fn rule_4_a_key_that_types_nothing_keeps_no_agent_out() {
    let mut out = Vec::new();
    for (name, logical, text) in [
        ("Tab", NamedKey::Tab, "\t"),
        ("Enter on a button", NamedKey::Enter, "\r"),
        ("Space on a button", NamedKey::Space, " "),
    ] {
        let mut app = App::new(|_| {});
        app.ui.set_focus(Some(app.id("share")));
        app.ui.key(&key(Key::Named(logical), Some(text)));
        app.after(Duration::from_secs(4));
        let asked = app.asked_by_agent("knob", "increase");
        if asked != Ok(()) {
            out.push((name, asked));
        }
    }
    assert!(out.is_empty(), "four seconds later: {out:?}");
}

// Part 5, a widget that reads a signal past its context.

#[derive(Clone, Debug, PartialEq)]
struct Peeks(Signal<u32>);

static PEEKS: KindSpec = KindSpec::new("review.peeks");

impl Behaviour for Peeks {
    type State = ();
    const KIND: &'static KindSpec = &PEEKS;
    fn mount(&self, _: &mut MountCx<'_>) {}
    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Group);
        cx.value(self.0.get().to_string());
    }
}

// Part 1: "It reaches no other element".

#[derive(Clone, Debug, PartialEq)]
struct Reaches(ElementId);

static REACHES: KindSpec = KindSpec::new("review.reaches")
    .focus()
    .acts(&[ActSpec::for_agents("go")]);

impl Behaviour for Reaches {
    type State = ();
    const KIND: &'static KindSpec = &REACHES;
    fn mount(&self, _: &mut MountCx<'_>) {}
    plain!(());
    fn act(&self, _: &mut Lent<'_, ()>, _: &Act<'_>, _: &mut ActCx<'_>) -> Result<(), Refused> {
        let other = self.0;
        signals::effect(move |ui| {
            let _ = ui.ask(other, "reset");
        });
        Ok(())
    }
}

#[test]
fn part_1_a_behaviour_reaches_no_other_element() {
    let mut app = App::new(|_| {});
    let knob = app.id("knob");
    app.build(Origin::Program, |children| {
        children.add(
            "reaches",
            Element::behaviour(Reaches(knob)).style(sized),
            |_| {},
        );
    });
    app.after(Duration::ZERO);
    // The person's alone, by the knob's kind.
    assert_eq!(
        app.asked_by_agent("knob", "reset"),
        Err(Refused::ThePersons)
    );
    assert_eq!(app.asked_by_agent("reaches", "go"), Ok(()));
    app.after(Duration::from_millis(16));
    let value = app.ui.meaning_of(knob).expect("shown").value;
    assert_eq!(
        value.as_deref(),
        Some("5"),
        "an agent had `reset` run, the person's alone"
    );
}

// Rule 1, across frames: a part mounted later reads an agent's write for the first time.

#[test]
fn rule_1_a_binding_made_later_that_reads_an_agent_s_write_is_the_agent_s() {
    let mut app = App::new(|_| {});
    let open = app.signals.enter(|| signals::signal(false));
    app.signals.caused_by(AGENT, || open.set(true));
    app.after(Duration::from_millis(16));
    // The program mounts, a frame later, the view that shows the dialog.
    dialog_once(&app.signals, open);
    app.after(Duration::from_millis(16));
    let send = app.ui.element_by_path("dialog/send").expect("open");
    let focused = app.ui.focus() == Some(send);
    assert!(
        !focused,
        "the dialog that the agent's write opens has the focus"
    );
}

// What a person typed in a field that an agent's build removes.

#[test]
fn part_1_what_was_typed_in_a_field_that_leaves_is_told_as_the_person_s() {
    let mut app = App::new(|children| {
        children.add("field", field::text_field("").style(sized), |_| {});
    });
    app.ui.set_focus(Some(app.id("field")));
    app.typed("a");
    app.ui.take_actions();
    app.build(AGENT, |_| {});
    let told: Vec<_> = app
        .ui
        .take_actions()
        .into_iter()
        .map(|action| (action.kind, action.origin))
        .collect();
    assert!(
        matches!(&told[..], [(ActionKind::Committed(FieldValue::Text(text)), Origin::Person)] if text == "a"),
        "told: {told:?}"
    );
}

// The same, by the agents' own protocol.

mod protocol {
    use uwui_agent::interface::{Action as AgentAction, Request};
    use uwui_agent::page::Page;

    use super::*;

    /// An agent's action on the element at `path`, as the protocol carries it, by a host that has
    /// entered the graph.
    fn acts(app: &mut App, path: &str, action: AgentAction) -> Result<(), String> {
        let request = Request::Act {
            element: path.to_owned(),
            action,
        };
        let ui = &mut app.ui;
        let answer = app
            .signals
            .enter(|| uwui::agents::answer(ui, &request, 7, Page::new(100, 1 << 20), || false));
        answer.map(|_| ()).map_err(|fault| format!("{fault:?}"))
    }

    fn own(name: &str) -> AgentAction {
        AgentAction::Own {
            name: name.to_owned(),
        }
    }

    #[test]
    fn rule_1_a_dialog_opened_through_a_signal_that_the_widget_writes() {
        let mut app = App::new(|_| {});
        let open = app.signals.enter(|| signals::signal(false));
        dialog_once(&app.signals, open);
        app.build(Origin::Program, |children| {
            children.add(
                "opener",
                Element::behaviour(Opener { open }).style(sized),
                |_| {},
            );
        });
        app.after(Duration::ZERO);
        acts(&mut app, "main/opener", own("open")).expect("done");
        app.after(Duration::from_millis(16));
        let send = app.ui.element_by_path("dialog/send").expect("open");
        let focused = app.ui.focus() == Some(send);
        assert_eq!((focused, next_enter(&mut app)), (false, 0));
    }

    #[test]
    fn rule_1_a_widget_woken_after_an_agents_act() {
        let mut app = App::new(|children| {
            children.add(
                "debounced",
                Element::behaviour(Debounced).style(sized),
                |_| {},
            );
        });
        acts(&mut app, "main/debounced", own("increase")).expect("done");
        app.ui.take_actions();
        app.after(Duration::from_millis(300));
        let told: Vec<_> = app.ui.take_actions();
        assert!(told.iter().all(|action| action.origin == AGENT), "{told:?}");
    }
}

// An action that a handler passes on.

#[test]
fn rule_1_an_action_that_a_handler_passes_on_carries_the_cause_of_what_it_answers() {
    use uwui::declaration::{Actions, Declaration};
    let mut app = App::new(|_| {});
    let erase = Declaration::new("erase", "Erase", "file").described("Erases.");
    app.ui.set_actions(Actions::new([erase]).expect("a set"));
    let share = app.id("share");
    app.signals.enter(|| {
        signals::on_press(share, |ui| {
            let call = ui.actions().bare_call("erase").expect("declared");
            // Its author names an origin, as `Action` asks, and the wrong one.
            ui.act(Action {
                element: None,
                kind: ActionKind::Run(call),
                origin: Origin::Person,
            });
        });
    });
    app.ui.act(Action {
        element: Some(share),
        kind: ActionKind::Press,
        origin: AGENT,
    });
    let left = app.signals.dispatch(&mut app.ui);
    let ran = [left, app.ui.take_actions()].concat();
    assert!(
        ran.iter().all(|action| action.origin == AGENT),
        "an agent's press ran `erase`, the person's alone: {ran:?}"
    );
}

// Part 5: does the check of the tests catch what `signal.get()` leaves stale?

#[test]
#[should_panic(expected = "means otherwise once made again")]
fn part_5_the_check_catches_what_is_read_past_its_context() {
    let mut app = App::new(|_| {});
    app.ui.check_frames(true);
    let count = app.signals.enter(|| signals::signal(1));
    app.build(Origin::Program, |children| {
        children.add(
            "peeks",
            Element::behaviour(Peeks(count)).style(sized),
            |_| {},
        );
    });
    app.after(Duration::ZERO);
    app.signals.enter(|| {
        assert!(
            app.ui
                .meaning_of(app.ui.element_by_path("main/peeks").expect("there"))
                .is_some()
        );
        count.set(2);
    });
    app.after(Duration::from_millis(16));
}

// Rule 6: a value that moves by itself.

#[derive(Clone, Debug, PartialEq)]
struct Song {
    at: u32,
    name: &'static str,
}

static SONG: KindSpec = KindSpec::new("review.song").focus();

impl Behaviour for Song {
    type State = ();
    const KIND: &'static KindSpec = &SONG;
    fn mount(&self, _: &mut MountCx<'_>) {}
    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.name(self.name);
        cx.value(self.at.to_string());
        cx.moves_alone();
    }
}

#[test]
fn rule_6_a_value_that_moves_by_itself_does_not_count() {
    let mut app = App::new(|_| {});
    let song = |at, name| Element::behaviour(Song { at, name }).style(sized);
    let mut mark = |app: &mut App, at, name| {
        app.build(Origin::Program, |children| {
            children.add("song", song(at, name), |_| {});
        });
        app.after(Duration::from_millis(16));
        app.ui.read_mark(app.id("song")).expect("shown")
    };
    let first = mark(&mut app, 1, "One");
    assert_eq!(mark(&mut app, 2, "One"), first);
    assert_ne!(mark(&mut app, 2, "Two"), first);
}

// What is made or handled in an agent's name.

/// Whether the dialog, open, has the focus.
fn dialog_focused(app: &App) -> bool {
    let send = app.ui.element_by_path("dialog/send").expect("open");
    app.ui.focus() == Some(send)
}

#[test]
fn rule_1_an_effect_that_an_agent_makes_is_the_agent_s() {
    let mut app = App::new(|_| {});
    let open = app.signals.enter(|| signals::signal(true));
    let signals = app.signals.clone();
    signals.caused_by(AGENT, || dialog_once(&signals, open));
    app.after(Duration::from_millis(16));
    assert!(!dialog_focused(&app));
}

#[test]
fn rule_1_a_task_that_an_agent_s_message_reached_stays_the_agent_s() {
    let mut app = App::new(|_| {});
    let open = app.signals.enter(|| signals::signal(false));
    let sender = app.signals.enter(|| {
        let (sender, receiver) = signals::channel::<()>();
        signals::spawn(async move {
            receiver.next().await;
            signals::sleep(Duration::from_millis(50)).await;
            open.set(true);
        });
        sender
    });
    dialog_once(&app.signals, open);
    app.after(Duration::from_millis(16));
    sender.by(AGENT).send(());
    app.after(Duration::from_millis(16));
    app.after(Duration::from_millis(100));
    assert!(!dialog_focused(&app));
}

#[test]
fn rule_4_an_agent_presses_nothing_while_the_person_types() {
    let mut app = App::new(|children| {
        children.add("field", field::text_field("").style(sized), |_| {});
    });
    app.ui.set_focus(Some(app.id("field")));
    app.typed("a");
    app.ui.take_actions();
    let share = app.id("share");
    let press = |app: &mut App, origin| {
        app.ui.act(Action {
            element: Some(share),
            kind: ActionKind::Press,
            origin,
        });
        app.ui.take_actions().len()
    };
    assert_eq!(press(&mut app, AGENT), 0);
    app.ui.key(&key(Key::Named(NamedKey::Enter), Some("\r")));
    app.ui.take_actions();
    assert_eq!(press(&mut app, AGENT), 1, "committed");
}

// Part 3.

static OTHER_OPENER: KindSpec = KindSpec::new("review.opener");

#[test]
fn part_3_two_kinds_of_one_name_are_refused_and_one_declared_twice_is_not() {
    let mut app = App::new(|_| {});
    assert_eq!(app.ui.declare_kinds(&[&OPENER, &OPENER]), Ok(()));
    assert_eq!(app.ui.declare_kinds(&[&OPENER]), Ok(()));
    let twice = app.ui.declare_kinds(&[&OTHER_OPENER]);
    assert_eq!(twice, Err("review.opener"));
}

// Part 1: a call that settles the state ends before any event.

#[derive(Clone, Debug, PartialEq)]
struct Settles(Signal<u32>);

static SETTLES: KindSpec = KindSpec::new("review.settles").focus();

impl Behaviour for Settles {
    type State = u32;
    const KIND: &'static KindSpec = &SETTLES;
    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        0
    }
    plain!(u32);
    fn laid_out(&self, state: &mut Lent<'_, u32>, cx: &mut LaidCx<'_>) {
        **state = cx.read(self.0);
    }
    fn input(&self, state: &mut Lent<'_, u32>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        if let Event::Key(_) = event {
            cx.committed(FieldValue::Number(f64::from(**state)));
        }
        Handled::Yes
    }
}

#[test]
fn part_1_an_event_finds_the_state_settled_without_a_frame_between() {
    let mut app = App::new(|_| {});
    let at = app.signals.enter(|| signals::signal(1));
    app.build(Origin::Program, |children| {
        children.add(
            "settles",
            Element::behaviour(Settles(at)).style(sized),
            |_| {},
        );
    });
    app.after(Duration::ZERO);
    let settles = app.id("settles");
    app.ui.set_focus(Some(settles));
    app.ui.take_actions();
    let signals = app.signals.clone();
    let told = signals.enter(|| {
        at.set(2);
        app.ui.key(&key(Key::Named(NamedKey::ArrowUp), None));
        app.ui.take_actions()
    });
    let kinds: Vec<_> = told.iter().map(|action| &action.kind).collect();
    assert_eq!(kinds, [&ActionKind::Committed(FieldValue::Number(2.0))]);
}
