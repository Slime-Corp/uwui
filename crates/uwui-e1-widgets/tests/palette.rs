//! Part 6 of the contract, on a palette of commands composed out of uwui: a layer that an element
//! declares, one test for each of its rules, and the keys that move a list under a field.

use std::rc::Rc;
use std::task::Waker;
use std::time::Duration;

use slime_input::{ButtonState, Ime, Key as Pressed, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui::Rect;
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::declaration::{Actions, Call, Declaration};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Along, PERSON_ROOT_DELAY};
use uwui::tree::{Element, ElementId, Key, Opens, RootSettings, Side, Ui};
use uwui_accesskit::ScreenReaderTree;
use uwui_accesskit::accesskit::{Node, Role};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::list::List;
use uwui_e1_widgets::palette::{Commands, palette};

const MAIN: TargetId = TargetId::MAIN;
const AGENT: Origin = Origin::Agent(7);
const SHOWN: Instant = Instant::from_nanos(1_000_000_000);
/// The commands: agents run all but the first.
const COMMANDS: [&str; 9] = [
    "erase", "open", "save", "save as", "close", "copy", "paste", "undo", "redo",
];

fn actions() -> Actions {
    let each = COMMANDS.iter().map(|&name| {
        let declared = Declaration::new(name.replace(' ', "_"), name, "file").described("Does it.");
        if name == "erase" {
            declared
        } else {
            declared.for_agents()
        }
    });
    Actions::new(each).expect("a set of actions")
}

fn commands() -> Commands {
    let actions = actions();
    let each = COMMANDS.iter().map(|name| {
        let call: Call = actions
            .bare_call(&name.replace(' ', "_"))
            .expect("declared");
        ((*name).to_owned(), call)
    });
    each.collect()
}

/// A field, a button that opens a palette, another that is guarded, and a list whose first row
/// opens one too.
struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    at: Instant,
    commands: Signal<Commands>,
    open: Signal<bool>,
    revision: u64,
    entries: Vec<Key>,
    /// Whether the program gives the button that opens the palette.
    opener: bool,
    left: Vec<Action>,
}

const OPENER: &str = "main/opener";
const SEARCH: &str = "palette/around/search";

impl App {
    fn new() -> Self {
        let mut ui = Ui::new(Fonts::new());
        ui.check_frames(true);
        ui.set_target_size(MAIN, TargetSize::new([800, 600], 1.0).expect("a size"));
        ui.set_actions(actions());
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        let signals = Signals::new(Waker::noop().clone());
        let commands = signals.enter(|| signals::signal(commands()));
        let mut app = Self {
            ui,
            signals: signals.clone(),
            root,
            at: SHOWN,
            commands,
            open: signals.enter(|| signals::signal(false)),
            revision: 0,
            entries: (0..20).map(|at| Key::from(format!("r{at}"))).collect(),
            opener: true,
            left: Vec::new(),
        };
        app.build();
        app.frame();
        // The rows of the list, built once it is laid out.
        app.frame();
        app.open = signals.enter(|| palette(app.id(OPENER), commands));
        for path in ["main/guarded/opener", "main/list/r0"] {
            signals.enter(|| palette(app.id(path), commands));
        }
        app.frame();
        app.after(PERSON_ROOT_DELAY);
        app
    }

    fn build(&mut self) {
        self.revision += 1;
        let entries: Rc<[Key]> = self.entries.iter().cloned().collect();
        let opener = self.opener;
        self.ui.build(self.root, self.revision, |children| {
            let sized = |element: Element, height: f32| {
                element.style(|s| {
                    s.width(Dimension::Pixels(100.0))
                        .height(Dimension::Pixels(height))
                        .shrink(0.0)
                })
            };
            children.add("field", sized(field::text_field(""), 40.0), |_| {});
            children.add_slot("other", sized(button("Other"), 40.0));
            if opener {
                children.add_slot("opener", sized(button("Commands"), 40.0));
            }
            children.add("guarded", Element::container().guarded(1), |children| {
                children.add_slot("opener", sized(button("Guarded"), 40.0));
            });
            let list = List { entries, row: 30.0 };
            children.add("list", sized(Element::from(list), 90.0), |rows| {
                for key in rows.wanted() {
                    rows.add_slot(key, button("Row"));
                }
            });
        });
    }

