//! Part 7 of the contract, Q15: an element in a line of text, while an input method composes on
//! either side of it, and what takes it away whole.

use std::task::Waker;

use slime_input::{
    ButtonState, Ime, Key as Pressed, KeyCode, KeyEvent, Modifiers, MouseButton, NamedKey,
};
use uwui::Rect;
use uwui::action::Origin;
use uwui::host::{Event, Input, Person, TargetId, TargetSize, TextUnit};
use uwui::shortcuts::Platform;
use uwui::signals::{self, Signal, Signals};
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::time::{EventTime, Instant};
use uwui::tree::{Element, ElementId, Key, RootSettings, Ui};
use uwui_e1_widgets::mentions::{Mentions, Piece, Pieces};

const MAIN: TargetId = TargetId::MAIN;
const AGENT: Origin = Origin::Agent(7);

/// A message whose persons are boxes of 40 by 16 logical pixels, *tall* of 40 by 50.
struct App {
    signals: Signals,
    ui: Ui,
    root: ElementId,
    pieces: Signal<Pieces>,
    area: bool,
    scale: f32,
    width: f32,
    revision: u64,
    told: Option<Rect>,
}

fn text(letters: &str) -> Piece {
    Piece::Text(letters.to_owned())
}

fn person(name: &'static str) -> Piece {
    Piece::Element(Key::from(name))
}

fn compose(letters: &str) -> Ime {
    Ime::Preedit {
        text: letters.to_owned(),
        cursor: Some((letters.len(), letters.len())),
    }
}

impl App {
    fn new(pieces: Pieces) -> Self {
        Self::sized(pieces, false, 1.0, 300.0)
    }

