//! Part 7 of the contract, Q11: rows of any height, whose heights are corrected as they are built
//! without what the person looks at moving, and a selection beyond the rows built.

use std::rc::Rc;
use std::task::Waker;

use slime_input::{
    ButtonState, Key as Pressed, KeyCode, KeyEvent, Modifiers, MouseButton, NamedKey, ScrollDelta,
};
use uwui::Rect;
use uwui::action::Origin;
use uwui::behaviour::Refused;
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
use uwui::style::{Dimension, FlexDirection};
use uwui::text::Fonts;
use uwui::tree::{Element, ElementId, Key, RootSettings, Ui};
use uwui_accesskit::ScreenReaderTree;
use uwui_accesskit::accesskit::{Node, Role};
use uwui_e1_widgets::feed::{Chosen, Feed};
use uwui_e1_widgets::field;

const MAIN: TargetId = TargetId::MAIN;
const HEIGHT: f32 = 300.0;

/// A program of messages, each as tall as `tall` says.
struct App {
    signals: Signals,
    ui: Ui,
    root: ElementId,
    entries: Vec<Key>,
    guess: f32,
    tall: fn(&Key) -> f32,
    chosen: Signal<Chosen>,
    revision: u64,
    builds: usize,
}

/// Between 20 and 170 logical pixels, not whole ones.
fn uneven(key: &Key) -> f32 {
    let Key::Index(at) = key.entry() else {
        return 33.3;
    };
    20.0 + (at.wrapping_mul(2_654_435_761) % 1000) as f32 * 0.15
}