    fn frame(&mut self) {
        self.after(Duration::from_millis(4));
    }

    /// A frame `later` than the last, the handlers and what they woke run before it.
    fn after(&mut self, later: Duration) {
        self.at = self.at + later;
        self.ui
            .set_frame_shown(MAIN, FrameShown::simulated(self.at));
        for _ in 0..2 {
            let left = self.signals.dispatch(&mut self.ui);
            self.left.extend(left);
            self.signals.update(&mut self.ui, self.at);
        }
        self.build();
        self.ui.frame(MAIN);
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(path)
            .unwrap_or_else(|| panic!("no {path}"))
    }

    fn rect(&self, path: &str) -> Rect {
        self.ui.rect(self.id(path)).expect("laid out")
    }

    fn is_open(&self) -> bool {
        self.ui.element_by_path("palette").is_some()
    }

    fn click(&mut self, x: f32, y: f32) {
        self.ui.pointer_moved(x, y);
        self.ui
            .pointer_button(MouseButton::Left, ButtonState::Pressed);
        self.ui
            .pointer_button(MouseButton::Left, ButtonState::Released);
    }

    fn click_on(&mut self, path: &str) {
        let at = self.rect(path);
        self.click(at.x + 5.0, at.y + 5.0);
    }

    fn press(&mut self, path: &str, origin: Origin) {
        let element = Some(self.id(path));
        self.ui.act(Action {
            element,
            kind: ActionKind::Press,
            origin,
        });
    }

    fn key(&mut self, key: NamedKey) {
        self.ui.key(&event(Pressed::Named(key), None));
    }

    fn typed(&mut self, text: &str) {
        for letter in text.chars() {
            let letter = letter.to_string();
            self.ui
                .key(&event(Pressed::Character(letter.clone()), Some(&letter)));
        }
    }

    /// The person opens the palette from the field, by the program's shortcut.
    fn opened(&mut self) {
        self.ui.set_focus(Some(self.id("main/field")));
        self.open_by(Origin::Person);
        assert!(self.is_open());
    }

    fn open_by(&mut self, origin: Origin) {
        let open = self.open;
        self.signals.caused_by(origin, || open.set(true));
        self.frame();
    }

    /// The names of the commands found, the active one marked.
    fn shown(&self) -> Vec<String> {
        let rows = self.ui.children(self.id("palette/around/commands"));
        let named = rows.iter().map(|&row| {
            let meaning = self.ui.meaning_of(row).expect("a row");
            if meaning.state.selected {
                format!("[{}]", meaning.name)
            } else {
                meaning.name
            }
        });
        named.collect()
    }

    /// The commands that reached the program, and who ran them.
    fn ran(&mut self) -> Vec<(String, Origin)> {
        let left = std::mem::take(&mut self.left);
        let ran = left.into_iter().filter_map(|action| match action.kind {
            ActionKind::Run(call) => Some((call.name().to_owned(), action.origin)),
            _ => None,
        });
        ran.collect()
    }
}

fn event(logical: Pressed, text: Option<&str>) -> KeyEvent {
    KeyEvent {
        physical: KeyCode::Unidentified,
        logical,
        text: text.map(str::to_owned),
        state: ButtonState::Pressed,
        repeat: false,
    }
}

