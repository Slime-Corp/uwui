//! Part 4 of the contract, on a list written out of uwui: rows that a person edits while the list
//! moves under them, typing, then composing with an input method.

use std::rc::Rc;

use slime_input::{ButtonState, Ime, Key as Pressed, KeyCode, KeyEvent, NamedKey};
use uwui::Rect;
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::behaviour::Refused;
use uwui::host::{InputMethod, Person, TargetId, TargetSize, TextQuery, TextUnit};
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::tree::{Element, ElementId, Key, RootSettings, Ui};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::list::List;

const MAIN: TargetId = TargetId::MAIN;
/// The height of the list and of its rows, in logical pixels: five rows show.
const HEIGHT: f32 = 200.0;
const ROW: f32 = 40.0;
const ENTRIES: usize = 20;
/// The entry edited.
const EDITED: &str = "e2";

/// How a person is busy.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Busy {
    Typing,
    Composing,
}

/// A program of tasks: its entries, each a key and a name, those whose name holds `filter` shown.
struct App {
    ui: Ui,
    root: ElementId,
    entries: Vec<(Key, String)>,
    filter: String,
    revision: u64,
    actions: Vec<Action>,
}

impl App {
    fn new() -> Self {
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
        ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        let entries = (0..ENTRIES).map(|at| (Key::from(format!("e{at}")), format!("task {at}")));
        let mut app = Self {
            ui,
            root,
            entries: entries.collect(),
            filter: String::new(),
            revision: 0,
            actions: Vec::new(),
        };
        app.changed(Origin::Program);
        app
    }

    /// The program's data changed, `cause` its doing: a build, and a frame, until none is asked.
    fn changed(&mut self, cause: Origin) {
        self.revision += 1;
        self.frames(cause);
    }

    fn frames(&mut self, cause: Origin) {
        for _ in 0..4 {
            self.build(cause);
            self.ui.frame(MAIN);
            if !self.ui.needs_frame(MAIN) {
                break;
            }
        }
        assert!(!self.ui.needs_frame(MAIN), "it settles");
        self.actions.extend(self.ui.take_actions());
    }

    fn build(&mut self, cause: Origin) {
        let shown: Vec<(Key, String)> = self
            .entries
            .iter()
            .filter(|(_, name)| name.contains(&self.filter))
            .cloned()
            .collect();
        let entries: Rc<[Key]> = shown.iter().map(|(key, _)| key.clone()).collect();
        let (root, revision) = (self.root, self.revision);
        self.ui.as_origin(cause, |ui| {
            ui.build(root, revision, |children| {
                let list = Element::from(List { entries, row: ROW }).style(|s| {
                    s.width(Dimension::Pixels(300.0))
                        .height(Dimension::Pixels(HEIGHT))
                        .shrink(0.0)
                });
                children.add("list", list, |rows| {
                    for key in rows.wanted() {
                        let mut same = shown.iter().filter(|(each, _)| each == key.entry());
                        // One of the same key by its rank, the first for a rank that left.
                        let first = same.clone().next();
                        let entry = same.nth(key.rank() as usize - 1).or(first);
                        let Some((_, name)) = entry else {
                            continue;
                        };
                        rows.add(key, Element::container(), |row| {
                            let name = field::text_field(name).style(|s| {
                                s.width(Dimension::Pixels(150.0))
                                    .fonts(vec!["Noto Sans".to_owned()])
                            });
                            row.add("name", name, |_| {});
                            row.add("done", button("Done"), |_| {});
                        });
                    }
                });
            });
        });
    }

    fn list(&self) -> ElementId {
        self.ui.element_by_path("main/list").expect("a list")
    }

    fn at(&self, path: &str) -> Option<ElementId> {
        self.ui.element_by_path(&format!("main/list/{path}"))
    }

    fn key(&mut self, logical: Pressed, text: Option<&str>) {
        self.ui.key(&KeyEvent {
            physical: KeyCode::Unidentified,
            logical,
            text: text.map(str::to_owned),
            state: ButtonState::Pressed,
            repeat: false,
        });
    }

