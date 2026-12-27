//! Part 7 of the contract, Q12: one view, a function that composes a field, a feed and a palette of
//! commands, shown twice by a program whose builder runs again at each change, side by side or in
//! two windows. Each has its state.

use std::cell::Cell;
use std::rc::Rc;
use std::task::Waker;

use slime_input::MouseButton;
use slime_input::{ButtonState, Ime, Key as Pressed, KeyCode, KeyEvent, NamedKey, Pointer};
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::behaviour::{Behaviour, DrawCx, GivenCx, KindSpec, Lent, MeaningCx, MountCx, World};
use uwui::declaration::{Actions, Declaration};
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
use uwui::style::{Dimension, FlexDirection};
use uwui::text::Fonts;
use uwui::time::{EventTime, FrameShown, Instant};
use uwui::tree::{Children, Element, ElementId, Key, RootSettings, Ui};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::feed::{Chosen, Feed};
use uwui_e1_widgets::field;
use uwui_e1_widgets::palette::{Commands, palette};

const FIRST: TargetId = TargetId::MAIN;
const SECOND: TargetId = TargetId(2);

/// What the program holds of an album.
#[derive(Clone, Copy)]
struct Album {
    title: Signal<String>,
    songs: Signal<Rc<[Key]>>,
    chosen: Signal<Chosen>,
    commands: Signal<Commands>,
    /// The views that made their part of the program's graph, and those that let it go.
    made: Signal<usize>,
}

/// The album, as `children` shows it under `key`. It knows nothing of being shown twice.
fn view(children: &mut Children<'_>, key: &str, album: Album) {
    let column = Element::container().style(|s| {
        s.direction(FlexDirection::Column)
            .width(Dimension::Pixels(200.0))
            .height(Dimension::Pixels(280.0))
            .shrink(0.0)
    });
    children.add(key, column, |view| {
        let title = field::text_field(album.title.get())
            .style(|s| s.height(Dimension::Pixels(30.0)).shrink(0.0));
        let title = view.add("title", title, |_| {});
        view.once(title, move |_, title| {
            signals::on_action(title, move |_, action| {
                if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                    album.title.set(text.clone());
                }
            });
        });
        let feed = Feed {
            entries: album.songs.get(),
            guess: 30.0,
            chosen: album.chosen,
        };
        let feed = Element::from(feed).style(|s| s.height(Dimension::Pixels(120.0)).shrink(0.0));
        view.add("songs", feed, |rows| {
            for song in rows.wanted() {
                rows.add(song, Element::container(), |row| {
                    let tall = Element::container()
                        .style(|s| s.height(Dimension::Pixels(40.0)).shrink(0.0));
                    row.add("song", tall, |_| {});
                });
            }
        });
        let more = view.add_slot(
            "more",
            button("More").style(|s| s.height(Dimension::Pixels(30.0)).shrink(0.0)),
        );
        view.once(more, move |_, more| {
            album.made.update(|made| *made += 1);
            palette(more, album.commands)
        });
    });
}

struct App {
    signals: Signals,
    ui: Ui,
    album: Album,
    shown: Signal<usize>,
    runs: Rc<Cell<usize>>,
    at: u64,
    left: Vec<Action>,
}

impl App {
    /// Shown twice side by side, or in two windows.
    fn new(windows: bool) -> Self {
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
        let runs = Rc::new(Cell::new(0));
        let size = TargetSize::new([500, 300], 1.0).expect("a size");
        let targets = if windows { [FIRST, SECOND] } else { [FIRST; 2] };
        let mut roots = Vec::new();
        for (name, target) in ["left", "right"].into_iter().zip(targets) {
            ui.set_target_size(target, size);
            if windows || roots.is_empty() {
                roots.push(ui.add_root(name, RootSettings::on(target), |s| s));
            }
        }
        let (album, shown) = signals.enter(|| {
            let album = Album {
                title: signals::signal("Quiet".to_owned()),
                songs: signals::signal((0..200_u64).map(Key::from).collect::<Rc<[Key]>>()),
                chosen: signals::signal(Chosen::new()),
                commands: signals::signal(calls),
                made: signals::signal(0),
            };
            let shown = signals::signal(2);
            let runs = Rc::clone(&runs);
            signals::effect(move |ui| {
                runs.set(runs.get() + 1);
                let revision = runs.get() as u64;
                if let [left, right] = roots[..] {
                    ui.build(left, revision, |children| view(children, "a", album));
                    ui.build(right, revision, |children| {
                        if shown.get() == 2 {
                            view(children, "b", album);
                        }
                    });
                } else {
                    ui.build(roots[0], revision, |children| {
                        view(children, "a", album);
                        if shown.get() == 2 {
                            view(children, "b", album);
                        }
                    });
                }
            });
            (album, shown)
        });
        let mut app = Self {
            signals,
            ui,
            album,
            shown,
            runs,
            at: 1_000_000_000,
            left: Vec::new(),
        };
        app.frames();
        app
    }