#[test]
fn the_arrows_move_the_list_while_the_field_has_the_focus() {
    let mut app = App::new();
    app.click_on(OPENER);
    app.frame();
    let search = app.id(SEARCH);
    assert_eq!(app.ui.focus(), Some(search), "though the pointer opened it");
    app.typed("s");
    app.frame();
    assert_eq!(
        app.shown(),
        ["[erase]", "save", "save as", "close", "paste"]
    );
    app.key(NamedKey::ArrowDown);
    app.key(NamedKey::ArrowDown);
    app.frame();
    assert_eq!(app.shown()[2], "[save as]");
    assert_eq!(app.ui.focus(), Some(search));
    // Around, and into view: four rows of thirty pixels show.
    for _ in 0..3 {
        app.key(NamedKey::ArrowUp);
    }
    app.frame();
    assert_eq!(app.shown()[4], "[paste]");
    let [row, list] =
        ["commands/paste", "commands"].map(|at| app.rect(&format!("palette/around/{at}")));
    assert!(
        row.y >= list.y && row.y + row.height <= list.y + list.height,
        "{row:?} {list:?}"
    );
    app.key(NamedKey::Enter);
    app.frame();
    assert_eq!(app.ran(), [("paste".to_owned(), Origin::Person)]);
    assert!(!app.is_open());
}

#[test]
fn a_screen_reader_reads_the_command_that_is_active_under_the_field() {
    let mut app = App::new();
    app.opened();
    app.key(NamedKey::ArrowDown);
    app.frame();
    let mut tree = ScreenReaderTree::new(MAIN);
    tree.tree_requested();
    let update = tree
        .update(Some(&mut app.ui), true, || Node::new(Role::Window))
        .expect("asked");
    let field = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Command"));
    let (id, field) = field.expect("the field");
    assert_eq!(update.focus, *id);
    let active = field.active_descendant().expect("a row is active");
    let (_, row) = update
        .nodes
        .iter()
        .find(|(id, _)| *id == active)
        .expect("read");
    assert_eq!((row.label(), row.is_selected()), (Some("open"), Some(true)));
}

#[test]
fn what_is_typed_finds_its_commands_before_enter_runs_one() {
    let mut app = App::new();
    app.opened();
    // Between two frames: Enter runs what the letters before it found.
    app.typed("undo");
    app.key(NamedKey::Enter);
    app.frame();
    assert_eq!(app.ran(), [("undo".to_owned(), Origin::Person)]);
}

#[test]
fn an_input_method_that_composes_takes_the_keys_that_the_palette_claims() {
    let mut app = App::new();
    app.opened();
    app.ui.ime(&Ime::Preedit {
        text: "sa".to_owned(),
        cursor: Some((2, 2)),
    });
    app.key(NamedKey::ArrowDown);
    app.key(NamedKey::Enter);
    app.frame();
    assert_eq!(app.shown()[0], "[erase]");
    assert!(app.ran().is_empty() && app.is_open());
    app.ui.ime(&Ime::Commit("sa".to_owned()));
    app.frame();
    assert_eq!(app.shown(), ["[save]", "save as"]);
}

#[test]
fn it_closes_with_its_owner_and_keeps_its_state_through_builds() {
    let mut app = App::new();
    app.opened();
    app.typed("sa");
    app.frame();
    let search = app.id(SEARCH);
    // The commands change under it: the same field, what is typed in it kept.
    let commands = app.commands;
    let signals = app.signals.clone();
    signals.caused_by(Origin::Program, || {
        commands.update(|commands| commands.retain(|(name, _)| name != "save"));
    });
    app.frame();
    assert_eq!(app.id(SEARCH), search);
    assert_eq!(app.ui.field_text(search), Some("sa"));
    assert_eq!(app.shown(), ["[save as]"]);
    app.opener = false;
    app.frame();
    app.frame();
    assert!(!app.is_open());
    assert_eq!(app.ui.focus(), Some(app.id("main/field")));
}

