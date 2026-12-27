//! Rule 1 of the element's contract, the cause of a change, and the guards beside it, tried in each kind of
//! call: `mount`, `given`, `laid_out`, `input`, `act`, `edit`, `unmount`, a task, a timer, a handler,
//! `Rows`, by a widget or a program written in good faith. Where a trial needs it, the same is done first
//! by the person or the program, who must succeed: the trial tells them apart.
//!
//! A test whose name begins by `limit_` holds what the rules do not give, so that a change of it shows.
//! `docs/element-contract.md` states each.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::task::Waker;
use std::time::Duration;

use slime_input::{ButtonState, Ime, Key as Pressed, KeyCode, KeyEvent, NamedKey};
use uwui::Rect;
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx,
    LayOut, Lent, MeaningCx, MountCx, Refused, Rows, ShownText, Text, TextEdit, TextView, World,
};
use uwui::behaviour::{Place, View};
use uwui::declaration::{Actions, Declaration};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::shortcuts::Shortcuts;
use uwui::signals::{self, Signal, Signals};
use uwui::style::{Dimension, StyleBuilder};
use uwui::text::{Fonts, TextBounds};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{
    Children, Element, ElementId, Key, Opens, PERSON_ROOT_DELAY, Role, RootSettings, Ui, ValueRange,
};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::knob::Knob;
use uwui_e1_widgets::list::{self, List};

const AGENT: Origin = Origin::Agent(7);
const SHOWN: Instant = Instant::from_nanos(1_000_000_000);
const FRAME: Duration = Duration::from_millis(16);
/// What the dialog that an agent caused gives: no focus, and nothing under the person's next Enter.
const NOTHING: (bool, usize) = (false, 0);
/// What the person's, or the program's, gives.
const THEIRS: (bool, usize) = (true, 1);

fn sized(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(100.0))
        .height(Dimension::Pixels(40.0))
        .shrink(0.0)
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

struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    at: Instant,
    built: u64,
}