impl App {
    fn new(count: usize, scale: f32, guess: f32) -> Self {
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
        ui.check_frames(count < 10_000);
        let size = [(400.0 * scale) as u32, (HEIGHT * scale) as u32];
        ui.set_target_size(MAIN, TargetSize::new(size, scale).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        let chosen = signals.enter(|| signals::signal(Chosen::new()));
        let mut app = Self {
            signals,
            ui,
            root,
            entries: (0..count).map(Key::from).collect(),
            guess,
            tall: uneven,
            chosen,
            revision: 0,
            builds: 0,
        };
        app.changed();
        app
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.settles();
    }

    /// One turn of a host: what waits is built, then a frame.
    fn turn(&mut self) {
        let (root, revision, tall) = (self.root, self.revision, self.tall);
        let feed = Feed {
            entries: self.entries.iter().cloned().collect::<Rc<[Key]>>(),
            guess: self.guess,
            chosen: self.chosen,
        };
        let builds = &mut self.builds;
        self.signals.enter(|| {
            self.ui.as_origin(Origin::Program, |ui| {
                ui.build(root, revision, |children| {
                    *builds += 1;
                    let feed = Element::from(feed).style(|s| {
                        s.width(Dimension::Pixels(300.0))
                            .height(Dimension::Pixels(HEIGHT))
                            .shrink(0.0)
                    });
                    children.add("feed", feed, |rows| {
                        for key in rows.wanted() {
                            let row =
                                Element::container().style(|s| s.direction(FlexDirection::Column));
                            let height = tall(&key);
                            rows.add(key, row, |row| {
                                let body = Element::container()
                                    .style(|s| s.height(Dimension::Pixels(height)).shrink(0.0));
                                row.add("body", body, |body| {
                                    body.add("name", field::text_field("a"), |_| {});
                                });
                            });
                        }
                    });
                });
            });
            self.ui.frame(MAIN);
        });
    }

    /// Turns until nothing waits: a height guessed far too tall takes several to fill the view.
    fn settles(&mut self) {
        for _ in 0..12 {
            self.turn();
            if !self.signals.enter(|| self.ui.needs_frame(MAIN)) {
                return;
            }
        }
        panic!("it settles");
    }

    fn feed(&self) -> ElementId {
        self.ui.element_by_path("main/feed").expect("a feed")
    }

    fn row(&self, at: usize) -> Option<ElementId> {
        let children = self.ui.children(self.feed()).iter();
        let key = Key::from(at);
        children
            .copied()
            .find(|&id| self.ui.path(id).expect("there").last() == Some(&key))
    }

    /// Each row that shows, and its box.
    fn shown(&self) -> Vec<(Key, Rect)> {
        let view = self.ui.rect(self.feed()).expect("laid out");
        let rows = self.ui.children(self.feed()).iter();
        let rows = rows.map(|&id| {
            let key = self.ui.path(id).expect("there").pop().expect("a key");
            (key, self.ui.rect(id).expect("laid out"))
        });
        rows.filter(|(_, rect)| rect.y < view.y + view.height && rect.y + rect.height > view.y)
            .collect()
    }

    /// The rows cover the view: no hole, none over another.
    fn whole(&self, what: &str) {
        let view = self.ui.rect(self.feed()).expect("laid out");
        let shown = self.shown();
        let first = shown.first().expect("a row");
        assert!(first.1.y <= view.y, "{what}: a hole at the top, {first:?}");
        for pair in shown.windows(2) {
            let (above, below) = (&pair[0], &pair[1]);
            let apart = below.1.y - (above.1.y + above.1.height);
            assert!(apart.abs() <= 1.0, "{what}: {above:?} then {below:?}");
        }
        let last = shown.last().expect("a row");
        let end = view.y + view.height;
        let ends = last.0 == *self.entries.last().expect("an entry");
        assert!(
            last.1.y + last.1.height >= end - 1.0 || ends,
            "{what}: a hole at the bottom, {last:?} of {end}"
        );
    }

    /// Scrolls as a wheel does, by whole pixels of the screen, frame by frame: every row that showed
    /// moves by exactly as much, in the first frame and in each after it.
    fn wheel(&mut self, pixels: f32, scale: f32) {
        let before = self.shown();
        let [_, y] = self.ui.scrolled(self.feed()).expect("a feed");
        self.ui.pointer_moved(150.0 * scale, 150.0 * scale);
        let turned = ScrollDelta::Pixels {
            x: 0.0,
            y: f64::from(-pixels),
        };
        assert!(self.ui.wheel(turned));
        let what = format!("by {pixels} at {y}, scale {scale}");
        let moved = |app: &Self| {
            let now = app.shown();
            for (key, was) in &before {
                if let Some((_, is)) = now.iter().find(|(each, _)| each == key) {
                    assert_eq!(is.y, was.y - pixels, "{what}: {key}");
                }
            }
        };
        for _ in 0..12 {
            self.turn();
            moved(self);
            self.whole(&what);
            if !self.signals.enter(|| self.ui.needs_frame(MAIN)) {
                return;
            }
        }
        panic!("it settles");
    }

    fn key(&mut self, key: Pressed) {
        self.signals.caused_by(Origin::Person, || {
            self.ui.key(&KeyEvent {
                physical: KeyCode::Unidentified,
                logical: key,
                text: None,
                state: ButtonState::Pressed,
                repeat: false,
            });
        });
        self.settles();
    }

    fn holding(&mut self, control: bool, shift: bool) {
        let mut modifiers = Modifiers::default();
        (modifiers.control, modifiers.shift) = (control, shift);
        self.ui.modifiers(modifiers);
    }

    fn press(&mut self, at: usize) {
        let rect = self
            .ui
            .rect(self.row(at).expect("built"))
            .expect("laid out");
        self.signals.caused_by(Origin::Person, || {
            // Past the field in it, on the row itself.
            self.ui
                .pointer_moved(rect.x + rect.width / 2.0, rect.y + 2.0);
            self.ui
                .pointer_button(MouseButton::Left, ButtonState::Pressed);
            self.ui
                .pointer_button(MouseButton::Left, ButtonState::Released);
        });
        self.settles();
    }

    fn chosen(&self) -> Vec<u64> {
        let chosen = self.signals.enter(|| self.chosen.get());
        let mut chosen: Vec<u64> = (self.entries.iter())
            .filter(|key| chosen.contains(key))
            .map(|key| match key {
                Key::Index(at) => *at,
                key => panic!("{key} is no number"),
            })
            .collect();
        chosen.sort_unstable();
        chosen
    }
}

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

#[test]
fn what_a_person_looks_at_stays_as_heights_are_corrected() {
    for scale in SCALES {
        // Guessed far too short, right on the average, far too tall.
        for guess in [20.0, 95.0, 400.0] {
            let mut app = App::new(2000, scale, guess);
            app.whole("at first");
            // Down, then up through rows never built, since a jump left them out.
            for _ in 0..40 {
                app.wheel(57.0, scale);
            }
            let end = app.guess * 1000.0;
            app.ui.scroll_to(app.feed(), [0.0, end]);
            app.settles();
            app.whole("after a jump");
            for _ in 0..60 {
                app.wheel(-83.0, scale);
            }
            for _ in 0..20 {
                app.wheel(31.0, scale);
            }
        }
    }
}

#[test]
fn a_row_that_grows_above_moves_nothing_in_view() {
    let mut app = App::new(500, 1.5, 95.0);
    app.ui.scroll_to(app.feed(), [0.0, 9000.0]);
    app.settles();
    // Every row above the view that is built is taller now, an image loaded; those in view not.
    let before = app.shown();
    let Key::Index(first) = before[0].0 else {
        panic!("a number");
    };
    static FIRST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    FIRST.store(first, std::sync::atomic::Ordering::Relaxed);
    app.tall = |key| {
        let first = FIRST.load(std::sync::atomic::Ordering::Relaxed);
        let more = matches!(key, Key::Index(at) if *at < first);
        uneven(key) + if more { 41.0 } else { 0.0 }
    };
    app.changed();
    assert_eq!(app.shown(), before);
    // And as older messages come in above.
    let mut entries: Vec<Key> = (10_000..10_050_usize).map(Key::from).collect();
    entries.append(&mut app.entries);
    app.entries = entries;
    app.changed();
    assert_eq!(app.shown(), before, "older ones above");
}

#[test]
fn the_row_a_person_types_in_stays_as_those_above_it_in_view_grow() {
    let mut app = App::new(500, 1.0, 95.0);
    app.ui.scroll_to(app.feed(), [0.0, 9000.0]);
    app.settles();
    let shown = app.shown();
    let row = shown.last().expect("a row").0.clone();
    let id = app
        .ui
        .element_by_path(&format!("main/feed/{row}/body/name"))
        .expect("its field");
    app.ui.set_focus(Some(id));
    app.settles();
    let top = |app: &App| app.ui.rect(id).expect("laid out").y;
    let before = top(&app);
    app.tall = |key| uneven(key) + 12.0;
    app.changed();
    assert_eq!(top(&app), before);
}

#[test]
fn a_row_asked_shows_whole_whatever_its_height_comes_to_be() {
    for guess in [20.0, 400.0] {
        let mut app = App::new(100_000, 2.0, guess);
        app.press(3);
        for key in [NamedKey::End, NamedKey::Home, NamedKey::End] {
            app.key(Pressed::Named(key));
            app.whole("asked");
            let at = if key == NamedKey::End { 99_999 } else { 0 };
            let row = app.ui.rect(app.row(at).expect("built")).expect("laid out");
            let view = app.ui.rect(app.feed()).expect("laid out");
            assert!(
                row.y >= view.y && row.y + row.height <= view.y + view.height + 1.0,
                "{at}: {row:?} in {view:?}"
            );
        }
        // Up from the end, row by row: each shows whole.
        for at in (99_980..99_999).rev() {
            app.key(Pressed::Named(NamedKey::ArrowUp));
            let row = app.ui.rect(app.row(at).expect("built")).expect("laid out");
            let view = app.ui.rect(app.feed()).expect("laid out");
            assert!(row.y >= view.y && row.y + row.height <= view.y + view.height + 1.0);
        }
    }
}

#[test]
fn a_hundred_thousand_rows_are_chosen_and_none_built_for_it() {
    let mut app = App::new(100_000, 1.0, 95.0);
    let built = app.ui.children(app.feed()).len();
    app.press(2);
    app.holding(true, false);
    app.key(Pressed::Character("a".to_owned()));
    app.holding(false, false);
    assert_eq!(app.chosen().len(), 100_000);
    assert!(app.ui.children(app.feed()).len() <= built, "none built");
    // From the third to the last, then up by one.
    app.press(2);
    app.holding(false, true);
    app.key(Pressed::Named(NamedKey::End));
    app.key(Pressed::Named(NamedKey::ArrowUp));
    app.holding(false, false);
    assert_eq!(app.chosen(), (2..99_999).collect::<Vec<u64>>());
    let built = app.ui.children(app.feed()).len();
    assert!(built < 60, "{built} rows are built");
}

#[test]
fn who_does_not_see_the_rows_is_told_where_each_stands_and_what_is_chosen() {
    let mut app = App::new(5_000, 1.0, 95.0);
    app.ui.scroll_to(app.feed(), [0.0, 40_000.0]);
    app.settles();
    let Key::Index(at) = app.shown()[1].0 else {
        panic!("a number");
    };
    let at = at as usize;
    app.press(at);
    let mut reader = ScreenReaderTree::new(MAIN);
    reader.tree_requested();
    let window = || Node::new(Role::Window);
    let update = app
        .signals
        .enter(|| reader.update(Some(&mut app.ui), true, window))
        .expect("a whole tree");
    let list = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::List);
    assert_eq!(
        list.expect("the feed").1.value(),
        Some("1 of 5000 chosen"),
        "the rows that are not built count"
    );
    let rows = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::ListItem);
    let chosen: Vec<_> = rows
        .filter(|(_, node)| node.is_selected() == Some(true))
        .map(|(_, node)| (node.position_in_set(), node.size_of_set()))
        .collect();
    assert_eq!(chosen, [(Some(at + 1), Some(5_000))]);
}