    fn frames(&mut self) {
        for _ in 0..8 {
            self.at += 4_000_000;
            let now = Instant::from_nanos(self.at);
            for target in [FIRST, SECOND] {
                self.ui.set_frame_shown(target, FrameShown::simulated(now));
            }
            let left = self.signals.dispatch(&mut self.ui);
            self.left.extend(left);
            self.signals.update(&mut self.ui, now);
            self.signals.enter(|| {
                // A row that came into view is asked of its builder, by its host.
                self.ui.frame(FIRST);
                self.ui.frame(SECOND);
            });
        }
    }

    /// The program's builder runs again, for something else.
    fn again(&mut self) {
        let songs = self.signals.enter(|| self.album.songs.get());
        let more: Vec<Key> = songs
            .iter()
            .cloned()
            .chain([Key::from("one more")])
            .collect();
        self.signals
            .caused_by(Origin::Program, || self.album.songs.set(more.into()));
        let runs = self.runs.get();
        self.frames();
        assert!(self.runs.get() > runs);
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(path)
            .unwrap_or_else(|| panic!("{path}"))
    }

    fn on(&mut self, target: TargetId, input: Input<'_>) {
        let time = EventTime::simulated(Instant::from_nanos(self.at));
        self.signals.caused_by(Origin::Person, || {
            let _ = self.ui.event(Event::new(target, time, input));
        });
    }

    fn click(&mut self, path: &str) {
        let id = self.id(path);
        let rect = self.ui.rect(id).expect("laid out");
        let target = self.ui.root_settings(id).expect("a root").target;
        let pointer = Pointer::MOUSE;
        let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        self.on(target, Input::PointerMoved { pointer, x, y });
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let button = MouseButton::Left;
            self.on(
                target,
                Input::PointerButton {
                    pointer,
                    button,
                    state,
                },
            );
        }
        self.frames();
    }

    fn key(&mut self, target: TargetId, logical: Pressed, text: Option<&str>) {
        let event = KeyEvent {
            physical: KeyCode::Unidentified,
            logical,
            text: text.map(str::to_owned),
            state: ButtonState::Pressed,
            repeat: false,
        };
        self.on(target, Input::Key(&event));
        self.frames();
    }

    fn typed(&mut self, target: TargetId, text: &str) {
        self.key(target, Pressed::Character(text.to_owned()), Some(text));
    }

    fn value(&self, path: &str) -> String {
        let id = self.id(path);
        let meaning = self.signals.enter(|| self.ui.meaning_of(id));
        let meaning = meaning.expect("shown");
        meaning.value.expect("a value")
    }

    fn open(&self, path: &str) -> bool {
        self.ui
            .element_by_path(&format!("{path}/more/palette/around/search"))
            .is_some()
    }
}

