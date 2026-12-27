//! Q13 of the contract: two persons before one screen, each with a gamepad, or a keyboard and a
//! mouse: a root for each, whose focus, pointer, layers, modal roots and text under way are its
//! own.

use std::task::Waker;

use slime_input::{
    ButtonState, Ime, Key as Pressed, KeyCode, KeyEvent, MouseButton, NamedKey, Pointer,
};
use uwui::action::{Intent, Origin};
use uwui::declaration::{Actions, Declaration};
use uwui::host::{Answer, Event, Input, InputMethod, Seat, TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
use uwui::style::{Dimension, FlexDirection, Sides};
use uwui::text::Fonts;
use uwui::time::{EventTime, FrameShown, Instant};
use uwui::tree::{Element, ElementId, RootSettings, Ui, ValueRange};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::knob::Knob;
use uwui_e1_widgets::palette::{Commands, palette};

const ONE: Seat = Seat::FIRST;
const TWO: Seat = Seat(1);
const MAIN: TargetId = TargetId::MAIN;

struct App {
    signals: Signals,
    ui: Ui,
    at: u64,
}

fn settings(seat: Seat) -> RootSettings {
    RootSettings {
        seat,
        ..RootSettings::on(MAIN)
    }
}

/// The half of the screen of each.
fn half(ui: &mut Ui, seat: Seat, commands: Signal<Commands>) -> ElementId {
    let name = if seat == ONE { "one" } else { "two" };
    let start = if seat == ONE { 0.0 } else { 300.0 };
    let root = ui.add_root(name, settings(seat), |s| {
        s.direction(FlexDirection::Column).padding(Sides {
            start,
            ..Sides::default()
        })
    });
    ui.build(root, 1, |children| {
        let line = |element: Element| {
            element.style(|s| {
                s.width(Dimension::Pixels(200.0))
                    .height(Dimension::Pixels(40.0))
                    .shrink(0.0)
            })
        };
        children.add("name", line(field::text_field("Ann")), |_| {});
        children.add("play", line(button("Play")), |_| {});
        let volume = Knob {
            name: "Volume".to_owned(),
            value: 5.0,
            range: ValueRange {
                min: 0.0,
                max: 10.0,
                step: 1.0,
            },
        };
        children.add("volume", line(volume.into()), |_| {});
        let more = children.add_slot("more", line(button("More")));
        children.once(more, move |_, more| palette(more, commands));
    });
    root
}

impl App {
    fn new() -> Self {
        let signals = Signals::new(Waker::noop().clone());
        let mut fonts = Fonts::new();
        let font = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uwui/tests/fonts/NotoSans.ttf"
        );
        fonts
            .register(std::fs::read(font).expect("the test font"))
            .expect("a font");
        let mut ui = Ui::new(fonts);
        ui.check_frames(true);
        let names = ["save", "close"];
        let each = names.map(|name| {
            Declaration::new(name, name, "file")
                .described("Does it.")
                .for_agents()
        });
        let actions = Actions::new(each).expect("a set");
        let calls: Commands = names
            .iter()
            .map(|&name| (name.to_owned(), actions.bare_call(name).expect("declared")))
            .collect();
        ui.set_actions(actions);
        ui.set_target_size(MAIN, TargetSize::new([600, 400], 1.0).expect("a size"));
        signals.enter(|| {
            let commands = signals::signal(calls);
            half(&mut ui, ONE, commands);
            half(&mut ui, TWO, commands);
        });
        let mut app = Self {
            signals,
            ui,
            at: 1_000_000_000,
        };
        app.frames();
        app
    }

    fn frames(&mut self) {
        for _ in 0..4 {
            self.at += 4_000_000;
            let now = Instant::from_nanos(self.at);
            self.ui.set_frame_shown(MAIN, FrameShown::simulated(now));
            self.signals.dispatch(&mut self.ui);
            self.signals.update(&mut self.ui, now);
            self.signals.enter(|| self.ui.frame(MAIN));
        }
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(path)
            .unwrap_or_else(|| panic!("{path}"))
    }

    fn give(&mut self, seat: Seat, input: Input<'_>) -> Answer {
        let time = EventTime::simulated(Instant::from_nanos(self.at));
        let answer = self.signals.caused_by(Origin::Person, || {
            self.ui.event(Event::new(MAIN, time, input).by(seat))
        });
        self.frames();
        answer
    }

    fn pad(&mut self, seat: Seat, intent: Intent) -> Answer {
        self.give(seat, Input::Intent(intent))
    }

    fn typed(&mut self, seat: Seat, text: &str) -> Answer {
        self.give(
            seat,
            Input::Key(&KeyEvent {
                physical: KeyCode::Unidentified,
                logical: Pressed::Character(text.to_owned()),
                text: Some(text.to_owned()),
                state: ButtonState::Pressed,
                repeat: false,
            }),
        )
    }

    fn click(&mut self, seat: Seat, path: &str) -> Answer {
        let rect = self.ui.rect(self.id(path)).expect("laid out");
        let pointer = Pointer::MOUSE;
        let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        self.give(seat, Input::PointerMoved { pointer, x, y });
        let button = MouseButton::Left;
        let [answer, _] = [ButtonState::Pressed, ButtonState::Released].map(|state| {
            self.give(
                seat,
                Input::PointerButton {
                    pointer,
                    button,
                    state,
                },
            )
        });
        answer
    }

    /// Where the focus of each is.
    fn focus(&self) -> [String; 2] {
        [ONE, TWO].map(|seat| {
            self.ui
                .focus_of(MAIN, seat)
                .and_then(|id| self.ui.path_text(id))
                .unwrap_or_default()
        })
    }

    fn value(&self, path: &str) -> String {
        let meaning = self.signals.enter(|| self.ui.meaning_of(self.id(path)));
        meaning.expect("shown").value.expect("a value")
    }

    fn open(&self, half: &str) -> bool {
        let path = format!("{half}/more/palette/around/search");
        self.ui.element_by_path(&path).is_some()
    }

    fn agent_focuses(&mut self, path: &str) {
        let id = self.id(path);
        self.signals.caused_by(Origin::Agent(7), || {
            self.ui
                .as_origin(Origin::Agent(7), |ui| ui.set_focus(Some(id)));
        });
        self.frames();
    }
}