#[test]
fn all_is_what_comes_later_too_but_what_the_person_left_out() {
    let mut app = App::new(100, 1.0, 95.0);
    app.press(1);
    app.holding(true, false);
    app.key(Pressed::Character("a".to_owned()));
    app.press(1);
    app.holding(false, false);
    app.entries.push(Key::from(500_usize));
    app.changed();
    let expected: Vec<u64> = (0..100).filter(|&at| at != 1).chain([500]).collect();
    assert_eq!(app.chosen(), expected);
}

#[test]
fn what_leaves_is_chosen_no_more_and_what_comes_is_not_chosen() {
    let mut app = App::new(100, 1.0, 95.0);
    app.press(0);
    app.holding(false, true);
    app.key(Pressed::Named(NamedKey::End));
    app.holding(false, false);
    let gone = app.entries.remove(4);
    app.entries.push(Key::from(500_usize));
    app.changed();
    app.entries.insert(4, gone);
    app.changed();
    let expected: Vec<u64> = (0..100).filter(|&at| at != 4).collect();
    assert_eq!(app.chosen(), expected);
}

#[test]
fn choosing_all_is_the_persons_alone() {
    let mut app = App::new(100, 1.0, 95.0);
    let feed = app.feed();
    let agent = Origin::Agent(7);
    let done = app.signals.caused_by(agent, || {
        app.ui.as_origin(agent, |ui| ui.ask(feed, "choose_all"))
    });
    assert_eq!(done, Err(Refused::ThePersons));
    let done = app
        .signals
        .caused_by(agent, || app.ui.as_origin(agent, |ui| ui.ask(feed, "next")));
    assert_eq!(done, Ok(()));
    app.settles();
    assert_eq!(app.chosen(), [0]);
}

#[test]
fn far_down_a_long_feed_nothing_moves_either() {
    for scale in SCALES {
        let mut app = App::new(100_000, scale, 95.0);
        app.ui.scroll_to(app.feed(), [0.0, 9_000_000.0]);
        app.settles();
        for _ in 0..40 {
            app.wheel(-83.0, scale);
        }
        for _ in 0..40 {
            app.wheel(7.0, scale);
        }
    }
}

/// ADR-0404: "all but these".
#[test]
fn an_entry_left_out_that_goes_and_comes_back_stays_left_out() {
    let mut app = App::new(100, 1.0, 95.0);
    app.press(1);
    app.holding(true, false);
    app.key(Pressed::Character("a".to_owned()));
    app.press(1);
    app.holding(false, false);
    assert!(!app.chosen().contains(&1), "left out");
    let gone = app.entries.remove(1);
    app.changed();
    app.entries.insert(1, gone);
    app.changed();
    assert!(!app.chosen().contains(&1), "gone, back, still left out");
}