    fn typed(&mut self, text: &str) {
        self.key(Pressed::Character(text.to_owned()), Some(text));
    }

    fn named(&mut self, key: NamedKey) {
        self.key(Pressed::Named(key), None);
    }

    /// The text around the caret as an input method asks it, what is composed included, and where
    /// the selection lies in it.
    fn around(&mut self) -> (String, usize, usize) {
        let query = TextQuery {
            before: 1000,
            after: 1000,
            unit: TextUnit::Utf8,
            composition: true,
        };
        let around = self.ui.text_around(MAIN, query).expect("a field in use");
        (around.text, around.anchor, around.focus)
    }

    fn undo(&mut self) {
        let mut modifiers = slime_input::Modifiers::default();
        modifiers.control = true;
        self.ui.modifiers(modifiers);
        self.key(Pressed::Character("z".to_owned()), None);
        self.ui.modifiers(slime_input::Modifiers::default());
    }

    /// Where the row of `id` stands in the list, counted in rows from its top as it shows.
    fn row_of(&self, id: ElementId) -> f32 {
        let list = self.ui.rect(self.list()).expect("laid out");
        ((self.ui.rect(id).expect("laid out").y - list.y) / ROW).floor()
    }

    fn committed(&mut self) -> Vec<(Option<ElementId>, String)> {
        let actions = std::mem::take(&mut self.actions);
        actions
            .into_iter()
            .filter_map(|action| match action.kind {
                ActionKind::Committed(FieldValue::Text(text)) => Some((action.element, text)),
                _ => None,
            })
            .collect()
    }

    fn told_waits(&self) -> Vec<&FieldValue> {
        let kinds = self.actions.iter().map(|action| &action.kind);
        kinds
            .filter_map(|kind| match kind {
                ActionKind::Waits(value) => Some(value),
                _ => None,
            })
            .collect()
    }
}

/// A person busy in the field of [`EDITED`], and what it held as they were.
struct Edit {
    app: App,
    busy: Busy,
    field: ElementId,
    around: (String, usize, usize),
}

fn edit(busy: Busy) -> Edit {
    let mut app = App::new();
    let field = app.at(&format!("{EDITED}/name")).expect("in view");
    app.ui.set_focus(Some(field));
    app.typed("!");
    app.named(NamedKey::ArrowLeft);
    app.typed("s");
    if busy == Busy::Composing {
        app.ui.ime(&Ime::Preedit {
            text: "ni".to_owned(),
            cursor: Some((2, 2)),
        });
    }
    app.frames(Origin::Person);
    let _ = app.ui.outputs(MAIN);
    let around = app.around();
    let (text, caret) = match busy {
        Busy::Typing => ("task 2s!", 7),
        Busy::Composing => ("task 2sni!", 9),
    };
    assert_eq!(around, (text.to_owned(), caret, caret));
    app.actions.clear();
    Edit {
        app,
        busy,
        field,
        around,
    }
}

impl Edit {
    /// The text, the caret, the composition and the undo are those of the person's entry still, its
    /// element the same, and the input method was told of no end.
    fn stays(&mut self, what: &str) {
        let Self {
            app,
            busy,
            field,
            around,
        } = self;
        let what = format!("{what}, {busy:?}");
        assert_eq!(app.ui.focus(), Some(*field), "{what}: the focus");
        assert_eq!(app.around(), *around, "{what}: the text and the caret");
        let outputs = app.ui.outputs(MAIN);
        assert_eq!(outputs.input_method, None, "{what}: the input goes on");
        assert_eq!(outputs.text_changed, None, "{what}: no text changed");
        assert!(
            app.told_waits().is_empty() && app.committed().is_empty(),
            "{what}"
        );
    }