    fn sized(pieces: Pieces, area: bool, scale: f32, width: f32) -> Self {
        let signals = Signals::new(Waker::noop().clone());
        let mut fonts = Fonts::new();
        for file in ["NotoSans.ttf", "NotoSansHebrew.ttf"] {
            let path = format!("{}/../uwui/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            fonts
                .register(std::fs::read(path).expect("the test font"))
                .expect("a font");
        }
        let mut ui = Ui::new(fonts);
        ui.set_platform(Platform::Linux);
        ui.check_frames(true);
        let size = [(400.0 * scale) as u32, (300.0 * scale) as u32];
        ui.set_target_size(MAIN, TargetSize::new(size, scale).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        let pieces = signals.enter(|| signals::signal(pieces));
        let mut app = Self {
            signals,
            ui,
            root,
            pieces,
            area,
            scale,
            width,
            revision: 0,
            told: None,
        };
        app.settles();
        let field = app.field();
        app.signals.enter(|| app.ui.set_focus(Some(field)));
        app.settles();
        app
    }

    fn turn(&mut self) {
        self.revision += 1;
        let (root, revision, pieces) = (self.root, self.revision, self.pieces);
        let (area, width) = (self.area, self.width);
        let height = if area { 150.0 } else { 30.0 };
        self.signals.enter(|| {
            self.ui.as_origin(Origin::Program, |ui| {
                ui.build(root, revision, |children| {
                    let field = Element::from(Mentions::new(pieces, area)).style(|s| {
                        s.width(Dimension::Pixels(width))
                            .height(Dimension::Pixels(height))
                            .fonts(vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()])
                    });
                    children.add("field", field, |rows| {
                        for key in rows.wanted() {
                            let tall = key.entry() == &Key::from("tall");
                            let body = Element::container().style(|s| {
                                s.width(Dimension::Pixels(40.0))
                                    .height(Dimension::Pixels(if tall { 50.0 } else { 16.0 }))
                                    .shrink(0.0)
                            });
                            rows.add(key, body, |_| {});
                        }
                    });
                });
            });
            self.ui.frame(MAIN);
        });
    }

    fn settles(&mut self) {
        for _ in 0..8 {
            self.turn();
            if !self.signals.enter(|| self.ui.needs_frame(MAIN)) {
                // Told when it changes alone.
                self.told = self.ui.outputs(MAIN).input_area.or(self.told);
                return;
            }
        }
        panic!("it settles");
    }

    fn give(&mut self, pieces: Pieces) {
        self.signals.enter(|| self.pieces.set(pieces));
        self.settles();
    }

    fn field(&self) -> ElementId {
        self.ui.element_by_path("main/field").expect("a field")
    }

    fn chips(&self) -> Vec<Rect> {
        let chips = self.ui.children(self.field()).iter();
        let mut chips: Vec<Rect> = chips.map(|&id| self.ui.rect(id).expect("a box")).collect();
        chips.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).expect("numbers"));
        chips
    }

    fn chip(&self) -> Rect {
        let chips = self.chips();
        assert_eq!(chips.len(), 1, "one chip");
        chips[0]
    }

    /// Where the input method is told the caret is, in the frame shown.
    fn caret(&mut self) -> Rect {
        self.told.expect("the input method is told")
    }

    fn ime(&mut self, ime: &Ime) {
        self.signals.enter(|| self.ui.ime(ime));
        self.settles();
    }

    fn typed(&mut self, letters: &str) {
        for letter in letters.chars() {
            self.key(
                Pressed::Character(letter.to_string()),
                Some(&letter.to_string()),
            );
        }
    }

    fn named(&mut self, key: NamedKey) {
        self.key(Pressed::Named(key), None);
    }

    fn key(&mut self, logical: Pressed, text: Option<&str>) {
        let key = KeyEvent {
            physical: KeyCode::Unidentified,
            logical,
            text: text.map(str::to_owned),
            state: ButtonState::Pressed,
            repeat: false,
        };
        self.signals.enter(|| self.ui.key(&key));
        self.settles();
    }

    fn chord(&mut self, letter: &str) {
        let mut control = Modifiers::default();
        control.control = true;
        self.ui.modifiers(control);
        self.key(Pressed::Character(letter.to_owned()), None);
        self.ui.modifiers(Modifiers::default());
    }

    fn caret_at(&mut self, byte: usize) {
        let field = self.field();
        self.signals
            .enter(|| self.ui.select_text(field, byte, byte));
        self.settles();
    }

    fn input(&mut self, input: Input<'_>) {
        self.signals.enter(|| {
            let at = EventTime::simulated(Instant::ZERO);
            self.ui.event(Event::new(MAIN, at, input));
        });
        self.settles();
    }

    fn held(&self) -> Pieces {
        self.signals.enter(|| self.pieces.get())
    }
}

/// "ab", the chip, "cd": the caret after "ab" at 2, after the chip at 5.
fn named_one() -> Pieces {
    vec![text("ab"), person("ada"), text("cd")]
}

#[test]
fn a_composition_shows_where_it_is_written_on_either_side_of_an_element() {
    for scale in [1.0, 1.25, 2.0] {
        let mut app = App::sized(named_one(), false, scale, 300.0);
        let before = app.chip();
        assert_eq!([before.width, before.height], [40.0 * scale, 16.0 * scale]);
        // Before it: the caret at its left, which a composition pushes by its own width.
        app.caret_at(2);
        let at = app.caret();
        assert!((at.x - before.x).abs() <= 1.0, "{at:?} beside {before:?}");
        app.ime(&compose("kana"));
        let (caret, chip) = (app.caret(), app.chip());
        assert!((caret.x - chip.x).abs() <= 1.0, "{caret:?} beside {chip:?}");
        let pushed = chip.x - before.x;
        assert!(pushed > 20.0 * scale, "pushed by {pushed}");
        assert!((caret.x - at.x - pushed).abs() <= 1.0);
        assert_eq!(
            app.held(),
            named_one(),
            "nothing of it is the program's yet"
        );
        app.ime(&compose(""));
        assert_eq!(app.chip(), before, "given up, it is back");
        // After it: the chip stays, the caret goes from its right.
        app.caret_at(5);
        let at = app.caret();
        assert!((at.x - before.x - before.width).abs() <= 1.0, "{at:?}");
        app.ime(&compose("kana"));
        assert_eq!(app.chip(), before);
        assert!((app.caret().x - at.x - pushed).abs() <= 1.0);
        app.ime(&Ime::Commit("K".to_owned()));
        assert_eq!(app.held(), [text("ab"), person("ada"), text("Kcd")]);
        assert_eq!(app.chip(), before);
    }
}