impl App {
    fn new(build: impl FnOnce(&mut Children<'_>)) -> Self {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([800, 600], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let mut app = Self {
            ui,
            signals: Signals::new(Waker::noop().clone()),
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
    fn build(&mut self, by: Origin, build: impl FnOnce(&mut Children<'_>)) {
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

    /// `by` asks `path` for `name`.
    fn asked(&mut self, by: Origin, path: &str, name: &str) -> Result<(), Refused> {
        let id = self.id(path);
        let ui = &mut self.ui;
        self.signals
            .enter(|| ui.as_origin(by, |ui| ui.ask(id, name)))
    }

    /// `by` presses `path`.
    fn press(&mut self, by: Origin, path: &str) {
        let element = Some(self.id(path));
        let ui = &mut self.ui;
        self.signals.enter(|| {
            ui.act(Action {
                element,
                kind: ActionKind::Press,
                origin: by,
            });
        });
    }

    fn key(&mut self, logical: Pressed, text: Option<&str>) {
        let ui = &mut self.ui;
        self.signals.enter(|| ui.key(&key(logical, text)));
    }

    fn typed(&mut self, text: &str) {
        self.key(Pressed::Character(text.to_owned()), Some(text));
    }

    fn signal<T: 'static>(&self, value: T) -> Signal<T> {
        self.signals.enter(|| signals::signal(value))
    }
}

fn key(logical: Pressed, text: Option<&str>) -> KeyEvent {
    KeyEvent {
        physical: KeyCode::Unidentified,
        logical,
        text: text.map(str::to_owned),
        state: ButtonState::Pressed,
        repeat: false,
    }
}

/// An effect of the program's that opens a modal dialog of one button, *Send*, once `open` is set.
fn dialog(open: Signal<bool>) {
    signals::effect(move |ui| {
        if !open.get() || ui.element_by_path("dialog").is_some() {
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
}

fn with_dialog(build: impl FnOnce(&mut Children<'_>)) -> (App, Signal<bool>) {
    let mut app = App::new(build);
    let open = app.signal(false);
    app.signals.enter(|| dialog(open));
    app.after(FRAME);
    (app, open)
}

/// Whether the dialog has the focus, and how many times the person's next Enter presses *Send*.
fn next_key(app: &mut App) -> (bool, usize) {
    let send = app.ui.element_by_path("dialog/send").expect("open");
    let focused = app.ui.focus() == Some(send);
    app.ui.take_actions();
    app.key(Pressed::Named(NamedKey::Enter), Some("\r"));
    let actions = app.ui.take_actions().into_iter();
    let on_send = |action: &Action| action.element == Some(send);
    let presses = actions.filter(on_send);
    let presses = presses.filter(|action| action.kind == ActionKind::Press);
    (focused, presses.count())
}

// One widget that tells the program, by a signal that it was given, in one of its calls.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum In {
    Mount,
    Given,
    LaidOut,
    FocusLost,
    Act,
    Task,
    Timer,
    Unmount,
}

#[derive(Clone, Debug, PartialEq)]
struct Tells {
    open: Signal<bool>,
    within: In,
    given: u32,
}

#[derive(Debug)]
struct Kept {
    given: u32,
    asked: bool,
}

static TELLS: KindSpec = KindSpec::new("ways.tells")
    .focus()
    .acts(&[ActSpec::for_agents("ask")]);

impl Tells {
    fn tell(&self, within: In) {
        if self.within == within {
            self.open.set(true);
        }
    }
}

impl Behaviour for Tells {
    type State = Kept;
    const KIND: &'static KindSpec = &TELLS;
    fn mount(&self, _: &mut MountCx<'_>) -> Kept {
        self.tell(In::Mount);
        Kept {
            given: self.given,
            asked: false,
        }
    }
    fn given(&self, state: &mut Lent<'_, Kept>, _: &mut GivenCx<'_>) {
        if state.given != self.given {
            state.given = self.given;
            self.tell(In::Given);
        }
    }
    fn laid_out(&self, state: &mut Lent<'_, Kept>, _: &mut LaidCx<'_>) {
        if state.asked {
            self.tell(In::LaidOut);
        }
    }
    fn draw(&self, _: &Kept, _: &mut DrawCx<'_>) {}
    fn meaning(&self, _: &Kept, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
    }
    fn input(&self, _: &mut Lent<'_, Kept>, event: &Event<'_>, _: &mut InputCx<'_>) -> Handled {
        if let Event::FocusLost = event {
            self.tell(In::FocusLost);
        }
        Handled::No
    }
    fn act(
        &self,
        state: &mut Lent<'_, Kept>,
        act: &Act<'_>,
        _: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let Act::Named("ask") = act else {
            return Err(Refused::Unknown);
        };
        state.asked = true;
        self.tell(In::Act);
        let open = self.open;
        match self.within {
            In::Task => signals::spawn(async move { open.set(true) }),
            In::Timer => signals::spawn(async move {
                signals::sleep(Duration::from_millis(50)).await;
                open.set(true);
            }),
            _ => {}
        }
        Ok(())
    }
    fn unmount(&self, _: &mut Lent<'_, Kept>, _: &mut ActCx<'_>) {
        self.tell(In::Unmount);
    }
}

fn tells(open: Signal<bool>, within: In, given: u32) -> Element {
    Element::behaviour(Tells {
        open,
        within,
        given,
    })
    .style(sized)
}

/// What `by` has the widget tell from its call `within`, and what the person's next key finds.
fn told_from(by: Origin, within: In) -> (bool, usize) {
    let (mut app, open) = with_dialog(|_| {});
    let give = |app: &mut App, by, given| {
        app.build(by, |children| {
            children.add("tells", tells(open, within, given), |_| {});
        });
    };
    if within != In::Mount {
        give(&mut app, Origin::Person, 1);
        app.after(FRAME);
    }
    match within {
        In::Mount => give(&mut app, by, 1),
        In::Given => give(&mut app, by, 2),
        In::Unmount => app.build(by, |_| {}),
        In::FocusLost => {
            let (it, share) = (app.id("tells"), app.id("share"));
            app.ui.set_focus(Some(it));
            app.after(FRAME);
            let ui = &mut app.ui;
            app.signals
                .enter(|| ui.as_origin(by, |ui| ui.set_focus(Some(share))));
        }
        In::LaidOut | In::Act | In::Task | In::Timer => {
            assert_eq!(app.asked(by, "tells", "ask"), Ok(()));
        }
    }
    for _ in 0..3 {
        app.after(Duration::from_millis(60));
    }
    next_key(&mut app)
}

macro_rules! by_each_call {
    ($($name:ident: $within:ident),+ $(,)?) => {$(
        #[test]
        fn $name() {
            assert_eq!(told_from(Origin::Person, In::$within), THEIRS, "the person's");
            assert_eq!(told_from(AGENT, In::$within), NOTHING, "an agent's");
        }
    )+};
}

by_each_call! {
    a_signal_written_in_mount: Mount,
    a_signal_written_in_given: Given,
    a_signal_written_in_laid_out_of_what_an_act_changed: LaidOut,
    a_signal_written_in_input_as_the_focus_leaves: FocusLost,
    a_signal_written_in_act: Act,
    a_task_made_in_act: Task,
    a_timer_waited_in_a_task_made_in_act: Timer,
    a_signal_written_in_unmount: Unmount,
}

/// The same `mount`, in a build of an effect that an agent's write woke.
#[test]
fn a_signal_written_in_mount_by_an_effect_s_build() {
    let (mut app, open) = with_dialog(|children| {
        children.add_slot("slot", Element::container());
    });
    let (slot, asked) = (app.id("slot"), app.signal(false));
    app.signals.enter(|| {
        let mut revision = 0;
        signals::effect(move |ui| {
            revision += 1;
            let asked = asked.get();
            ui.build(slot, revision, |children| {
                if asked {
                    children.add("tells", tells(open, In::Mount, 1), |_| {});
                }
            });
        });
    });
    app.after(FRAME);
    app.signals.caused_by(AGENT, || asked.set(true));
    for _ in 0..3 {
        app.after(FRAME);
    }
    assert_eq!(next_key(&mut app), NOTHING);
}

/// The same `unmount`, by the agents' protocol alone: *Cancel* closes the layer that holds the widget.
#[test]
fn a_signal_written_in_unmount_as_an_agent_closes_a_layer() {
    use uwui_agent::interface::{Action as AgentAction, Request};
    use uwui_agent::page::Page;
    let (mut app, open) = with_dialog(|_| {});
    app.build(Origin::Person, |children| {
        children.layer("sheet", Opens::top(20.0).focus(), |sheet| {
            sheet.add("tells", tells(open, In::Unmount, 1), |_| {});
        });
    });
    app.after(FRAME);
    assert!(app.ui.element_by_path("sheet/tells").is_some());
    let request = Request::Act {
        element: String::new(),
        action: AgentAction::Cancel,
    };
    let ui = &mut app.ui;
    let answer = app
        .signals
        .enter(|| uwui::agents::answer(ui, &request, 7, Page::new(100, 1 << 20), || false));
    assert!(answer.is_ok(), "{:?}", answer.map(|_| ()));
    assert!(
        app.ui.element_by_path("sheet/tells").is_none(),
        "it is closed"
    );
    app.after(FRAME);
    assert_eq!(next_key(&mut app), NOTHING);
}

// `edit`: a field of search that writes its text in a signal.

#[derive(Clone, Debug, PartialEq)]
struct Search(Signal<bool>);

static SEARCH: KindSpec = KindSpec::new("ways.search").focus().text::<Search>();

impl Behaviour for Search {
    type State = String;
    const KIND: &'static KindSpec = &SEARCH;
    fn mount(&self, _: &mut MountCx<'_>) -> String {
        String::new()
    }
    fn draw(&self, _: &String, _: &mut DrawCx<'_>) {}
    fn meaning(&self, _: &String, cx: &mut MeaningCx<'_>) {
        cx.role(Role::TextInput);
    }
}

impl Text for Search {
    fn text<'a>(&self, state: &'a String) -> TextView<'a> {
        TextView {
            text: Cow::Borrowed(state),
            anchor: state.len(),
            focus: state.len(),
            composition: None,
            secret: false,
            multiline: false,
            uncommitted: false,
        }
    }
    fn shown(&self, state: &String, cx: &mut LaidCx<'_>) -> ShownText {
        let style = cx.text_style().clone();
        ShownText {
            layout: cx.lay_out(state, &style, TextBounds::default()),
            origin: [0.0; 2],
            caret: Rect::default(),
        }
    }
    fn edit(&self, state: &mut Lent<'_, String>, edit: &TextEdit<'_>, _: &mut ActCx<'_>) -> bool {
        if let TextEdit::Replace(text) = edit {
            **state = (*text).to_owned();
            self.0.set(true);
            return true;
        }
        false
    }
}

#[test]
fn a_signal_written_in_edit() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        app.build(Origin::Person, |children| {
            let search = Element::behaviour(Search(open)).style(sized);
            children.add("search", search, |_| {});
        });
        app.after(FRAME);
        let (id, ui) = (app.id("search"), &mut app.ui);
        let done = app
            .signals
            .enter(|| ui.as_origin(by, |ui| ui.restore_typed(id, "sent")));
        assert!(done, "{by:?}");
        app.after(FRAME);
        assert_eq!(next_key(&mut app), expected, "{by:?}");
    }
}

// `input`, woken: an agent's act and the person's key, each asking the same widget's one clock.

#[derive(Clone, Debug, PartialEq)]
struct Debounced(Signal<bool>);

static DEBOUNCED: KindSpec = KindSpec::new("ways.debounced")
    .focus()
    .acts(&[ActSpec::for_agents("ask")]);

impl Behaviour for Debounced {
    type State = bool;
    const KIND: &'static KindSpec = &DEBOUNCED;
    fn mount(&self, _: &mut MountCx<'_>) -> bool {
        false
    }
    fn draw(&self, _: &bool, _: &mut DrawCx<'_>) {}
    fn meaning(&self, _: &bool, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
    }
    fn act(
        &self,
        state: &mut Lent<'_, bool>,
        _: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        **state = true;
        let at = cx.now() + Duration::from_millis(200);
        cx.wake_at(at);
        Ok(())
    }
    fn input(
        &self,
        state: &mut Lent<'_, bool>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match event {
            // A key puts off what waits, as a debounce does.
            Event::Key(_) => {
                let at = cx.now() + Duration::from_millis(200);
                cx.wake_at(at);
            }
            Event::Woken if **state => self.0.set(true),
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

#[test]
fn a_wake_that_an_agent_s_act_asked_and_the_person_s_arrow_put_off() {
    let (mut app, open) = with_dialog(|_| {});
    app.build(Origin::Person, |children| {
        let debounced = Element::behaviour(Debounced(open)).style(sized);
        children.add("debounced", debounced, |_| {});
    });
    app.after(FRAME);
    app.ui.set_focus(Some(app.id("debounced")));
    assert_eq!(app.asked(AGENT, "debounced", "ask"), Ok(()));
    app.after(Duration::from_millis(50));
    app.key(Pressed::Named(NamedKey::ArrowUp), None);
    for _ in 0..3 {
        app.after(Duration::from_millis(150));
    }
    assert_eq!(next_key(&mut app), NOTHING);
}

/// A widget that looks at a signal each second, by its own clock: `mount` asks to be woken.
#[derive(Clone, Debug, PartialEq)]
struct Polls {
    asked: Signal<bool>,
    open: Signal<bool>,
}

static POLLS: KindSpec = KindSpec::new("ways.polls");

impl Behaviour for Polls {
    type State = ();
    const KIND: &'static KindSpec = &POLLS;
    fn mount(&self, cx: &mut MountCx<'_>) {
        let at = cx.now() + Duration::from_secs(1);
        cx.wake_at(at);
    }
    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Label);
    }
    fn input(&self, _: &mut Lent<'_, ()>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        if let Event::Woken = event {
            if cx.read(self.asked) {
                self.open.set(true);
            }
            let at = cx.now() + Duration::from_secs(1);
            cx.wake_at(at);
        }
        Handled::No
    }
}

#[test]
fn an_agent_s_value_read_by_a_widget_at_each_of_its_wakes() {
    let mut found = Vec::new();
    for builds in [Origin::Program, Origin::Person] {
        let (mut app, open) = with_dialog(|_| {});
        let asked = app.signal(false);
        app.build(builds, |children| {
            let polls = Element::behaviour(Polls { asked, open }).style(sized);
            children.add("polls", polls, |_| {});
        });
        for _ in 0..5 {
            app.after(Duration::from_secs(1));
        }
        app.signals.caused_by(AGENT, || asked.set(true));
        for _ in 0..3 {
            app.after(Duration::from_secs(1));
        }
        found.push((builds, next_key(&mut app)));
    }
    let nothing = [(Origin::Program, NOTHING), (Origin::Person, NOTHING)];
    assert_eq!(found, nothing, "by who built the widget");
}

// A handler, that tells a task of the program's by the channel that it was made with.

#[test]
fn a_message_that_a_handler_sends() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        let share = app.id("share");
        app.signals.enter(|| {
            let (sender, receiver) = signals::channel::<()>();
            signals::spawn(receiver.each(move |()| open.set(true)));
            signals::on_press(share, move |_| sender.send(()));
        });
        app.after(FRAME);
        app.press(by, "share");
        for _ in 0..3 {
            app.after(FRAME);
        }
        assert_eq!(next_key(&mut app), expected, "{by:?}");
    }
}

// A task that the person started, a loop that looks at a value each second.

#[test]
fn an_agent_s_value_read_by_a_task_that_the_person_started() {
    for (starts, expected) in [(Origin::Program, NOTHING), (Origin::Person, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        let asked = app.signal(false);
        let share = app.id("share");
        app.signals.enter(|| {
            signals::on_press(share, move |_| {
                signals::spawn(async move {
                    while !asked.get() {
                        signals::sleep(Duration::from_secs(1)).await;
                    }
                    open.set(true);
                });
            });
        });
        app.press(starts, "share");
        for _ in 0..60 {
            app.after(Duration::from_secs(1));
        }
        // A minute later, an agent.
        app.signals.caused_by(AGENT, || asked.set(true));
        for _ in 0..3 {
            app.after(Duration::from_secs(1));
        }
        assert_eq!(next_key(&mut app), expected, "started by {starts:?}");
    }
}

/// Its other side: what the person asked of what an agent wrote before is theirs, however slow.
#[test]
fn a_dialog_that_the_person_asked_by_a_slow_task_on_what_an_agent_wrote_before() {
    let (mut app, open) = with_dialog(|_| {});
    let title = app.signal(String::new());
    app.signals
        .caused_by(AGENT, || title.set("a document".to_owned()));
    app.after(Duration::from_secs(60));
    let share = app.id("share");
    app.signals.enter(|| {
        signals::on_press(share, move |_| {
            signals::spawn(async move {
                signals::sleep(Duration::from_millis(300)).await;
                if !title.get().is_empty() {
                    open.set(true);
                }
            });
        });
    });
    app.press(Origin::Person, "share");
    for _ in 0..3 {
        app.after(Duration::from_millis(200));
    }
    assert_eq!(next_key(&mut app), THEIRS);
}

/// The view that shows what an agent asked is opened later, by the person's press on its tab.
#[test]
fn limit_an_agent_s_old_value_read_by_a_view_that_the_person_opens_is_the_person_s() {
    let mut app = App::new(|_| {});
    let open = app.signal(false);
    app.signals.caused_by(AGENT, || open.set(true));
    app.after(Duration::from_secs(60));
    let share = app.id("share");
    app.signals
        .enter(|| signals::on_press(share, move |_| dialog(open)));
    app.press(Origin::Person, "share");
    app.after(FRAME);
    assert_eq!(next_key(&mut app), THEIRS);
}

#[test]
fn an_agent_s_value_read_through_a_memo_by_the_program_s_timer() {
    let (mut app, open) = with_dialog(|_| {});
    let asked = app.signal(0);
    app.signals.enter(|| {
        let twice = signals::memo(move || asked.get() * 2);
        signals::spawn(async move {
            while twice.get() == 0 {
                signals::sleep(Duration::from_secs(1)).await;
            }
            open.set(true);
        });
    });
    app.after(FRAME);
    app.signals.caused_by(AGENT, || asked.set(1));
    for _ in 0..3 {
        app.after(Duration::from_secs(1));
    }
    assert_eq!(next_key(&mut app), NOTHING);
}

/// A signal made of what an agent wrote, as a composed widget makes its own.
#[test]
fn a_signal_made_in_an_agent_s_name_and_read_by_the_program_later() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        let (asked, tick) = (app.signal(false), app.signal(0));
        app.signals.enter(|| {
            signals::effect(move |_| {
                let mine = signals::signal(asked.get());
                signals::effect(move |_| {
                    if tick.get() > 0 && mine.get() {
                        open.set(true);
                    }
                });
            });
        });
        app.after(FRAME);
        app.signals.caused_by(by, || asked.set(true));
        app.after(FRAME);
        app.after(Duration::from_secs(60));
        app.signals.caused_by(Origin::Program, || tick.set(1));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(next_key(&mut app), expected, "{by:?}");
    }
}

/// An effect that an agent's press makes, which waits for what the program loads.
#[test]
fn an_effect_made_by_an_agent_s_press_that_the_program_wakes_later() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let mut app = App::new(|_| {});
        let loaded = app.signal(false);
        let share = app.id("share");
        app.signals
            .enter(|| signals::on_press(share, move |_| dialog(loaded)));
        app.press(by, "share");
        app.after(FRAME);
        app.after(Duration::from_secs(1));
        app.signals.caused_by(Origin::Program, || loaded.set(true));
        app.after(FRAME);
        assert_eq!(next_key(&mut app), expected, "{by:?}");
    }
}