#[test]
fn escape_and_a_press_outside_close_it_though_the_program_gives_it_still() {
    let mut app = App::new();
    app.opened();
    app.key(NamedKey::Escape);
    assert!(!app.is_open(), "at once");
    app.frame();
    assert!(!app.is_open());
    app.opened();
    app.click(700.0, 500.0);
    assert!(!app.is_open());
    app.frame();
    // A press on what opened it closes it, once: it does not open again under the button.
    app.click_on(OPENER);
    app.frame();
    assert!(app.is_open());
    app.click_on(OPENER);
    app.frame();
    app.frame();
    assert!(!app.is_open());
    // The program and the interface agree on it: the next press opens it.
    app.click_on(OPENER);
    app.frame();
    assert!(app.is_open());
}

#[test]
fn a_key_claimed_in_a_layer_where_an_agent_wrote_is_the_agents() {
    let mut app = App::new();
    let other = app.id("main/other");
    app.ui.build(other, 1, |children| {
        children.layer("sheet", Opens::top(20.0).focus(), |children| {
            let claims = Element::container().keys(&[NamedKey::Enter]);
            children.add("around", claims, |children| {
                children.add("field", field::text_field(""), |_| {});
            });
        });
    });
    app.frame();
    let [around, typed] = ["sheet/around", "sheet/around/field"].map(|at| app.id(at));
    for by in [Origin::Person, AGENT] {
        app.ui.as_origin(by, |ui| ui.set_value(typed, "x"));
        app.left.clear();
        app.key(NamedKey::Enter);
        app.frame();
        let told = app
            .left
            .iter()
            .find(|action| action.element == Some(around));
        let told = told.expect("claimed");
        assert_eq!(
            (&told.kind, told.origin),
            (&ActionKind::Key(NamedKey::Enter), by)
        );
    }
}

#[test]
fn a_key_claimed_in_a_layer_that_an_agent_built_again_is_the_agents() {
    for by in [Origin::Program, AGENT] {
        let mut app = App::new();
        let other = app.id("main/other");
        for (revision, origin) in [(1, Origin::Person), (2, by)] {
            app.ui.as_origin(origin, |ui| {
                ui.build(other, revision, |children| {
                    children.layer("sheet", Opens::top(20.0).focus(), |children| {
                        let claims = Element::container().keys(&[NamedKey::Enter]);
                        children.add("around", claims, |children| {
                            children.add("field", field::text_field(""), |_| {});
                            children.add("said", Element::label(format!("{revision}")), |_| {});
                        });
                    });
                });
            });
            app.frame();
        }
        app.left.clear();
        app.key(NamedKey::Enter);
        app.frame();
        let around = app.id("sheet/around");
        let mut told = app.left.iter();
        let told = told.find(|action| action.element == Some(around));
        assert_eq!(told.expect("claimed").origin.is_agent(), by == AGENT);
    }
}

/// A layer open from the button *Other* while a counter is above 0, which only goes down when the
/// layer is left: a program slow to answer.
fn layered(app: &mut App, opens: Opens) -> Signal<u32> {
    let other = app.id("main/other");
    let signals = app.signals.clone();
    signals.enter(|| {
        let open = signals::signal(1_u32);
        let mut revision = 0;
        signals::effect(move |ui| {
            revision += 1;
            ui.build(other, revision, |children| {
                if open.get() > 0 {
                    children.layer("sheet", opens, |children| {
                        children.add("keep", button("Keep"), |_| {});
                    });
                }
            });
        });
        open
    })
}

#[test]
fn a_layer_left_stays_closed_until_its_builder_gives_it_no_more() {
    let mut app = App::new();
    let open = layered(&mut app, Opens::beside(Side::Below, Along::Start));
    app.frame();
    let sheet = |app: &App| app.ui.element_by_path("sheet").is_some();
    assert!(sheet(&app));
    app.click(700.0, 500.0);
    app.frame();
    let told = std::mem::take(&mut app.left);
    let left = ActionKind::LayerLeft {
        key: Key::from("sheet"),
        closed: true,
    };
    assert!(
        told.iter()
            .any(|action| action.kind == left && action.element == Some(app.id("main/other")))
    );
    let signals = app.signals.clone();
    // The program gives it still: closed all the same.
    signals.caused_by(Origin::Program, || open.set(2));
    app.frame();
    assert!(!sheet(&app));
    for (given, shown) in [(0, false), (1, true)] {
        signals.caused_by(Origin::Program, || open.set(given));
        app.frame();
        assert_eq!(sheet(&app), shown);
    }
}