/// The two places of a view, `windows` or not, and the target of each.
fn places(windows: bool) -> [(&'static str, TargetId); 2] {
    if windows {
        [("left/a", FIRST), ("right/b", SECOND)]
    } else {
        [("left/a", FIRST), ("left/b", FIRST)]
    }
}

#[test]
fn a_text_half_typed_in_one_is_not_the_others_until_it_is_told() {
    for windows in [false, true] {
        let mut app = App::new(windows);
        let [(a, on), (b, _)] = places(windows);
        let (a, b) = (format!("{a}/title"), format!("{b}/title"));
        app.click(&a);
        app.key(on, Pressed::Named(NamedKey::End), None);
        app.typed(on, "!");
        app.again();
        assert_eq!([app.value(&a), app.value(&b)], ["Quiet!", "Quiet"]);
        app.key(on, Pressed::Named(NamedKey::Enter), None);
        assert_eq!([app.value(&a), app.value(&b)], ["Quiet!", "Quiet!"]);
    }
}

#[test]
fn two_persons_compose_in_the_same_field_shown_in_two_windows() {
    let mut app = App::new(true);
    for (view, on) in places(true) {
        app.click(&format!("{view}/title"));
        app.key(on, Pressed::Named(NamedKey::End), None);
        let text = if on == FIRST { "ni" } else { "hao" };
        let ime = Ime::Preedit {
            text: text.to_owned(),
            cursor: Some((text.len(), text.len())),
        };
        app.on(on, Input::InputMethod(&ime));
        app.again();
    }
    let titles = ["left/a/title", "right/b/title"].map(|path| app.value(path));
    assert_eq!(titles, ["Quietni", "Quiethao"]);
}

#[test]
fn each_scrolls_alone_and_shares_what_the_program_shares() {
    for windows in [false, true] {
        let mut app = App::new(windows);
        let [(a, _), (b, _)] = places(windows);
        let songs = [a, b].map(|view| app.id(&format!("{view}/songs")));
        app.ui.scroll_to(songs[1], [0.0, 1_200.0]);
        app.frames();
        app.again();
        assert_eq!(app.ui.scroll(songs[0]), Some([0.0, 0.0]));
        assert!(app.ui.scroll(songs[1]).expect("there")[1] >= 1_200.0);
        // What is chosen is the program's, one signal: both say it, each of its own rows.
        app.click(&format!("{a}/songs/#1"));
        let said = [a, b].map(|view| app.value(&format!("{view}/songs")));
        assert_eq!(said, ["1 of 201 chosen", "1 of 201 chosen"]);
    }
}

#[test]
fn a_palette_opened_by_one_is_its_own_and_outlasts_a_build() {
    for windows in [false, true] {
        let mut app = App::new(windows);
        let [(a, _), (b, on)] = places(windows);
        app.click(&format!("{b}/more"));
        assert_eq!([app.open(a), app.open(b)], [false, true], "{windows}");
        app.typed(on, "c");
        app.typed(on, "l");
        // The builder runs again: what the palette holds is its element's, not that run's.
        app.again();
        let search = format!("{b}/more/palette/around/search");
        assert_eq!(app.value(&search), "cl");
        app.key(on, Pressed::Named(NamedKey::Enter), None);
        assert_eq!([app.open(a), app.open(b)], [false, false]);
        let ran = app
            .left
            .iter()
            .filter(|action| matches!(&action.kind, ActionKind::Run(_)));
        assert_eq!(ran.count(), 1, "once, though two palettes offer it");
        assert_eq!(app.signals.enter(|| app.album.made.get()), 2);
    }
}

#[test]
fn both_are_open_in_two_windows_and_escape_closes_its_own() {
    let mut app = App::new(true);
    for (view, on) in places(true) {
        app.click(&format!("{view}/more"));
        app.typed(on, if on == FIRST { "s" } else { "c" });
    }
    app.again();
    // Their owners build again too, and find each its own layer.
    let commands = app.signals.enter(|| app.album.commands.get());
    app.signals
        .enter(|| app.album.commands.set(commands.into_iter().rev().collect()));
    app.frames();
    let searched =
        ["left/a", "right/b"].map(|view| app.value(&format!("{view}/more/palette/around/search")));
    assert_eq!(searched, ["s", "c"]);
    app.key(SECOND, Pressed::Named(NamedKey::Escape), None);
    assert!(app.open("left/a") && !app.open("right/b"));
    // The one that has it open leaves: its layer goes with it, the other keeps its own.
    app.click("right/b/more");
    app.signals.enter(|| app.shown.set(1));
    app.frames();
    assert!(app.open("left/a"));
    assert!(app.ui.element_by_path("right/b").is_none());
    app.key(FIRST, Pressed::Named(NamedKey::Escape), None);
    app.signals.enter(|| app.shown.set(2));
    app.frames();
    assert!(!app.open("right/b"), "shown again, it starts anew");
}

/// A widget that keeps a signal of its own, made as it is mounted, and reads one of the program's as
/// it is given.
#[derive(Clone, Debug, PartialEq)]
struct Keeps {
    program: Signal<usize>,
}

static KEEPS: KindSpec = KindSpec::new("test.keeps");

impl Behaviour for Keeps {
    type State = Signal<usize>;
    const KIND: &'static KindSpec = &KEEPS;

    fn mount(&self, _: &mut MountCx<'_>) -> Signal<usize> {
        signals::signal(7)
    }

    fn given(&self, state: &mut Lent<'_, Signal<usize>>, _: &mut GivenCx<'_>) {
        state.set(self.program.get() + 7);
    }

    fn draw(&self, _: &Signal<usize>, _: &mut DrawCx<'_>) {}

    fn meaning(&self, state: &Signal<usize>, cx: &mut MeaningCx<'_>) {
        let own = cx.read(*state);
        cx.value(own.to_string());
        cx.role(uwui::tree::Role::Button);
    }
}

#[test]
fn what_a_widget_makes_is_its_elements_and_what_it_reads_wakes_no_builder() {
    let signals = Signals::new(Waker::noop().clone());
    let mut ui = Ui::new(Fonts::new());
    let root = ui.add_root("main", RootSettings::on(FIRST), |s| s);
    let (program, turn) = signals.enter(|| (signals::signal(0), signals::signal(0)));
    let runs = Rc::new(Cell::new(0));
    signals.enter(|| {
        let runs = Rc::clone(&runs);
        signals::effect(move |ui| {
            runs.set(runs.get() + 1);
            ui.build(root, turn.get(), |children| {
                children.add("keeps", Element::behaviour(Keeps { program }), |_| {});
            });
        });
    });
    let mut frame = |ui: &mut Ui| {
        signals.update(ui, Instant::from_nanos(1));
        signals.enter(|| ui.frame(FIRST));
        let id = ui.element_by_path("main/keeps").expect("there");
        signals.enter(|| ui.meaning_of(id).expect("shown").value)
    };
    assert_eq!(frame(&mut ui).as_deref(), Some("7"));
    // The builder runs again, and drops what its last run made: not the widget's.
    signals.enter(|| turn.set(1));
    assert_eq!(frame(&mut ui).as_deref(), Some("7"));
    assert_eq!(runs.get(), 2);
    // What the widget alone read wakes nobody.
    signals.enter(|| program.set(3));
    frame(&mut ui);
    assert_eq!(runs.get(), 2);
}