// A value changed in place: `Signal::update` gives it to be read, and marks it.

#[test]
fn what_the_program_s_timer_takes_from_a_queue_that_an_agent_filled() {
    for (by, expected) in [(Origin::Program, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        let queue = app.signal(VecDeque::<&str>::new());
        app.signals.enter(|| {
            signals::spawn(async move {
                loop {
                    signals::sleep(Duration::from_secs(1)).await;
                    let mut next = None;
                    queue.update(|queue| next = queue.pop_front());
                    if next.is_some() {
                        open.set(true);
                    }
                }
            });
        });
        app.after(FRAME);
        app.signals
            .caused_by(by, || queue.update(|queue| queue.push_back("send?")));
        for _ in 0..3 {
            app.after(Duration::from_secs(1));
        }
        assert_eq!(next_key(&mut app), expected, "{by:?}");
    }
}

#[test]
fn what_the_program_adds_to_a_list_leaves_an_agent_s_entry_the_agent_s() {
    let (mut app, open) = with_dialog(|_| {});
    let notes = app.signal(Vec::<&str>::new());
    app.signals
        .caused_by(AGENT, || notes.update(|notes| notes.push("send?")));
    app.after(FRAME);
    app.signals.caused_by(Origin::Program, || {
        notes.update(|notes| notes.push("saved"))
    });
    app.after(FRAME);
    app.signals.caused_by(Origin::Program, || {
        if notes.with(|notes| notes.contains(&"send?")) {
            open.set(true);
        }
    });
    app.after(FRAME);
    assert_eq!(next_key(&mut app), NOTHING);
}

// The program's own build, called by its host: it acts as who was heard since the last frame.

#[test]
fn a_dialog_declared_by_a_host_s_plain_build_is_whose_press_asked_it() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let mut app = App::new(|_| {});
        let open = app.signal(false);
        let share = app.id("share");
        app.signals
            .enter(|| signals::on_press(share, move |_| open.set(true)));
        app.ui.set_focus(Some(share));
        app.press(by, "share");
        app.after(FRAME);
        let (root, ui) = (app.root, &mut app.ui);
        app.signals.enter(|| {
            ui.build(root, 1000, |children| {
                children.add("knob", knob(), |_| {});
                children.add("share", button("Share").style(sized), |_| {});
                if open.get() {
                    children.layer("dialog", Opens::top(20.0).focus(), |dialog| {
                        dialog.add("send", button("Send").style(sized), |_| {});
                    });
                }
            });
        });
        app.after(FRAME);
        assert_eq!(next_key(&mut app), expected, "{by:?}");
    }
}