#[test]
fn an_element_alone_is_composed_around() {
    let mut app = App::new(vec![person("ada")]);
    let alone = app.chip();
    app.caret_at(3);
    assert!((app.caret().x - alone.x - 40.0).abs() <= 1.0);
    app.ime(&compose("ka"));
    assert_eq!(app.chip(), alone);
    app.ime(&Ime::Commit("か".to_owned()));
    app.caret_at(0);
    app.ime(&compose("ka"));
    assert!((app.caret().x - app.chip().x).abs() <= 1.0);
    app.ime(&Ime::Commit("x".to_owned()));
    assert_eq!(app.held(), [text("x"), person("ada"), text("か")]);
    // Two beside each other, and the caret between them.
    let mut app = App::new(vec![person("ada"), person("alan")]);
    app.caret_at(3);
    app.ime(&compose("ka"));
    let (caret, chips) = (app.caret(), app.chips());
    assert!(chips[1].x > chips[0].x + 50.0, "{chips:?}");
    assert!((caret.x - chips[1].x).abs() <= 1.0);
    app.ime(&Ime::Commit("k".to_owned()));
    assert_eq!(app.held(), [person("ada"), text("k"), person("alan")]);
}

#[test]
fn arrows_step_over_it_and_a_press_falls_on_its_nearer_side() {
    let mut app = App::new(named_one());
    app.caret_at(2);
    let left = app.caret().x;
    app.named(NamedKey::ArrowRight);
    assert!((app.caret().x - left - 40.0).abs() <= 1.0, "one step");
    app.named(NamedKey::ArrowLeft);
    assert_eq!(app.caret().x, left);
    let chip = app.chip();
    for (x, caret) in [(chip.x + 5.0, chip.x), (chip.x + 35.0, chip.x + 40.0)] {
        let field = app.ui.rect(app.field()).expect("a box");
        let y = field.y + field.height - 3.0;
        app.signals.enter(|| {
            app.ui.pointer_moved(x, y);
            app.ui
                .pointer_button(MouseButton::Left, ButtonState::Pressed);
            app.ui
                .pointer_button(MouseButton::Left, ButtonState::Released);
        });
        app.settles();
        assert!((app.caret().x - caret).abs() <= 1.0, "pressed at {x}");
        // Two presses at another place are no double one.
        app.caret_at(0);
    }
}