    /// The person goes on: they end what they compose, then undo all that they typed.
    fn goes_on(&mut self, what: &str) {
        let (app, busy) = (&mut self.app, self.busy);
        if busy == Busy::Composing {
            app.ui.ime(&Ime::Commit("你".to_owned()));
            assert_eq!(app.around().0, "task 2s你!", "{what}: what was composed");
        }
        app.undo();
        app.undo();
        app.undo();
        assert_eq!(app.around().0, "task 2", "{what}, {busy:?}: undone");
    }
}

/// Runs `case` on an entry typed in, then on one composed in, with the name for its failures.
fn each(case: impl Fn(Edit)) {
    for busy in [Busy::Typing, Busy::Composing] {
        case(edit(busy));
    }
}

fn place(entries: &[(Key, String)], key: &str) -> usize {
    let key = Key::from(key);
    entries
        .iter()
        .position(|(each, _)| *each == key)
        .expect("there")
}

#[test]
fn a_row_moved_by_one_keeps_what_a_person_does_in_it() {
    each(|mut edit| {
        edit.app
            .entries
            .insert(0, (Key::from("new"), "a new one".to_owned()));
        edit.app.changed(Origin::Program);
        assert_eq!(edit.app.row_of(edit.field), 3.0);
        edit.stays("moved by one");
        edit.goes_on("moved by one");
    });
}

#[test]
fn a_row_sent_across_the_edge_is_held_and_a_key_brings_it_back() {
    each(|mut edit| {
        let app = &mut edit.app;
        let at = place(&app.entries, EDITED);
        let entry = app.entries.remove(at);
        app.entries.insert(15, entry);
        app.changed(Origin::Program);
        assert_eq!(app.row_of(edit.field), 15.0, "out of view");
        // Its neighbours are not built: it alone is held.
        assert!(app.at("e15").is_none() && app.at("e14").is_none());
        let list = app.ui.rect(app.list()).expect("laid out");
        // The method's window stands at the list's edge.
        let area = app.ui.outputs(MAIN).input_area.expect("the caret moved");
        assert_eq!(area.y + area.height, list.y + list.height, "{area:?}");
        edit.stays("across the edge");
        let app = &mut edit.app;
        match edit.busy {
            Busy::Typing => app.typed("?"),
            Busy::Composing => {
                app.ui.ime(&Ime::Preedit {
                    text: "nih".to_owned(),
                    cursor: Some((3, 3)),
                });
            }
        }
        app.frames(Origin::Person);
        assert_eq!(app.row_of(edit.field), 4.0, "back in view");
        let area = app.ui.outputs(MAIN).input_area.expect("the caret moved");
        let field = app.ui.rect(edit.field).expect("laid out");
        assert!(area.y >= field.y && area.y + area.height <= field.y + field.height);
        edit.goes_on("brought back");
    });
}

#[test]
fn a_row_scrolled_away_is_held_until_the_person_is_done() {
    each(|mut edit| {
        let list = edit.app.list();
        let app = &mut edit.app;
        app.ui.scroll_to(list, [0.0, 400.0]);
        app.frames(Origin::Person);
        assert!(app.at("e1").is_none() && app.at("e12").is_some());
        edit.stays("scrolled away");
        // Enter does only that: the person did not see what they would commit.
        let app = &mut edit.app;
        app.named(NamedKey::Enter);
        app.frames(Origin::Person);
        assert_eq!(app.row_of(edit.field), 0.0);
        edit.stays("Enter");
        let app = &mut edit.app;
        app.ui.scroll_to(list, [0.0, 400.0]);
        app.frames(Origin::Person);
        app.ui.set_focus(Some(list));
        app.frames(Origin::Person);
        assert!(app.at(EDITED).is_none(), "let go");
        assert_eq!(app.committed().len(), 1);
    });
}

#[test]
fn a_button_out_of_view_is_shown_and_not_pressed() {
    let mut app = App::new();
    let done = app.at("e2/done").expect("in view");
    for key in [NamedKey::Enter, NamedKey::Space] {
        app.ui.set_focus(Some(done));
        app.ui.scroll_to(app.list(), [0.0, 400.0]);
        app.frames(Origin::Person);
        app.actions.clear();
        app.named(key);
        app.frames(Origin::Person);
        assert!(app.actions.is_empty(), "{:?}", app.actions);
        assert_eq!(app.row_of(done), 0.0);
        app.named(key);
        app.frames(Origin::Person);
        assert_eq!(app.actions.len(), 1, "{key:?}: seen, it is pressed");
    }
}