#[test]
fn a_layer_that_asks_first_is_told_and_stays() {
    let mut app = App::new();
    let opens = Opens::beside(Side::Below, Along::Start).asks().focus();
    let open = layered(&mut app, opens);
    app.frame();
    let kept = app.id("sheet/keep");
    assert_eq!(app.ui.focus(), Some(kept));
    let leaves: [fn(&mut App); 3] = [
        |app| app.key(NamedKey::Escape),
        |app| app.click(700.0, 500.0),
        // F6 leaves the layers that close, and does not wait for this one.
        |app| app.key(NamedKey::F6),
    ];
    for leave in leaves {
        app.ui.set_focus(Some(kept));
        app.left.clear();
        leave(&mut app);
        app.frame();
        assert_eq!(app.id("sheet/keep"), kept);
        let left = ActionKind::LayerLeft {
            key: Key::from("sheet"),
            closed: false,
        };
        let told = app.left.iter().filter(|action| action.kind == left);
        assert_eq!(told.count(), 1);
    }
    let signals = app.signals.clone();
    signals.caused_by(Origin::Program, || open.set(0));
    app.frame();
    assert!(app.ui.element_by_path("sheet").is_none());
}

#[test]
fn the_focus_goes_back_to_what_had_it_else_to_its_owner_and_stays_where_the_person_moved_it() {
    let mut app = App::new();
    app.opened();
    app.key(NamedKey::Escape);
    app.frame();
    assert_eq!(app.ui.focus(), Some(app.id("main/field")));
    // Nothing had it: its owner takes it.
    app.ui.set_focus(None);
    app.open_by(Origin::Person);
    assert_eq!(app.ui.focus(), Some(app.id(SEARCH)));
    app.key(NamedKey::Escape);
    app.frame();
    assert_eq!(app.ui.focus(), Some(app.id(OPENER)));
    // Moved meanwhile, it stays.
    app.opened();
    let other = app.id("main/other");
    app.ui.set_focus(Some(other));
    let open = app.open;
    app.signals
        .clone()
        .caused_by(Origin::Program, || open.set(false));
    app.frame();
    assert!(!app.is_open());
    assert_eq!(app.ui.focus(), Some(other));
}

#[test]
fn it_keeps_its_meaning_though_its_owner_scrolls_out_of_view_or_leaves_the_list() {
    let mut app = App::new();
    let list = app.id("main/list");
    app.press("main/list/r0", Origin::Person);
    app.frame();
    let search = app.id(SEARCH);
    // Moved by the person, so that the layer alone keeps the row.
    app.ui.set_focus(Some(app.id("main/field")));
    app.ui.scroll_to(list, [0.0, 400.0]);
    app.frame();
    app.frame();
    assert!(app.ui.element_by_path("main/list/r1").is_none(), "gone");
    assert_eq!(app.id(SEARCH), search);
    assert_eq!(app.ui.meaning_of(search).expect("read").name, "Command");
    // A sync removes the entry: the palette is the person's still.
    app.entries.remove(0);
    app.frame();
    app.frame();
    assert_eq!(app.id(SEARCH), search);
    app.ui.set_focus(Some(search));
    app.key(NamedKey::Escape);
    app.frame();
    app.frame();
    // The focus goes back to the row, which stays for it, then goes.
    let row = app.id("main/list/r0");
    assert_eq!(app.ui.focus(), Some(row));
    app.ui.set_focus(None);
    app.frame();
    assert!(app.ui.element_by_path("main/list/r0").is_none(), "let go");
}