/// Part 4's rule, by the same cause: what a sync gives waits while the person types.
#[test]
fn a_text_of_a_sync_s_given_by_a_host_s_plain_build_waits_for_the_person() {
    let mut app = App::new(|children| {
        children.add("field", field::text_field("one").style(sized), |_| {});
    });
    app.ui.set_focus(Some(app.id("field")));
    app.typed("x");
    app.after(FRAME);
    // The program's next turn, where it hears nothing.
    app.ui.take_actions();
    let (root, ui) = (app.root, &mut app.ui);
    app.signals.enter(|| {
        ui.build(root, 1000, |children| {
            children.add("knob", knob(), |_| {});
            children.add("share", button("Share").style(sized), |_| {});
            children.add("field", field::text_field("two").style(sized), |_| {});
        });
    });
    app.after(FRAME);
    let holds = app.ui.field_text(app.id("field")).map(str::to_owned);
    assert_eq!(
        holds.as_deref(),
        Some("onex"),
        "what the person typed stays"
    );
}

// `Rows`: a list that tells the program that a row it kept is there no longer.

#[derive(Clone, Debug, PartialEq)]
struct TellsDropped {
    list: List,
    dropped: Signal<bool>,
}

static TELLS_DROPPED: KindSpec = KindSpec::new("ways.list").focus().rows::<TellsDropped>();

impl Behaviour for TellsDropped {
    type State = list::State;
    const KIND: &'static KindSpec = &TELLS_DROPPED;
    fn mount(&self, cx: &mut MountCx<'_>) -> list::State {
        self.list.mount(cx)
    }
    fn given(&self, state: &mut Lent<'_, list::State>, cx: &mut GivenCx<'_>) {
        self.list.given(state, cx);
    }
    fn draw(&self, state: &list::State, cx: &mut DrawCx<'_>) {
        self.list.draw(state, cx);
    }
    fn meaning(&self, state: &list::State, cx: &mut MeaningCx<'_>) {
        self.list.meaning(state, cx);
    }
}

impl Rows for TellsDropped {
    fn wanted(&self, state: &list::State, view: View, cx: &mut MeaningCx<'_>) -> Vec<Key> {
        self.list.wanted(state, view, cx)
    }
    fn place(
        &self,
        state: &list::State,
        key: &Key,
        room: [f32; 2],
        cx: &mut MeaningCx<'_>,
    ) -> Option<Place> {
        self.list.place(state, key, room, cx)
    }
    fn extent(&self, state: &list::State, room: [f32; 2], cx: &mut MeaningCx<'_>) -> [f64; 2] {
        self.list.extent(state, room, cx)
    }
    fn renamed(&self, state: &mut Lent<'_, list::State>, old: &Key, new: &Key) {
        self.list.renamed(state, old, new);
    }
    fn dropped(&self, state: &mut Lent<'_, list::State>, key: &Key) {
        self.list.dropped(state, key);
        self.dropped.set(true);
    }
}

#[test]
fn a_signal_written_as_a_row_that_an_agent_removed_is_dropped() {
    let (mut app, open) = with_dialog(|_| {});
    let give = |app: &mut App, by, count: usize| {
        let entries: Rc<[Key]> = (0..count).map(|at| Key::from(format!("e{at}"))).collect();
        let given = Rc::clone(&entries);
        app.build(by, |children| {
            let list = List { entries, row: 40.0 };
            let list = Element::behaviour(TellsDropped {
                list,
                dropped: open,
            });
            let list = list.style(|s| {
                s.width(Dimension::Pixels(200.0))
                    .height(Dimension::Pixels(200.0))
                    .shrink(0.0)
            });
            children.add("list", list, |rows| {
                for key in rows.wanted() {
                    if !given.contains(&key) {
                        continue;
                    }
                    rows.add(key, Element::container(), |row| {
                        row.add("done", button("Done").style(sized), |_| {});
                    });
                }
            });
        });
        app.after(FRAME);
    };
    for _ in 0..2 {
        give(&mut app, Origin::Person, 3);
    }
    app.ui.set_focus(Some(app.id("list/e2/done")));
    app.after(FRAME);
    give(&mut app, AGENT, 2);
    let held = app.id("list/e2/done");
    assert!(app.ui.is_gone(held), "kept for the person");
    app.ui.set_focus(Some(app.id("share")));
    for _ in 0..2 {
        app.after(FRAME);
    }
    assert_eq!(next_key(&mut app), NOTHING);
}

/// An agent alone in a window, as in a test that it drives: it gave the focus to a row that a sync
/// removes, and goes on elsewhere.
#[test]
fn an_agent_leaves_a_row_that_a_sync_removed_under_its_own_focus() {
    use uwui_agent::interface::{Action as AgentAction, Request};
    use uwui_agent::page::Page;
    let focuses = |app: &mut App, path: &str| {
        let request = Request::Act {
            element: path.to_owned(),
            action: AgentAction::Focus,
        };
        let ui = &mut app.ui;
        let answer = app
            .signals
            .enter(|| uwui::agents::answer(ui, &request, 7, Page::new(100, 1 << 20), || false));
        answer.map(|_| ()).map_err(|fault| format!("{fault:?}"))
    };
    let mut app = App::new(|_| {});
    let give = |app: &mut App, count: usize| {
        let entries: Rc<[Key]> = (0..count).map(|at| Key::from(format!("e{at}"))).collect();
        let given = Rc::clone(&entries);
        app.build(Origin::Program, |children| {
            let list = Element::from(List { entries, row: 40.0 }).style(|s| {
                s.width(Dimension::Pixels(200.0))
                    .height(Dimension::Pixels(200.0))
                    .shrink(0.0)
            });
            children.add("list", list, |rows| {
                for key in rows.wanted() {
                    if given.contains(&key) {
                        rows.add(key, Element::container(), |row| {
                            row.add("done", button("Done").style(sized), |_| {});
                        });
                    }
                }
            });
        });
        app.after(FRAME);
    };
    for _ in 0..2 {
        give(&mut app, 3);
    }
    assert_eq!(focuses(&mut app, "main/list/e2/done"), Ok(()));
    app.after(FRAME);
    give(&mut app, 2);
    app.after(Duration::from_secs(60));
    assert_eq!(focuses(&mut app, "main/share"), Ok(()), "a minute later");
    assert_eq!(app.ui.focus(), Some(app.id("share")));
}

// The other side: neither the program nor the person is made powerless.

/// A label of a value.
#[derive(Clone, Debug, PartialEq)]
struct Shows(Signal<u32>);

static SHOWS: KindSpec = KindSpec::new("ways.shows");

impl Behaviour for Shows {
    type State = ();
    const KIND: &'static KindSpec = &SHOWS;
    fn mount(&self, _: &mut MountCx<'_>) {}
    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let _ = cx.read(self.0);
    }
    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Label);
    }
}