#[test]
fn a_row_removed_by_a_sync_stays_until_the_person_is_done() {
    each(|mut edit| {
        let app = &mut edit.app;
        let at = place(&app.entries, EDITED);
        app.entries.remove(at);
        app.changed(Origin::Program);
        assert_eq!(
            app.row_of(edit.field),
            2.0,
            "where it was, the others around it"
        );
        assert_eq!(app.row_of(app.at("e3").expect("in view")), 3.0);
        assert!(app.ui.is_gone(edit.field));
        // In the tree too, which Tab follows.
        let rows = app.ui.children(app.list()).to_vec();
        assert_eq!(
            rows.iter().position(|&row| Some(row) == app.at(EDITED)),
            Some(2)
        );
        // An agent finds nothing there to act on.
        let asked = app
            .ui
            .as_origin(Origin::Agent(1), |ui| ui.ask(edit.field, "set_value"));
        assert_eq!(asked, Err(Refused::Unavailable));
        // The others move around it still.
        app.entries
            .insert(0, (Key::from("new"), "a new one".to_owned()));
        app.changed(Origin::Program);
        assert_eq!(app.row_of(edit.field), 3.0);
        edit.stays("removed by a sync");
        let app = &mut edit.app;
        // Done, the person's text is told, of an entry that is gone, and the row goes.
        app.ui.set_focus(None);
        let told = app.ui.take_actions();
        assert!(told.iter().any(|action| action.element == Some(edit.field)
            && action.kind == ActionKind::Committed(FieldValue::Text(edit.around.0.clone()))));
        assert!(app.ui.is_gone(edit.field));
        app.frames(Origin::Program);
        assert!(app.at(EDITED).is_none());
        assert_eq!(
            app.row_of(app.at("e3").expect("in view")),
            3.0,
            "its place is closed"
        );
    });
}

#[test]
fn a_row_removed_by_a_sync_then_given_again_is_the_same() {
    each(|mut edit| {
        let app = &mut edit.app;
        let at = place(&app.entries, EDITED);
        let entry = app.entries.remove(at);
        app.changed(Origin::Program);
        app.entries.insert(at, entry);
        app.changed(Origin::Program);
        assert!(!app.ui.is_gone(edit.field));
        edit.stays("given again");
        edit.goes_on("given again");
    });
}

#[test]
fn a_row_that_the_person_removes_goes_at_once() {
    each(|mut edit| {
        let app = &mut edit.app;
        let at = place(&app.entries, EDITED);
        app.entries.remove(at);
        app.ui.let_go(edit.field);
        app.changed(Origin::Person);
        assert!(app.at(EDITED).is_none());
        assert_eq!(app.ui.focus(), None);
        assert_eq!(app.ui.outputs(MAIN).input_method, Some(InputMethod::Off));
        assert_eq!(app.row_of(app.at("e3").expect("in view")), 2.0);
    });
}

#[test]
fn a_row_doubled_keeps_what_a_person_does_in_one() {
    each(|mut edit| {
        let app = &mut edit.app;
        let at = place(&app.entries, EDITED);
        app.entries
            .insert(at + 1, (Key::from(EDITED), "another".to_owned()));
        app.changed(Origin::Program);
        let other = app.at("e2·2/name").expect("shown under its rank");
        assert_eq!(app.ui.field_text(other), Some("another"));
        assert_eq!(app.row_of(edit.field), 2.0);
        assert_eq!(app.row_of(other), 3.0);
        edit.stays("doubled");
        edit.goes_on("doubled");
    });
}