#[test]
fn neither_focus_moves_by_the_others_gamepad() {
    let mut app = App::new();
    app.pad(ONE, Intent::Next);
    assert_eq!(app.focus(), ["one/name", ""]);
    app.pad(TWO, Intent::Next);
    app.pad(TWO, Intent::Down);
    assert_eq!(app.focus(), ["one/name", "two/play"]);
    app.pad(ONE, Intent::Next);
    app.pad(ONE, Intent::Next);
    assert_eq!(app.focus(), ["one/volume", "two/play"]);
    app.pad(TWO, Intent::Previous);
    assert_eq!(app.focus(), ["one/volume", "two/name"]);
    // Right goes nowhere: the other half, which it points at, is not theirs.
    app.pad(ONE, Intent::Previous);
    app.pad(ONE, Intent::Right);
    assert_eq!(app.focus(), ["one/play", "two/name"]);
}

#[test]
fn a_gamepad_steers_a_widget_that_knows_only_the_keys() {
    let mut app = App::new();
    for seat in [ONE, TWO] {
        for _ in 0..3 {
            app.pad(seat, Intent::Next);
        }
    }
    app.pad(ONE, Intent::Right);
    app.pad(TWO, Intent::Left);
    app.pad(TWO, Intent::Left);
    let said = ["one/volume", "two/volume"].map(|path| app.value(path));
    assert_eq!(said, ["6", "3"]);
}

#[test]
fn each_types_and_composes_in_their_own_field() {
    let mut app = App::new();
    app.click(ONE, "one/name");
    app.click(TWO, "two/name");
    assert_eq!(app.focus(), ["one/name", "two/name"]);
    for seat in [ONE, TWO] {
        let outputs = app.ui.outputs_for(MAIN, seat);
        assert!(matches!(outputs.input_method, Some(InputMethod::On(_))));
    }
    let before = app.value("one/name");
    app.typed(TWO, "x");
    let ime = Ime::Preedit {
        text: "ni".to_owned(),
        cursor: Some((2, 2)),
    };
    app.give(TWO, Input::InputMethod(&ime));
    assert_eq!(app.value("one/name"), before);
    assert!(app.value("two/name").contains("xni"));
    // A command of theirs, and their Tab, commit nothing of the other.
    app.pad(ONE, Intent::Next);
    assert!(app.value("two/name").contains("xni"));
    assert_eq!(app.focus(), ["one/play", "two/name"]);
}