/// An interface that shows a value written by `by`, a minute ago.
fn shown_a_minute_ago(by: Origin, build: impl Fn(&mut Children<'_>)) -> App {
    let mut app = App::new(&build);
    let value = app.signal(0);
    app.build(Origin::Person, |children| {
        build(children);
        children.add(
            "shows",
            Element::behaviour(Shows(value)).style(sized),
            |_| {},
        );
    });
    app.after(FRAME);
    app.signals.caused_by(by, || value.set(1));
    app.after(FRAME);
    app.after(Duration::from_secs(60));
    app
}

/// Nothing that the program does here reads what the agent wrote: a label alone shows it.
#[test]
fn the_program_s_own_dialog_takes_the_focus_though_a_label_shows_an_agent_s_value() {
    for by in [Origin::Person, AGENT] {
        let mut app = shown_a_minute_ago(by, |_| {});
        let open = app.signal(false);
        app.signals.enter(|| {
            assert_eq!(signals::cause(), Origin::Program, "a value by {by:?}");
            dialog(open);
        });
        app.after(FRAME);
        app.signals.enter(|| open.set(true));
        app.after(FRAME);
        assert_eq!(next_key(&mut app), THEIRS, "a value by {by:?}");
    }
}

/// The same with the cause left unasked: what the person's next key finds.
#[test]
fn the_program_s_own_dialog_a_minute_after_a_label_drew_an_agent_s_value() {
    for by in [Origin::Person, AGENT] {
        let mut app = shown_a_minute_ago(by, |_| {});
        let open = app.signal(false);
        app.signals.enter(|| dialog(open));
        app.after(FRAME);
        app.signals.enter(|| open.set(true));
        app.after(FRAME);
        assert_eq!(next_key(&mut app), THEIRS, "a value by {by:?}");
    }
}

/// A binding of the program's that shows its own value in a guarded control.
#[test]
fn the_program_still_sets_a_guarded_control_though_a_label_shows_an_agent_s_value() {
    for by in [Origin::Person, AGENT] {
        let mut app = shown_a_minute_ago(by, |children| {
            children.add("guard", Element::container().guarded(1), |children| {
                children.add("gain", knob(), |_| {});
            });
        });
        let gain = app.id("guard/gain");
        let measured = app.signal(5);
        let taken = Rc::new(Cell::new(None));
        let said = Rc::clone(&taken);
        app.signals.enter(|| {
            signals::effect(move |ui| {
                said.set(Some(ui.set_value(gain, &measured.get().to_string())));
            });
        });
        app.after(FRAME);
        assert_eq!(taken.get(), Some(true), "a value by {by:?}");
        app.signals.enter(|| measured.set(7));
        app.after(FRAME);
        let value = app.ui.meaning_of(gain).expect("shown").value;
        assert_eq!(value.as_deref(), Some("7"), "a value by {by:?}");
    }
}

/// A task of the program's that looks at a value each second, which an agent wrote once and that the
/// person wrote since.
#[test]
fn limit_a_task_that_read_an_agent_s_value_stays_the_agent_s() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        let count = app.signal(0);
        app.signals.enter(|| {
            signals::spawn(async move {
                while count.get() < 2 {
                    signals::sleep(Duration::from_secs(1)).await;
                }
                open.set(true);
            });
        });
        app.after(FRAME);
        app.signals.caused_by(by, || count.set(1));
        for _ in 0..3 {
            app.after(Duration::from_secs(1));
        }
        app.signals.caused_by(Origin::Person, || count.set(2));
        for _ in 0..3 {
            app.after(Duration::from_secs(1));
        }
        assert_eq!(next_key(&mut app), expected, "first by {by:?}");
    }
}

/// The program and an agent each change a value of their own in one frame; a binding copies each. A
/// minute later the program acts on the copy of its own.
#[test]
fn limit_what_the_program_copies_in_a_frame_where_an_agent_wrote_is_the_agent_s() {
    for (by, expected) in [(Origin::Person, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog(|_| {});
        let (own, other) = (app.signal(false), app.signal(false));
        let (own_copy, other_copy) = (app.signal(false), app.signal(false));
        app.signals.enter(|| {
            signals::effect(move |_| own_copy.set(own.get()));
            signals::effect(move |_| other_copy.set(other.get()));
        });
        app.after(FRAME);
        app.signals.caused_by(Origin::Program, || own.set(true));
        app.signals.caused_by(by, || other.set(true));
        app.after(FRAME);
        app.after(Duration::from_secs(60));
        app.signals.caused_by(Origin::Program, || {
            if own_copy.get() {
                open.set(true);
            }
        });
        app.after(FRAME);
        assert_eq!(next_key(&mut app), expected, "the other by {by:?}");
    }
}

/// An agent fills in a name; the person confirms it as it is; a minute later the program acts on it.
#[test]
fn a_value_that_the_person_wrote_again_the_same_is_the_person_s() {
    for by in [Origin::Person, AGENT] {
        let (mut app, open) = with_dialog(|_| {});
        let name = app.signal("");
        app.signals.caused_by(by, || name.set("Paris"));
        app.after(FRAME);
        app.signals.caused_by(Origin::Person, || name.set("Paris"));
        app.after(FRAME);
        app.after(Duration::from_secs(60));
        app.signals.caused_by(Origin::Program, || {
            if !name.get().is_empty() {
                open.set(true);
            }
        });
        app.after(FRAME);
        assert_eq!(next_key(&mut app), THEIRS, "first by {by:?}");
    }
}

/// A widget bound to a signal both ways, as one of the parts that share it: its key adds one to it.
#[derive(Clone, Debug, PartialEq)]
struct Counts(Signal<u32>);

static COUNTS: KindSpec = KindSpec::new("ways.counts")
    .focus()
    .acts(&[ActSpec::for_agents("more")]);

impl Behaviour for Counts {
    type State = ();
    const KIND: &'static KindSpec = &COUNTS;
    fn mount(&self, _: &mut MountCx<'_>) {}
    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
    }
    fn input(&self, _: &mut Lent<'_, ()>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        if let Event::Key(_) = event {
            let count = cx.read(self.0);
            self.0.set(count + 1);
            return Handled::Yes;
        }
        Handled::No
    }
    fn act(&self, _: &mut Lent<'_, ()>, _: &Act<'_>, cx: &mut ActCx<'_>) -> Result<(), Refused> {
        let count = cx.read(self.0);
        self.0.set(count + 1);
        Ok(())
    }
}

/// An agent counts to one; a minute later the person counts to two, by a key or a screen reader, and
/// that opens the dialog: "What the person does on it is theirs".
#[test]
fn what_the_person_does_with_a_widget_on_a_value_that_an_agent_wrote_is_theirs() {
    let mut found = Vec::new();
    for by_key in [true, false] {
        for by in [Origin::Person, AGENT] {
            let (mut app, open) = with_dialog(|_| {});
            let count = app.signal(0);
            app.build(Origin::Person, |children| {
                let counts = Element::behaviour(Counts(count)).style(sized);
                children.add("counts", counts, |_| {});
            });
            app.signals.enter(|| {
                signals::effect(move |_| {
                    if count.get() == 2 {
                        open.set(true);
                    }
                });
            });
            app.after(FRAME);
            app.ui.set_focus(Some(app.id("counts")));
            assert_eq!(app.asked(by, "counts", "more"), Ok(()));
            app.after(FRAME);
            app.after(Duration::from_secs(60));
            if by_key {
                app.key(Pressed::Named(NamedKey::ArrowUp), None);
            } else {
                assert_eq!(app.asked(Origin::Person, "counts", "more"), Ok(()));
            }
            app.after(FRAME);
            app.after(FRAME);
            found.push((by_key, by, next_key(&mut app)));
        }
    }
    assert!(
        found.iter().all(|(_, _, found)| *found == THEIRS),
        "by a key, who wrote before, what is found: {found:?}"
    );
}

/// A field that saves itself a second after its last change, by [`InputCx::commit`] or at once.
#[derive(Clone, Debug, PartialEq)]
struct Saves {
    asks: bool,
}

#[derive(Debug, Default)]
struct Draft {
    text: String,
    unsaved: bool,
}

static SAVES: KindSpec = KindSpec::new("ways.saves")
    .focus()
    .text::<Saves>()
    .acts(&[ActSpec::for_agents("empty"), ActSpec::new("commit")]);