#[test]
fn what_erases_takes_it_whole_and_its_program_reads_it_gone() {
    let gone: Pieces = vec![text("abcd")];
    let around = |before, after, unit| Input::EditAround {
        before,
        after,
        selection: false,
        write_after: "",
        unit,
    };
    // By the person's keys.
    for (at, key) in [(5, NamedKey::Backspace), (2, NamedKey::Delete)] {
        let mut app = App::new(named_one());
        let chip = app.chip();
        app.caret_at(at);
        app.named(key);
        assert_eq!(app.held(), gone, "{key:?}");
        assert!(app.chips().is_empty());
        assert!((app.caret().x - chip.x).abs() <= 1.0);
        // Undone, it is back with its key; done again, gone.
        app.chord("z");
        assert_eq!(app.held(), named_one(), "{key:?} undone");
        assert_eq!(app.chip(), chip);
        app.chord("y");
        assert_eq!(app.held(), gone);
    }
    // By an input method, in each unit: a part of it takes nothing.
    for (unit, whole) in [
        (TextUnit::Utf8, 3),
        (TextUnit::Utf16, 1),
        (TextUnit::CodePoint, 1),
    ] {
        let mut app = App::new(named_one());
        app.caret_at(5);
        if whole > 1 {
            app.input(around(whole - 1, 0, unit));
            assert_eq!(app.held(), named_one(), "half of it, in {unit:?}");
        }
        app.input(around(whole, 0, unit));
        assert_eq!(app.held(), gone, "before, in {unit:?}");
        let mut app = App::new(named_one());
        app.caret_at(2);
        app.input(around(0, whole, unit));
        assert_eq!(app.held(), gone, "after, in {unit:?}");
        // While it composes on either side, what it composes stays.
        for (at, before, after) in [(5, whole, 0), (2, 0, whole)] {
            let mut app = App::new(named_one());
            app.caret_at(at);
            app.ime(&compose("ka"));
            app.input(around(before, after, unit));
            app.ime(&Ime::Commit("K".to_owned()));
            assert_eq!(
                app.held(),
                [text("abKcd")],
                "composing at {at}, in {unit:?}"
            );
        }
    }
    // By a composition in place of a selection that holds it, and by a key.
    for composed in [false, true] {
        let mut app = App::new(named_one());
        let field = app.field();
        app.signals.enter(|| app.ui.select_text(field, 1, 6));
        app.settles();
        if composed {
            app.ime(&compose("ka"));
            app.ime(&Ime::Commit("K".to_owned()));
        } else {
            app.typed("K");
        }
        assert_eq!(app.held(), [text("aKd")]);
        app.chord("z");
        assert_eq!(app.held(), named_one());
    }
}

#[test]
fn the_right_one_goes_among_several() {
    let pieces = vec![
        person("ada"),
        text("a"),
        person("alan"),
        text("b"),
        person("grace"),
    ];
    let mut app = App::new(pieces);
    assert_eq!(app.chips().len(), 3);
    // Bytes: ada 0..3, a, alan 4..7, b, grace 8..11.
    app.caret_at(7);
    app.named(NamedKey::Backspace);
    assert_eq!(app.held(), [person("ada"), text("ab"), person("grace")]);
    app.ime(&compose("ka"));
    app.ime(&Ime::Disabled);
    app.named(NamedKey::Home);
    app.named(NamedKey::Delete);
    assert_eq!(app.held(), [text("akab"), person("grace")]);
}

#[test]
fn the_character_it_stands_as_names_no_element_whoever_writes_it() {
    let forged = "x\u{fffc}y";
    let mut app = App::new(named_one());
    app.caret_at(0);
    app.ime(&compose(forged));
    assert_eq!(app.ui.children(app.field()).len(), 1);
    app.ime(&Ime::Commit(forged.to_owned()));
    let mut now = vec![text("xyab"), person("ada"), text("cd")];
    assert_eq!(app.held(), now, "committed by an input method");
    app.caret_at(0);
    app.key(Pressed::Character("\u{fffc}".to_owned()), Some("\u{fffc}"));
    assert_eq!(app.held(), now, "typed");
    app.input(Input::Paste(forged));
    now[0] = text("xyxyab");
    assert_eq!(app.held(), now, "pasted");
    // An agent, who writes all of it, once the person no longer types.
    app.signals.enter(|| app.ui.set_focus(None));
    app.settles();
    let field = app.field();
    let written = app
        .signals
        .enter(|| app.ui.as_origin(AGENT, |ui| ui.set_value(field, forged)));
    app.settles();
    assert!(written);
    assert_eq!(app.held(), [text("xy")]);
    assert!(app.chips().is_empty());
    // The program that writes it among its letters names none either.
    app.give(vec![text(forged), person("ada")]);
    assert_eq!(app.chips().len(), 1);
}