#[test]
fn its_guard_is_its_owners() {
    let mut app = App::new();
    app.press("main/guarded/opener", AGENT);
    app.frame();
    assert!(!app.is_open());
    app.press("main/guarded/opener", Origin::Person);
    app.frame();
    app.after(PERSON_ROOT_DELAY);
    let search = app.id(SEARCH);
    app.ui.as_origin(AGENT, |ui| ui.set_value(search, "undo"));
    app.press("palette/around/commands/open", AGENT);
    app.frame();
    assert_eq!(app.shown().len(), COMMANDS.len());
    assert!(app.ran().is_empty() && app.is_open());
    app.press("palette/around/commands/open", Origin::Person);
    app.frame();
    assert_eq!(app.ran(), [("open".to_owned(), Origin::Person)]);
}

#[test]
fn opened_by_an_agent_it_takes_no_focus() {
    let mut app = App::new();
    let field = app.id("main/field");
    app.ui.set_focus(Some(field));
    app.press(OPENER, AGENT);
    app.frame();
    assert!(app.is_open());
    assert_eq!(app.ui.focus(), Some(field));
    app.typed("a");
    assert_eq!(app.ui.field_text(field), Some("a"));
    app.key(NamedKey::Enter);
    app.frame();
    assert!(app.ran().is_empty());
}

#[test]
fn a_key_runs_nothing_of_the_persons_in_a_palette_that_an_agent_searched() {
    let mut app = App::new();
    // Untouched, the person's Enter runs what is the person's.
    app.opened();
    app.key(NamedKey::Enter);
    app.frame();
    assert_eq!(app.ran(), [("erase".to_owned(), Origin::Person)]);
    for (query, ran) in [("era", None), ("und", Some("undo"))] {
        app.opened();
        let search = app.id(SEARCH);
        app.ui.as_origin(AGENT, |ui| ui.set_value(search, query));
        app.frame();
        assert_eq!(app.shown().len(), 1, "searched by the agent");
        app.key(NamedKey::Enter);
        app.frame();
        let ran = ran.map(|name: &str| (name.to_owned(), AGENT));
        assert_eq!(app.ran(), Vec::from_iter(ran));
        app.frame();
    }
    // Nor in one that an agent opened, though the person goes there.
    app.open_by(AGENT);
    app.ui.set_focus(Some(app.id(SEARCH)));
    app.key(NamedKey::Enter);
    app.frame();
    assert_eq!(app.ran(), []);
    // Its row pressed, which the person sees, runs it.
    app.opened();
    let search = app.id(SEARCH);
    app.ui.as_origin(AGENT, |ui| ui.set_value(search, "era"));
    app.after(PERSON_ROOT_DELAY);
    app.after(PERSON_ROOT_DELAY);
    app.click_on("palette/around/commands/erase");
    app.frame();
    assert_eq!(app.ran(), [("erase".to_owned(), Origin::Person)]);
}

#[test]
fn an_agents_search_waits_while_the_person_types_there() {
    let mut app = App::new();
    app.opened();
    app.typed("sa");
    app.frame();
    let search = app.id(SEARCH);
    app.ui.as_origin(AGENT, |ui| ui.set_value(search, "erase"));
    app.frame();
    assert_eq!(app.ui.field_text(search), Some("sa"));
    let kept = FieldValue::Text("erase".to_owned());
    assert!(
        !app.left
            .iter()
            .any(|action| action.kind == ActionKind::Changed(kept.clone()))
    );
}