#[test]
fn the_second_of_two_equal_keys_keeps_its_rank_though_the_first_leaves() {
    let mut app = App::new();
    app.entries
        .insert(3, (Key::from(EDITED), "another".to_owned()));
    app.changed(Origin::Program);
    let second = app.at("e2·2/name").expect("shown under its rank");
    app.ui.set_focus(Some(second));
    app.typed("!");
    app.entries.remove(2);
    app.changed(Origin::Program);
    assert_eq!(app.ui.focus(), Some(second));
    assert_eq!(app.around().0, "another!");
    assert!(!app.ui.is_gone(second) && app.at("e2/name").is_none());
    // Done with it, it is the first of its key once the entries change.
    app.ui.set_focus(None);
    app.entries.remove(0);
    app.changed(Origin::Program);
    assert!(app.at("e2/name").is_some() && app.at("e2·2/name").is_none());
}

#[test]
fn a_row_filtered_out_by_its_own_new_name_stays_until_the_person_is_done() {
    let mut app = App::new();
    app.filter = "task".to_owned();
    app.changed(Origin::Person);
    let field = app.at("e2/name").expect("in view");
    app.ui.set_focus(Some(field));
    app.key(Pressed::Character("a".to_owned()), None);
    let selected = app.ui.field_text(field).map(str::len);
    assert_eq!(selected, Some(6));
    for _ in 0..6 {
        app.named(NamedKey::Backspace);
    }
    app.typed("milk");
    app.named(NamedKey::Enter);
    app.frames(Origin::Person);
    let told = app.committed();
    assert_eq!(told, [(Some(field), "milk".to_owned())]);
    app.entries[2].1 = "milk".to_owned();
    // The person's own act, and yet they are not done: the cause alone would take the row away.
    app.changed(Origin::Person);
    assert_eq!(app.ui.focus(), Some(field));
    assert_eq!(app.row_of(field), 2.0);
    app.typed("s");
    assert_eq!(app.around(), ("milks".to_owned(), 5, 5));
    app.ui.set_focus(None);
    app.frames(Origin::Person);
    assert!(app.at("e2").is_none());
}

#[test]
fn a_row_that_a_server_numbers_keeps_what_a_person_does_in_it() {
    each(|mut edit| {
        let app = &mut edit.app;
        let (list, at) = (app.list(), place(&app.entries, EDITED));
        assert!(app.ui.rekey(list, &Key::from(EDITED), 812_u64));
        app.entries[at].0 = Key::from(812_u64);
        app.changed(Origin::Program);
        assert_eq!(app.at("#812/name"), Some(edit.field));
        assert!(app.at(EDITED).is_none() && !app.ui.is_gone(edit.field));
        edit.stays("numbered");
        let app = &mut edit.app;
        // Not a number that another has.
        assert!(!app.ui.rekey(list, &Key::from(812_u64), "e3"));
        edit.goes_on("numbered");
    });
}

#[test]
fn a_row_chosen_that_a_server_numbers_stays_chosen() {
    let mut app = App::new();
    let list = app.list();
    app.ui.set_focus(Some(list));
    for _ in 0..3 {
        app.named(NamedKey::ArrowDown);
    }
    assert!(app.ui.rekey(list, &Key::from(EDITED), 812_u64));
    app.entries[2].0 = Key::from(812_u64);
    app.changed(Origin::Program);
    let meaning = app.ui.meaning_of(list).expect("shown");
    assert_eq!(meaning.value.as_deref(), Some("#812"));
}

#[test]
fn a_number_not_told_leaves_the_old_row_held_beside_the_new() {
    let mut edit = edit(Busy::Typing);
    let at = place(&edit.app.entries, EDITED);
    edit.app.entries[at].0 = Key::from(812_u64);
    edit.app.changed(Origin::Program);
    assert!(edit.app.ui.is_gone(edit.field) && edit.app.at("#812").is_some());
    edit.stays("numbered without a word");
}