#[test]
fn elements_wrap_with_the_text_and_raise_their_line() {
    let pieces = vec![
        text("one two three "),
        person("ada"),
        text(" four "),
        person("tall"),
        text(" five six"),
    ];
    let mut app = App::sized(pieces, true, 1.0, 140.0);
    let field = app.ui.rect(app.field()).expect("a box");
    let chips = app.chips();
    assert_eq!(chips.len(), 2);
    assert_eq!([chips[1].width, chips[1].height], [40.0, 50.0]);
    for chip in &chips {
        assert!(
            chip.x >= field.x && chip.x + chip.width <= field.x + field.width,
            "{chip:?} in {field:?}"
        );
    }
    assert!(
        chips[0].y + chips[0].height <= chips[1].y + 1.0,
        "{chips:?} on lines apart"
    );
    // A composition at its line's end pushes the tall one down, and the caret stays beside it.
    let caret_at = "one two three \u{fffc} four ".len();
    app.caret_at(caret_at);
    let caret = app.caret();
    assert!((caret.x - chips[1].x).abs() <= 1.0 && caret.y >= chips[1].y - 1.0);
    app.ime(&compose("nihon go"));
    let (caret, moved) = (app.caret(), app.chips()[1]);
    assert_ne!(moved, chips[1]);
    // At a break, the caret shows at the end of the line above, or beside it.
    assert!(
        (caret.x - moved.x).abs() <= 1.0 || caret.y < moved.y,
        "{caret:?} {moved:?}"
    );
    app.ime(&compose(""));
    assert_eq!(app.chips(), chips);
}

#[test]
fn it_stands_among_letters_from_right_to_left() {
    // Hebrew, the element, Hebrew: what is written before it shows at its right.
    let mut app = App::new(vec![text("אב"), person("ada"), text("גד")]);
    let before = app.chip();
    app.caret_at(4);
    assert!((app.caret().x - before.x - before.width).abs() <= 1.0);
    app.ime(&compose("הו"));
    let (caret, chip) = (app.caret(), app.chip());
    assert!(
        chip.x < before.x - 5.0,
        "the line starts at the right: pushed left"
    );
    assert!(
        (caret.x - chip.x - chip.width).abs() <= 1.0,
        "{caret:?} {chip:?}"
    );
    app.ime(&Ime::Commit("הו".to_owned()));
    app.caret_at("אבהו\u{fffc}".len());
    assert!((app.caret().x - app.chip().x).abs() <= 1.0);
    app.named(NamedKey::Backspace);
    assert_eq!(app.held(), [text("אבהוגד")]);
}

#[test]
fn elements_given_while_a_person_composes_wait_and_theirs_win() {
    let mut app = App::new(named_one());
    app.caret_at(5);
    app.ime(&compose("ka"));
    app.give(vec![text("other "), person("alan")]);
    assert_eq!(app.ui.children(app.field()).len(), 1);
    let ada = app.ui.element_by_path("main/field/ada");
    assert!(ada.is_some(), "what the person writes beside stays");
    // Given up with nothing typed, what the program gave comes.
    app.ime(&compose(""));
    assert!(app.ui.element_by_path("main/field/alan").is_some());
    assert!(app.ui.element_by_path("main/field/ada").is_none());
    // Committed, the person's stands.
    app.give(named_one());
    app.caret_at(5);
    app.ime(&compose("ka"));
    app.give(vec![text("other "), person("alan")]);
    app.ime(&Ime::Commit("K".to_owned()));
    assert_eq!(app.held(), [text("ab"), person("ada"), text("Kcd")]);
    assert!(app.ui.element_by_path("main/field/ada").is_some());
    // The same letters with another element is another text.
    app.signals.enter(|| app.ui.set_focus(None));
    app.settles();
    app.give(vec![text("ab"), person("alan"), text("Kcd")]);
    assert!(app.ui.element_by_path("main/field/alan").is_some());
    assert_eq!(app.chips().len(), 1);
}