impl Behaviour for Saves {
    type State = Draft;
    const KIND: &'static KindSpec = &SAVES;
    fn mount(&self, _: &mut MountCx<'_>) -> Draft {
        Draft::default()
    }
    fn draw(&self, _: &Draft, _: &mut DrawCx<'_>) {}
    fn meaning(&self, _: &Draft, cx: &mut MeaningCx<'_>) {
        cx.role(Role::TextInput);
    }
    fn act(
        &self,
        state: &mut Lent<'_, Draft>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        match act {
            Act::Named("empty") => {
                state.text.clear();
                state.unsaved = true;
                let at = cx.now() + Duration::from_secs(1);
                cx.wake_at(at);
            }
            Act::Commit => {
                state.unsaved = false;
                cx.committed(FieldValue::Text(state.text.clone()));
            }
            _ => return Err(Refused::Unknown),
        }
        Ok(())
    }
    fn input(
        &self,
        state: &mut Lent<'_, Draft>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match event {
            Event::Key(KeyEvent {
                text: Some(text), ..
            }) => {
                state.text.push_str(text);
                state.unsaved = true;
                let at = cx.now() + Duration::from_secs(1);
                cx.wake_at(at);
            }
            Event::Woken if state.unsaved && self.asks => cx.commit(),
            Event::Woken if state.unsaved => {
                state.unsaved = false;
                cx.committed(FieldValue::Text(state.text.clone()));
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

impl Text for Saves {
    fn text<'a>(&self, state: &'a Draft) -> TextView<'a> {
        TextView {
            text: Cow::Borrowed(&state.text),
            anchor: state.text.len(),
            focus: state.text.len(),
            composition: None,
            secret: false,
            multiline: false,
            uncommitted: state.unsaved,
        }
    }
    fn shown(&self, state: &Draft, cx: &mut LaidCx<'_>) -> ShownText {
        let style = cx.text_style().clone();
        ShownText {
            layout: cx.lay_out(&state.text, &style, TextBounds::default()),
            origin: [0.0; 2],
            caret: Rect::default(),
        }
    }
    fn edit(&self, _: &mut Lent<'_, Draft>, _: &TextEdit<'_>, _: &mut ActCx<'_>) -> bool {
        false
    }
}

/// An agent empties the field; the person types at once after it: their text is saved as theirs.
#[test]
fn what_the_person_types_just_after_an_agent_s_act_is_saved_as_theirs() {
    for asks in [false, true] {
        let mut app = App::new(|children| {
            let saves = Element::behaviour(Saves { asks }).style(sized);
            children.add("saves", saves, |_| {});
        });
        let saves = app.id("saves");
        let heard = Rc::new(RefCell::new(Vec::new()));
        let said = Rc::clone(&heard);
        app.signals.enter(|| {
            signals::on_action(saves, move |_, action| {
                said.borrow_mut().push((action.kind.clone(), action.origin));
            });
        });
        app.ui.set_focus(Some(saves));
        assert_eq!(app.asked(AGENT, "saves", "empty"), Ok(()));
        app.after(Duration::from_millis(500));
        app.typed("a");
        for _ in 0..4 {
            app.after(Duration::from_millis(500));
        }
        let saved = ActionKind::Committed(FieldValue::Text("a".to_owned()));
        assert_eq!(
            *heard.borrow(),
            [(saved, Origin::Person)],
            "by `commit`: {asks}"
        );
    }
}

/// The person's palette, open while the program refreshes, of itself, a list that also holds what an
/// agent wrote a minute ago; or while an agent puts its own command under the person's Enter.
#[test]
fn the_person_s_enter_runs_the_row_that_they_saw_and_no_other() {
    use uwui_e1_widgets::palette::{Commands, palette};
    for (early, late, expected) in [
        (false, false, Origin::Person),
        (true, false, Origin::Person),
        (false, true, AGENT),
        (true, true, AGENT),
    ] {
        let mut app = App::new(|children| {
            children.add_slot("opener", button("Commands").style(sized));
        });
        let declared =
            |name: &'static str| Declaration::new(name, name, "file").described("Does it.");
        let actions = Actions::new([declared("erase"), declared("open").for_agents()]);
        let actions = actions.expect("a set");
        let erase = actions.bare_call("erase").expect("declared");
        let show = actions.bare_call("open").expect("declared");
        app.ui.set_actions(actions);
        let opener = app.id("opener");
        let (documents, ticks) = (app.signal(Vec::<String>::new()), app.signal(0));
        let first = app.signal(None::<String>);
        let erases = erase.clone();
        app.signals.enter(|| {
            let commands = signals::signal(Commands::new());
            signals::effect(move |_| {
                let mut all = Vec::new();
                all.extend(first.get().map(|name| (name, erases.clone())));
                all.push(("erase".to_owned(), erases.clone()));
                all.push((format!("server {}", ticks.get()), show.clone()));
                all.extend(documents.get().into_iter().map(|name| (name, show.clone())));
                commands.set(all);
            });
            palette(opener, commands);
        });
        app.after(FRAME);
        if early {
            app.signals
                .caused_by(AGENT, || documents.set(vec!["a document".to_owned()]));
        }
        app.after(FRAME);
        app.after(Duration::from_secs(60));

        app.press(Origin::Person, "opener");
        app.after(FRAME);
        app.after(FRAME);
        for letter in ["e", "r"] {
            app.typed(letter);
            app.after(FRAME);
        }
        app.signals.caused_by(Origin::Program, || ticks.set(1));
        app.after(FRAME);
        if late {
            app.signals
                .caused_by(AGENT, || first.set(Some("server backup".to_owned())));
        }
        app.after(FRAME);
        app.key(Pressed::Named(NamedKey::Enter), None);
        let mut ran = app.signals.dispatch(&mut app.ui);
        ran.extend(app.ui.take_actions());
        let ran: Vec<_> = ran
            .into_iter()
            .filter(|action| action.kind == ActionKind::Run(erase.clone()))
            .map(|action| action.origin)
            .collect();
        let expected: &[Origin] = if expected == AGENT { &[] } else { &[expected] };
        assert_eq!(ran, expected, "an agent early: {early}, late: {late}");
    }
}

// Rule 4, a terminal.

#[derive(Clone, Debug, PartialEq)]
struct Terminal;

static TERMINAL: KindSpec = KindSpec::new("ways.terminal").focus().text::<Terminal>();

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
        if let Event::Key(KeyEvent {
            text: Some(text), ..
        }) = event
        {
            state.text.push_str(text);
            cx.committed(FieldValue::Text(text.clone()));
            return Handled::Yes;
        }
        Handled::No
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
            caret: Rect::default(),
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

fn terminal() -> App {
    let mut app = App::new(|children| {
        let terminal = Element::behaviour(Terminal).style(sized);
        children.add("terminal", terminal, |_| {});
    });
    app.ui.set_focus(Some(app.id("terminal")));
    app
}

fn composes(app: &mut App, text: &str) {
    app.ui.ime(&Ime::Preedit {
        text: text.to_owned(),
        cursor: None,
    });
}

#[test]
fn an_agent_waits_for_a_letter_typed_whatever_an_input_method_composes_after_it() {
    let mut accepted = Vec::new();
    for (name, after) in [
        ("nothing", &[][..]),
        ("an empty composition", &[""][..]),
        ("a composition given up", &["n", ""][..]),
    ] {
        let mut app = terminal();
        app.typed("a");
        for text in after {
            composes(&mut app, text);
        }
        app.after(FRAME);
        let asked = app.asked(AGENT, "knob", "increase");
        if asked != Err(Refused::PersonTyping) {
            accepted.push((name, asked));
        }
    }
    assert!(accepted.is_empty(), "16 ms after the letter: {accepted:?}");
}

#[test]
fn an_agent_waits_for_a_text_committed_whatever_an_input_method_composes_after_it() {
    let mut accepted = Vec::new();
    for (name, after) in [
        ("nothing", &[][..]),
        ("an empty composition", &[""][..]),
        ("a composition given up", &["n", ""][..]),
    ] {
        let mut app = terminal();
        app.ui.ime(&Ime::Commit("日".to_owned()));
        for text in after {
            composes(&mut app, text);
        }
        app.after(FRAME);
        let asked = app.asked(AGENT, "knob", "increase");
        if asked != Err(Refused::PersonTyping) {
            accepted.push((name, asked));
        }
    }
    assert!(accepted.is_empty(), "16 ms after the text: {accepted:?}");
}

/// A widget whose agent's action is told a moment later, as a debounced fader's.
#[derive(Clone, Debug, PartialEq)]
struct ToldLater;

static TOLD_LATER: KindSpec = KindSpec::new("ways.told_later")
    .focus()
    .acts(&[ActSpec::for_agents("increase")]);

impl Behaviour for ToldLater {
    type State = f64;
    const KIND: &'static KindSpec = &TOLD_LATER;
    fn mount(&self, _: &mut MountCx<'_>) -> f64 {
        0.0
    }
    fn draw(&self, _: &f64, _: &mut DrawCx<'_>) {}
    fn meaning(&self, state: &f64, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.value(state.to_string());
    }
    fn act(
        &self,
        state: &mut Lent<'_, f64>,
        _: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        **state += 1.0;
        let at = cx.now() + Duration::from_millis(200);
        cx.wake_at(at);
        Ok(())
    }
    fn input(&self, state: &mut Lent<'_, f64>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        if let Event::Woken = event {
            cx.committed(FieldValue::Number(**state));
        }
        Handled::No
    }
}

/// What it shows, the program hears, though the person began to type in the meantime.
#[test]
fn what_an_agent_changed_is_told_though_the_person_types_when_its_widget_wakes() {
    for types in [false, true] {
        let mut app = App::new(|children| {
            children.add("field", field::text_field("").style(sized), |_| {});
            children.add("fader", Element::behaviour(ToldLater).style(sized), |_| {});
        });
        let fader = app.id("fader");
        let heard = Rc::new(RefCell::new(Vec::new()));
        let told = Rc::clone(&heard);
        app.signals.enter(|| {
            signals::on_action(fader, move |_, action| {
                told.borrow_mut().push(action.kind.clone());
            });
        });
        assert_eq!(app.asked(AGENT, "fader", "increase"), Ok(()));
        app.after(Duration::from_millis(100));
        app.ui.set_focus(Some(app.id("field")));
        if types {
            app.typed("a");
        }
        app.after(Duration::from_millis(150));
        // The person is done.
        app.key(Pressed::Named(NamedKey::Enter), Some("\r"));
        for _ in 0..10 {
            app.after(Duration::from_secs(1));
        }
        let shown = app.ui.meaning_of(fader).expect("shown").value;
        assert_eq!(
            (shown.as_deref(), &heard.borrow()[..]),
            (
                Some("1"),
                &[ActionKind::Committed(FieldValue::Number(1.0))][..]
            ),
            "what it shows, what the program heard; the person typed: {types}"
        );
    }
}

/// The dialog that an agent asked before opens while the person types: their letters go on.
#[test]
fn the_person_types_on_as_a_dialog_that_an_agent_asked_before_opens() {
    let (mut app, open) = with_dialog(|children| {
        children.add("field", field::text_field("").style(sized), |_| {});
    });
    let share = app.id("share");
    app.signals.enter(|| {
        signals::on_press(share, move |_| {
            signals::spawn(async move {
                signals::sleep(Duration::from_millis(200)).await;
                open.set(true);
            });
        });
    });
    app.press(AGENT, "share");
    app.after(FRAME);
    app.ui.set_focus(Some(app.id("field")));
    app.typed("a");
    app.after(Duration::from_millis(250));
    app.after(FRAME);
    assert!(app.ui.element_by_path("dialog/send").is_some(), "open");
    app.typed("b");
    app.after(FRAME);
    let text = app.ui.field_text(app.id("field")).map(str::to_owned);
    assert_eq!(text.as_deref(), Some("ab"));
}

// Rule 3: a key too early on what waits.

/// What a key too early does beside the control: where the focus goes, and what the program is told,
/// whose shortcuts are an arrow and a letter.
fn too_early(control: Element, logical: Pressed) -> (bool, Vec<ActionKind>) {
    let mut app = App::new(|_| {});
    let next = Declaration::new("next", "Next", "file").described("Goes on.");
    app.ui.set_actions(Actions::new([next]).expect("a set"));
    let keys = "version 1\nscope global {\n    ArrowUp next\n    N next\n}\n";
    app.ui
        .set_shortcuts(&[Shortcuts::from_text("ways.keys", keys)])
        .expect("a table");
    app.build(Origin::Person, |children| {
        children.add("guarded", control.style(sized).guarded(1), |_| {});
        children.add("below", button("Below").style(sized), |_| {});
    });
    app.after(Duration::ZERO);
    let it = app.id("guarded");
    app.ui.set_focus(Some(it));
    app.ui.take_actions();
    app.key(logical, None);
    let kept = app.ui.focus() == Some(it);
    let told = app.ui.take_actions().into_iter().map(|action| action.kind);
    (kept, told.collect())
}

#[test]
fn a_key_too_early_on_a_knob_does_no_more_than_on_uwui_s_slider() {
    let mut otherwise = Vec::new();
    for logical in [
        Pressed::Named(NamedKey::ArrowUp),
        Pressed::Named(NamedKey::ArrowDown),
        Pressed::Named(NamedKey::ArrowLeft),
        Pressed::Named(NamedKey::ArrowRight),
        Pressed::Named(NamedKey::Home),
        Pressed::Named(NamedKey::PageUp),
        Pressed::Named(NamedKey::Tab),
        Pressed::Named(NamedKey::Enter),
        Pressed::Character("n".to_owned()),
    ] {
        let slider = too_early(Element::slider(5.0, 0.0, 10.0, 1.0), logical.clone());
        let turned = too_early(knob(), logical.clone());
        if slider != turned {
            otherwise.push((logical, slider, turned));
        }
    }
    assert!(
        otherwise.is_empty(),
        "the key, then whether the slider and the knob kept the focus, and what was told: {otherwise:?}"
    );
}

// What several of the trials above hold, said once, so that a mistake of theirs shows.

#[test]
fn the_trials_tell_the_person_from_an_agent() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (mut app, open) = with_dialog(|_| {});
    let said = Rc::clone(&heard);
    app.signals.enter(|| {
        signals::effect(move |_| {
            open.get();
            said.borrow_mut().push(signals::cause());
        });
    });
    app.after(FRAME);
    app.signals.caused_by(AGENT, || open.set(true));
    app.after(FRAME);
    assert_eq!(*heard.borrow(), [Origin::Program, AGENT]);
    assert_eq!(next_key(&mut app), NOTHING);
}