#[test]
fn a_layer_is_its_openers() {
    let mut app = App::new();
    app.click(ONE, "one/play");
    for _ in 0..4 {
        app.pad(TWO, Intent::Next);
    }
    app.pad(TWO, Intent::Accept);
    assert_eq!([app.open("one"), app.open("two")], [false, true]);
    let [one, two] = app.focus();
    assert_eq!(one, "one/play");
    assert!(two.starts_with("palette/"), "{two}");
    // Neither the other's Cancel nor their press beside it closes it.
    app.pad(ONE, Intent::Cancel);
    app.click(ONE, "one/name");
    assert!(app.open("two"));
    // Each may have theirs open.
    app.click(ONE, "one/more");
    assert_eq!([app.open("one"), app.open("two")], [true, true]);
    app.pad(TWO, Intent::Cancel);
    assert_eq!([app.open("one"), app.open("two")], [true, false]);
    assert_eq!(app.focus()[1], "two/more");
    app.pad(ONE, Intent::Cancel);
    assert_eq!([app.open("one"), app.open("two")], [false, false]);
    assert_eq!(app.focus(), ["one/more", "two/more"]);
}

#[test]
fn a_modal_root_stops_its_seat_alone() {
    let mut app = App::new();
    app.pad(ONE, Intent::Next);
    app.pad(TWO, Intent::Next);
    let asked = app.signals.enter(|| {
        let modal = RootSettings {
            modal: true,
            ..settings(TWO)
        };
        let root = app.ui.add_root("asked", modal, |s| s);
        app.ui.build(root, 1, |children| {
            let yes = button("Yes").style(|s| s.height(Dimension::Pixels(30.0)).shrink(0.0));
            children.add("yes", yes, |_| {});
        });
        root
    });
    app.frames();
    assert_eq!(app.focus(), ["one/name", "asked/yes"]);
    app.pad(ONE, Intent::Next);
    app.pad(TWO, Intent::Next);
    assert_eq!(app.focus(), ["one/play", "asked/yes"]);
    app.signals.enter(|| app.ui.remove(asked));
    app.frames();
    assert_eq!(app.focus(), ["one/play", "two/name"]);
}

#[test]
fn a_pointer_reaches_nothing_of_the_others() {
    let mut app = App::new();
    app.click(ONE, "two/volume");
    app.click(ONE, "two/name");
    app.click(ONE, "two/more");
    assert_eq!(app.focus(), ["", ""]);
    assert!(!app.open("two"));
    app.click(TWO, "two/name");
    app.click(ONE, "one/name");
    assert_eq!(app.focus(), ["one/name", "two/name"]);
}

#[test]
fn a_root_given_to_the_other_takes_no_focus_along() {
    let mut app = App::new();
    app.pad(ONE, Intent::Next);
    app.pad(TWO, Intent::Next);
    app.click(TWO, "two/more");
    let two = app.id("two");
    app.signals.enter(|| app.ui.set_root(two, settings(ONE)));
    app.frames();
    assert_eq!(app.focus(), ["one/name", ""]);
    app.pad(TWO, Intent::Next);
    assert_eq!(app.focus(), ["one/name", ""]);
    app.click(ONE, "two/play");
    assert_eq!(app.focus(), ["two/play", ""]);
}

/// An agent has no focus of its own: it names an element, and moves the focus of the person to
/// whom its root belongs, unless that person types; that another types stops it nowhere.
#[test]
fn an_agent_moves_the_focus_of_the_seat_whose_element_it_names() {
    let mut app = App::new();
    app.click(ONE, "one/name");
    app.typed(ONE, "x");
    app.pad(TWO, Intent::Next);
    app.agent_focuses("two/play");
    assert_eq!(app.focus(), ["one/name", "two/play"]);
    app.agent_focuses("one/play");
    assert_eq!(app.focus(), ["one/name", "two/play"], "one types");
    app.pad(ONE, Intent::Accept);
    app.at += 6_000_000_000;
    app.agent_focuses("one/play");
    assert_eq!(app.focus(), ["one/play", "two/play"]);
}

/// What names no element says not whose: no agent does it while anyone there types.
#[test]
fn an_agent_that_names_nothing_waits_for_everyone() {
    use uwui_agent::interface::{Action as AgentAction, Request};
    use uwui_agent::page::Page;
    let mut app = App::new();
    app.click(TWO, "two/name");
    app.typed(TWO, "x");
    // The first is the last who acted.
    app.click(ONE, "one/play");
    let asked = |app: &mut App, path: &str, action| {
        let request = Request::Act {
            element: path.to_owned(),
            action,
        };
        let ui = &mut app.ui;
        let answer = app
            .signals
            .enter(|| uwui::agents::answer(ui, &request, 7, Page::new(100, 1 << 20), || false));
        app.frames();
        answer.is_ok()
    };
    assert!(!asked(&mut app, "", AgentAction::Next));
    assert!(!asked(&mut app, "two/play", AgentAction::Focus));
    assert!(asked(&mut app, "one/volume", AgentAction::Focus));
    assert_eq!(app.focus(), ["one/volume", "two/name"]);
}