/// ADR-0382: "The palette that an agent opened, or whose field it wrote in, gives the person's Enter no
/// such action". ADR-0403, rule 3: the row that the person saw after their last key is theirs.
#[test]
fn review_the_persons_enter_in_a_palette_that_an_agent_opened_or_searched() {
    let mut told = Vec::new();
    for searched in [false, true] {
        for arrows in [false, true] {
            let mut app = App::new();
            if searched {
                app.opened();
                let search = app.id(SEARCH);
                app.ui.as_origin(AGENT, |ui| ui.set_value(search, "era"));
            } else {
                app.open_by(AGENT);
                app.ui.set_focus(Some(app.id(SEARCH)));
            }
            app.frame();
            if arrows {
                for key in [NamedKey::ArrowDown, NamedKey::ArrowUp] {
                    app.key(key);
                    app.frame();
                    app.frame();
                }
            }
            app.key(NamedKey::Enter);
            app.frame();
            told.push((searched, arrows, app.ran()));
        }
    }
    println!(
        "(searched by the agent, else opened by it; the person moved first; what ran) {told:#?}"
    );
    let theirs = vec![("erase".to_owned(), Origin::Person)];
    for (searched, arrows, ran) in told {
        let expected = if arrows { theirs.clone() } else { Vec::new() };
        assert_eq!(ran, expected, "searched: {searched}, arrows: {arrows}");
    }
}

/// ADR-0404: "Escape and a press outside close it and tell its owner, unless declared to ask first".
#[test]
fn review_a_modal_layer_stays_at_a_press_outside_and_nobody_is_told() {
    // For comparison, the same press outside the same layer, not modal.
    let mut app = App::new();
    layered(&mut app, Opens::top(20.0).focus());
    app.frame();
    app.left.clear();
    app.click(700.0, 500.0);
    app.frame();
    app.frame();
    assert!(app.ui.element_by_path("sheet").is_none(), "closed");
    let left = |action: &Action| matches!(action.kind, ActionKind::LayerLeft { .. });
    assert!(app.left.iter().any(left), "its owner told");

    let mut app = App::new();
    layered(&mut app, Opens::top(20.0).modal().focus());
    app.frame();
    app.left.clear();
    app.click(700.0, 500.0);
    app.frame();
    app.frame();
    assert!(app.ui.element_by_path("sheet").is_some(), "still open");
    let left = |action: &Action| matches!(action.kind, ActionKind::LayerLeft { .. });
    assert!(!app.left.iter().any(left), "nobody told");
    app.key(NamedKey::Escape);
    app.frame();
    assert!(
        app.ui.element_by_path("sheet").is_none(),
        "Escape closes it"
    );
    assert!(app.left.iter().any(left), "its owner told");
}

/// `docs/debt.md`: "A guard does not follow a layer opened over a person's root". ADR-0403, rule 5.
#[test]
fn review_an_agent_and_the_layer_that_a_persons_root_opens() {
    use uwui_agent::interface::{Action as AgentAction, Request};
    use uwui_agent::page::Page;
    // The same tree in a root of the program's, then in one of the person's.
    for person in [false, true] {
        let mut app = App::new();
        let settings = RootSettings {
            person,
            ..RootSettings::on(MAIN)
        };
        let asked = app.ui.add_root("asked", settings, |s| s);
        app.ui.build(asked, 1, |children| {
            children.add("who", button("Who"), |children| {
                children.layer(
                    "agents",
                    Opens::beside(Side::Below, Along::Start),
                    |layer| {
                        layer.add("all", button("All"), |_| {});
                    },
                );
            });
        });
        app.frame();
        app.frame();
        app.after(PERSON_ROOT_DELAY);
        app.after(PERSON_ROOT_DELAY);
        let pressed = ["asked/who", "agents/all"].map(|path| {
            assert!(app.ui.element_by_path(path).is_some(), "{path} is there");
            let request = Request::Act {
                element: path.to_owned(),
                action: AgentAction::Press,
            };
            let ui = &mut app.ui;
            let answer = app
                .signals
                .enter(|| uwui::agents::answer(ui, &request, 7, Page::new(100, 1 << 20), || false));
            answer.is_ok()
        });
        println!(
            "a person's root: {person}; an agent presses what opened the layer, what is in it: {pressed:?}"
        );
        assert_eq!(pressed, [!person; 2]);
    }
}