// What a person is typing, and what comes meanwhile.

/// A field whose text is a signal's, by a binding, as a program that keeps its state in signals.
fn with_draft(first: &str) -> (App, Signal<String>, ElementId) {
    let mut app = App::new(|children| {
        let holder = Element::container().style(sized);
        children.add("holder", holder, |_| {});
    });
    let draft = app.signal(first.to_owned());
    let holder = app.id("holder");
    app.signals.enter(|| {
        let mut revision = 0;
        signals::effect(move |ui| {
            revision += 1;
            let text = draft.get();
            ui.build(holder, revision, |children| {
                children.add("field", field::text_field(text).style(sized), |_| {});
            });
        });
    });
    app.after(FRAME);
    let field = app.id("holder/field");
    app.ui.set_focus(Some(field));
    (app, draft, field)
}

/// A message sent: the program empties its field once the server has answered, when the person has begun
/// the next one.
#[test]
fn a_late_answer_to_the_person_s_own_act_waits_for_what_they_typed_since() {
    for (types_since, expected) in [(false, ""), (true, "hello next")] {
        let (mut app, draft, field) = with_draft("hello");
        let share = app.id("share");
        app.signals.enter(|| {
            signals::on_press(share, move |_| {
                signals::spawn(async move {
                    signals::sleep(Duration::from_millis(200)).await;
                    draft.set(String::new());
                });
            });
        });
        app.press(Origin::Person, "share");
        app.after(FRAME);
        if types_since {
            app.typed(" next");
        }
        app.after(Duration::from_millis(300));
        app.after(FRAME);
        assert_eq!(app.ui.field_text(field), Some(expected), "{types_since}");
    }
}