#[test]
fn a_text_given_by_a_sync_waits_for_the_person_and_the_program_is_told() {
    each(|mut edit| {
        let app = &mut edit.app;
        app.entries[2].1 = "from afar".to_owned();
        app.changed(Origin::Program);
        assert_eq!(app.around(), edit.around, "{:?}", edit.busy);
        assert_eq!(
            app.told_waits(),
            [&FieldValue::Text("from afar".to_owned())]
        );
        // Told once, though it is given again.
        app.changed(Origin::Program);
        assert_eq!(app.told_waits().len(), 1);
        app.actions.clear();
        edit.stays("a sync");
        // Committed, the person's is the last: the program reads both.
        let app = &mut edit.app;
        app.ui.set_focus(None);
        app.frames(Origin::Person);
        assert_eq!(app.committed(), [(Some(edit.field), edit.around.0.clone())]);
        assert_eq!(app.ui.field_text(edit.field), Some(&*edit.around.0));
        // A program that keeps its own all the same gives it again: nobody types any more.
        app.changed(Origin::Program);
        assert_eq!(app.ui.field_text(edit.field), Some("from afar"));
    });
}

#[test]
fn a_text_that_waited_is_taken_once_the_person_gives_up() {
    each(|mut edit| {
        let app = &mut edit.app;
        app.entries[2].1 = "from afar".to_owned();
        app.changed(Origin::Agent(3));
        assert_eq!(app.around(), edit.around);
        assert_eq!(app.ui.ask(edit.field, "revert"), Ok(()));
        assert_eq!(app.ui.field_text(edit.field), Some("from afar"));
        app.frames(Origin::Person);
        app.ui.set_focus(None);
        app.frames(Origin::Person);
        assert!(
            app.committed().is_empty(),
            "nothing of the person's is left to tell"
        );
    });
}

#[test]
fn a_text_that_answers_the_persons_own_act_applies_at_once() {
    each(|mut edit| {
        let app = &mut edit.app;
        app.entries[2].1 = String::new();
        app.changed(Origin::Person);
        assert_eq!(app.around(), (String::new(), 0, 0), "{:?}", edit.busy);
        assert!(app.told_waits().is_empty());
        // What was composed is no more: the method is told.
        let told = app.ui.outputs(MAIN);
        let ended = matches!(told.input_method, Some(InputMethod::On(_)));
        assert_eq!(ended, edit.busy == Busy::Composing, "{told:?}");
    });
}

#[test]
fn rows_come_while_a_person_edits_one() {
    each(|mut edit| {
        for page in 0..5 {
            let app = &mut edit.app;
            let key = |at: usize| Key::from(format!("page {page} {at}"));
            let before = (0..3).map(|at| (key(at), format!("loaded {at}")));
            app.entries.splice(0..0, before);
            app.entries
                .extend((3..50).map(|at| (key(at), format!("loaded {at}"))));
            app.changed(Origin::Program);
            edit.stays("others load");
        }
        assert_eq!(edit.app.row_of(edit.field), 17.0);
        edit.goes_on("others loaded");
    });
}

#[test]
fn the_list_takes_the_arrows_and_a_press_and_shows_what_it_chose() {
    let mut app = App::new();
    let list = app.list();
    app.ui.set_focus(Some(list));
    for _ in 0..8 {
        app.named(NamedKey::ArrowDown);
    }
    app.frames(Origin::Person);
    let value = |app: &App| app.ui.meaning_of(list).and_then(|meaning| meaning.value);
    assert_eq!(value(&app).as_deref(), Some("e7"));
    assert_eq!(
        app.ui.scroll(list),
        Some([0.0, 120.0]),
        "as little as it can"
    );
    let Rect { x, y, width, .. } = app.ui.rect(list).expect("laid out");
    app.ui.pointer_moved(x + width - 30.0, y + ROW * 1.5);
    app.ui
        .pointer_button(slime_input::MouseButton::Left, ButtonState::Pressed);
    app.ui
        .pointer_button(slime_input::MouseButton::Left, ButtonState::Released);
    assert_eq!(value(&app).as_deref(), Some("e4"));
    assert_eq!(
        app.ui
            .as_origin(Origin::Agent(1), |ui| ui.ask(list, "next")),
        Ok(())
    );
    app.frames(Origin::Person);
    assert_eq!(value(&app).as_deref(), Some("e5"));
}