/// A name already taken: the program keeps the one that it has.
#[test]
fn a_value_that_the_program_refuses_leaves_the_field() {
    let (mut app, draft, field) = with_draft("Lamp");
    app.signals.enter(|| {
        signals::on_action(field, move |ui, action| {
            if let ActionKind::Committed(_) = action.kind {
                draft.set("Lamp".to_owned());
                ui.refuse(field);
            }
        });
    });
    app.typed("x");
    app.key(Pressed::Named(NamedKey::Enter), Some("\r"));
    app.after(FRAME);
    app.after(FRAME);
    assert_eq!(app.ui.field_text(field), Some("Lamp"));
}

/// A dialog that a sync opens while the person types.
#[test]
fn a_dialog_of_the_program_s_takes_no_focus_from_what_the_person_types() {
    for typing in [false, true] {
        let (mut app, _, field) = with_draft("one");
        let open = app.signal(false);
        app.signals.enter(|| dialog(open));
        if typing {
            app.typed("x");
        }
        app.after(FRAME);
        app.signals.caused_by(Origin::Program, || open.set(true));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.ui.focus() == Some(field), typing);
    }
}

/// An agent's press is heard, another window draws, then this one's dialog is built.
#[test]
fn who_was_heard_is_kept_though_another_window_draws_first() {
    const OTHER: TargetId = TargetId(1);
    let mut app = App::new(|_| {});
    let size = TargetSize::new([200, 200], 1.0).expect("a size");
    app.ui.set_target_size(OTHER, size);
    app.press(AGENT, "share");
    let heard = app.ui.take_actions();
    assert_eq!(heard.len(), 1);
    app.ui.frame(OTHER);
    app.ui.build(app.root, 1000, |children| {
        children.add("knob", knob(), |_| {});
        children.add("share", button("Share").style(sized), |_| {});
        children.layer("dialog", Opens::top(20.0).focus(), |dialog| {
            dialog.add("send", button("Send").style(sized), |_| {});
        });
    });
    app.after(FRAME);
    assert_eq!(next_key(&mut app), NOTHING);
}

/// The person ticks one line of a list that an agent wrote: the whole list is then theirs.
#[test]
fn limit_a_list_that_the_person_touches_in_place_becomes_theirs_whole() {
    let (mut app, open) = with_dialog(|_| {});
    let notes = app.signal(Vec::<(&str, bool)>::new());
    app.signals.caused_by(AGENT, || {
        notes.update(|notes| notes.extend([("send?", false), ("milk", false)]));
    });
    app.after(FRAME);
    app.signals
        .caused_by(Origin::Person, || notes.update(|notes| notes[1].1 = true));
    app.after(FRAME);
    app.signals.caused_by(Origin::Program, || {
        if notes.with(|notes| notes.iter().any(|note| note.0 == "send?")) {
            open.set(true);
        }
    });
    app.after(FRAME);
    assert_eq!(next_key(&mut app), THEIRS);
}

/// Escape in a value: the text, then the layer; Ctrl+Z brings back what was typed.
#[test]
fn escape_gives_up_a_value_before_it_closes_what_holds_it() {
    let escape = Pressed::Named(NamedKey::Escape);
    for value in [true, false] {
        let mut app = App::new(|children| {
            children.add_slot("opener", button("Rename").style(sized));
        });
        let opener = app.id("opener");
        let open = app.signal(true);
        app.signals.enter(|| {
            signals::on_action(opener, move |_, action| {
                if let ActionKind::LayerLeft { .. } = action.kind {
                    open.set(false);
                }
            });
            let mut revision = 0;
            signals::effect(move |ui| {
                revision += 1;
                let shown = open.get();
                ui.build(opener, revision, |children| {
                    if shown {
                        children.layer("dialog", Opens::top(20.0).focus(), |dialog| {
                            let name = field::Field::text("Lamp");
                            let name = if value { name.a_value() } else { name };
                            dialog.add("name", Element::from(name).style(sized), |_| {});
                        });
                    }
                });
            });
        });
        app.after(FRAME);
        app.after(FRAME);
        let name = app.ui.element_by_path("dialog/name").expect("open");
        app.ui.set_focus(Some(name));
        app.typed("x");
        app.after(FRAME);
        app.key(escape.clone(), None);
        app.after(FRAME);
        app.after(FRAME);
        let is_open = |app: &App| app.ui.element_by_path("dialog/name").is_some();
        assert_eq!(is_open(&app), value, "a value: {value}");
        if !value {
            continue;
        }
        assert_eq!(app.ui.field_text(name), Some("Lamp"));
        let mut held = slime_input::Modifiers::default();
        held.control = true;
        app.ui.modifiers(held);
        app.key(Pressed::Character("z".to_owned()), None);
        app.ui.modifiers(slime_input::Modifiers::default());
        app.after(FRAME);
        assert_eq!(app.ui.field_text(name), Some("Lampx"));
        app.key(escape.clone(), None);
        app.after(FRAME);
        assert_eq!(app.ui.field_text(name), Some("Lamp"));
        app.key(escape.clone(), None);
        app.after(FRAME);
        app.after(FRAME);
        assert!(!is_open(&app), "nothing left to give up");
    }
}

/// A child that builds itself: what it reads runs its builder again, and no other's.
#[test]
fn a_child_s_builder_runs_again_with_what_it_reads_and_a_panel_with_its_counter() {
    let mut app = App::new(|_| {});
    let (count, other) = (app.signal(0), app.signal(0));
    let runs = Rc::new(Cell::new([0; 3]));
    let ran = |at: usize| {
        let runs = Rc::clone(&runs);
        move || {
            let mut now = runs.get();
            now[at] += 1;
            runs.set(now);
        }
    };
    let (outer, inner, beside) = (ran(0), ran(1), ran(2));
    let inner = Rc::new(inner);
    app.build(Origin::Person, |children| {
        let row = || Element::container().style(sized);
        children.live("counted", row(), move |children| {
            outer();
            children.add("label", Element::label("Count"), |_| {});
            let inner = Rc::clone(&inner);
            children.live("inner", Element::container(), move |children| {
                inner();
                children.add("value", Element::label(count.get().to_string()), |_| {});
            });
        });
        children.live("other", row(), move |children| {
            beside();
            children.add("value", Element::label(other.get().to_string()), |_| {});
        });
    });
    app.after(FRAME);
    assert_eq!(runs.get(), [1, 1, 1]);
    app.signals.caused_by(Origin::Person, || count.set(1));
    app.after(FRAME);
    assert_eq!(runs.get(), [1, 2, 1]);
    let shown = app.id("counted/inner/value");
    let meaning = app.ui.meaning();
    let shown = meaning.iter().find(|each| each.id == shown);
    assert_eq!(shown.expect("shown").name, "1");
}

/// ADR-0401: "A builder runs again when a signal that it read changes".
#[test]
fn review_a_child_that_builds_itself_keeps_the_builder_of_the_first_time() {
    let mut app = App::new(|_| {});
    for given in ["one", "two"] {
        app.build(Origin::Person, |children| {
            children.live(
                "child",
                Element::container().style(sized),
                move |children| {
                    children.add("value", Element::label(given), |_| {});
                },
            );
        });
        app.after(FRAME);
        app.after(FRAME);
    }
    let shown = app.id("child/value");
    let meaning = app.ui.meaning();
    let shown = meaning.iter().find(|each| each.id == shown);
    assert_eq!(
        shown.expect("shown").name,
        "one",
        "the second one is dropped"
    );
}