#[test]
fn a_row_filtered_out_by_its_own_new_name_while_the_person_composes() {
    let mut app = App::new();
    app.filter = "task".to_owned();
    app.changed(Origin::Person);
    let field = app.at("e2/name").expect("in view");
    app.ui.set_focus(Some(field));
    app.key(Pressed::Character("a".to_owned()), None);
    let selected = app.ui.field_text(field).map(str::len);
    assert_eq!(selected, Some(6));
    for _ in 0..6 {
        app.named(NamedKey::Backspace);
    }
    app.typed("milk");
    app.named(NamedKey::Enter);
    app.frames(Origin::Person);
    app.ui.ime(&Ime::Preedit {
        text: "ni".to_owned(),
        cursor: Some((2, 2)),
    });
    app.frames(Origin::Person);
    let _ = app.ui.outputs(MAIN);
    let around = app.around();
    assert_eq!(around, ("milkni".to_owned(), 6, 6));
    app.committed();
    app.entries[2].1 = "milk".to_owned();
    app.changed(Origin::Person);
    assert_eq!(app.ui.focus(), Some(field));
    assert_eq!(app.around(), around);
    let outputs = app.ui.outputs(MAIN);
    assert_eq!((outputs.input_method, outputs.text_changed), (None, None));
    app.ui.ime(&Ime::Commit("你".to_owned()));
    assert_eq!(app.around().0, "milk你");
    app.ui.set_focus(None);
    app.frames(Origin::Person);
    assert!(app.at("e2").is_none());
}

#[test]
fn an_agent_is_refused_in_a_row_whose_entry_left() {
    use uwui_agent::interface::{Action as AgentAction, Request};
    use uwui_agent::page::Page;
    let mut app = App::new();
    let field = app.at("e2/name").expect("in view");
    app.ui.set_focus(Some(field));
    app.frames(Origin::Person);
    app.entries.remove(2);
    app.changed(Origin::Program);
    let done = app.at("e2/done").expect("held");
    assert!(app.ui.is_gone(done) && !app.ui.typing_in(MAIN));
    app.actions.clear();
    let request = Request::Act {
        element: "main/list/e2/done".to_owned(),
        action: AgentAction::Press,
    };
    let answer = uwui::agents::answer(&mut app.ui, &request, 7, Page::new(100, 1 << 20), || false);
    let told = app.ui.take_actions();
    assert!(
        answer.is_err() && told.is_empty(),
        "{:?}, {told:?}",
        answer.map(|_| ())
    );
}

#[test]
fn a_space_typed_in_a_held_row_out_of_view_is_typed() {
    let mut edit = edit(Busy::Typing);
    let app = &mut edit.app;
    app.ui.scroll_to(app.list(), [0.0, 400.0]);
    app.frames(Origin::Person);
    app.key(Pressed::Named(NamedKey::Space), Some(" "));
    app.frames(Origin::Person);
    assert_eq!(app.around().0, "task 2s !");
    assert_eq!(app.row_of(edit.field), 0.0, "shown again");
}

/// ADR-0402: "The program is told once".
#[test]
fn review_each_other_text_that_waits_is_told_and_the_first_one_given_again_takes_it_back() {
    let mut edit = edit(Busy::Typing);
    let app = &mut edit.app;
    for text in ["from afar", "from further"] {
        app.entries[2].1 = text.to_owned();
        app.changed(Origin::Program);
    }
    assert_eq!(app.told_waits().len(), 2, "told for each");
    app.entries[2].1 = "task 2".to_owned();
    app.changed(Origin::Program);
    assert_eq!(
        app.told_waits().len(),
        2,
        "nothing says that none waits any more"
    );
    assert_eq!(app.ui.ask(edit.field, "revert"), Ok(()));
    assert_eq!(app.ui.field_text(edit.field), Some("task 2"));
}
