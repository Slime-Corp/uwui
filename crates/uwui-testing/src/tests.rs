//! What the crate does and says, on a small program of its own, without a host's window.

use std::time::Duration;

use uwui::action::{ActionKind, FieldValue};
use uwui::declaration::{Actions, Declaration};
use uwui::host::{TargetId, TargetSize};
use uwui::style::{Dimension, FlexDirection};
use uwui::text::{Fonts, literal};
use uwui::theme::{StyleSheet, Theme};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{
    Element, ElementId, ElementState, Notification, NotificationKind, RootSettings, Ui,
};

use crate::{Picture, Program, Role, Tested, Window};

/// A column of a field, two buttons, one of them disabled, a box to check, what the field last gave,
/// and a list of a hundred rows.
struct Small {
    ui: Ui,
    root: ElementId,
    given: String,
    add: Option<ElementId>,
    checked: bool,
    revision: u64,
    open: bool,
    /// When the button "Never" changes next, and whether it is disabled then.
    turns_at: Option<(Instant, bool)>,
    turns: u32,
    /// The declared actions, for a button "Later" that runs one of them.
    actions: Option<Actions>,
}

impl Small {
    fn new() -> Self {
        let mut fonts = Fonts::new();
        let font = include_bytes!("../../uwui/tests/look/Geist.ttf");
        fonts.register(font).expect("a font that reads");
        let mut ui = Ui::new(fonts);
        let sheet = include_str!("../../uwui/tests/look/tests.style.kdl");
        let base = include_str!("../../uwui/tests/look/base.theme.kdl");
        let dark = include_str!("../../uwui/tests/look/dark.theme.kdl");
        let themes = [("base", base), ("dark", dark)];
        ui.declare_kinds(uwui_components::KINDS)
            .expect("declared once");
        ui.set_style(
            &[StyleSheet::from_text("tests.style", sheet)],
            &themes.map(|(name, text)| Theme::from_text(name, text)),
        )
        .expect("the look of uwui's tests reads");
        ui.set_now(Instant::from_nanos(1));
        let size = TargetSize::new([300, 200], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        });
        let mut small = Self {
            ui,
            root,
            given: "nothing yet".to_owned(),
            add: None,
            checked: false,
            revision: 0,
            open: true,
            turns_at: None,
            turns: 0,
            actions: None,
        };
        small.build();
        small
    }

    fn build(&mut self) {
        let (given, checked, add) = (self.given.as_str(), self.checked, &mut self.add);
        let mut added = None;
        let never = &mut added;
        let later = self.actions.as_ref();
        let later = later.map(|actions| actions.bare_call("later").expect("a declared action"));
        self.ui.build(self.root, self.revision, |children| {
            children.add("name", Element::text_field("").named("name"), |_| {});
            *add = Some(children.add("add", Element::button("Add"), |_| {}));
            *never = Some(children.add("never", Element::button("Never"), |_| {}));
            if let Some(later) = later {
                children.add("later", Element::button("Later").runs(later), |_| {});
            }
            children.add(
                "done",
                uwui_components::check_box(literal("Done"), checked),
                |_| {},
            );
            children.add("given", Element::label(given), |_| {});
            let below = Element::scroll().style(|s| {
                s.direction(FlexDirection::Column)
                    .height(Dimension::Pixels(60.0))
                    .shrink(0.0)
            });
            children.add("below", below, |children| {
                for row in 0..100_u64 {
                    let label = Element::label(format!("Row {row}")).style(|s| s.shrink(0.0));
                    children.add(row, label, |_| {});
                }
            });
        });
        if let Some(never) = added {
            self.ui
                .set_state(never, ElementState::default().disabled(true));
        }
    }
}

impl Program for Small {
    fn ui(&self) -> &Ui {
        &self.ui
    }

    fn ui_mut(&mut self) -> &mut Ui {
        &mut self.ui
    }

    fn windows(&self) -> Vec<Window> {
        self.open
            .then(|| Window::new(TargetId::MAIN, "Small", [300, 200]))
            .into_iter()
            .collect()
    }

    fn turn(&mut self, now: Instant) {
        self.turns += 1;
        self.ui.set_now(now);
        for action in self.ui.take_actions() {
            match action.kind {
                ActionKind::Press if action.element == self.add => {
                    self.ui
                        .notify(Notification::new(NotificationKind::Information, "Added"));
                }
                ActionKind::Changed(FieldValue::Text(text)) => self.given = text,
                ActionKind::Changed(FieldValue::Checked(checked))
                | ActionKind::Committed(FieldValue::Checked(checked)) => self.checked = checked,
                _ => {}
            }
            self.revision += 1;
        }
        self.build();
        if let Some((_, disabled)) = self.turns_at.filter(|&(at, _)| now >= at) {
            let never = self.ui.element_by_path("main/never").expect("a button");
            let state = ElementState::default().disabled(disabled);
            self.ui.set_state(never, state);
            self.turns_at = None;
        }
        let shown = FrameShown::simulated(now);
        self.ui.set_frame_shown(TargetId::MAIN, shown);
        let _ = self.ui.frame(TargetId::MAIN);
    }

    fn turn_asked(&self) -> bool {
        self.turns_at.is_some()
    }

    fn wait_for_wake(&mut self, _: Duration) -> bool {
        // It has no thread.
        false
    }

    fn ask_to_close(&mut self, _: TargetId) {
        self.open = false;
    }

    fn picture(&self, _: TargetId) -> Result<Picture, String> {
        Ok(Picture::new([1, 2], vec![255; 8]))
    }
}

fn small() -> Tested<Small> {
    Tested::new(Small::new(), Instant::from_nanos(1))
}

/// The message of the panic that `act` ends on.
fn failure(act: impl FnOnce(&mut Tested<Small>)) -> String {
    let mut tested = small();
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act(&mut tested)))
        .expect_err("a failure");
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => (*payload.downcast::<&str>().expect("a message")).to_owned(),
    }
}

#[test]
fn what_is_written_replaces_what_the_field_held() {
    let mut app = small();
    app.find(Role::TextInput, "name").write("Milk and é");
    app.shows("Milk and é");
    app.find(Role::TextInput, "name").write("Tea");
    assert_eq!(
        app.find(Role::TextInput, "name").meaning().value.as_deref(),
        Some("Tea")
    );
    app.find(Role::TextInput, "name").write("");
    app.hides("Tea");
}

#[test]
fn two_presses_are_two_clicks_and_time_passes_when_asked() {
    let mut app = small();
    app.find(Role::CheckBox, "Done").press();
    assert!(app.find(Role::CheckBox, "Done").meaning().state.checked);
    app.find(Role::CheckBox, "Done").press();
    assert!(!app.find(Role::CheckBox, "Done").meaning().state.checked);

    app.find(Role::Button, "Add").press();
    app.shows("Added");
    app.wait(Duration::from_secs(60));
    app.hides("Added");
}

#[test]
fn a_button_that_changes_before_the_press_is_pressed_as_it_is_then() {
    let mut app = small();
    app.wait(Duration::from_secs(1));
    // Enabled during the time that a person takes before the press.
    app.program.turns_at = Some((app.now + Duration::from_millis(300), false));
    app.find(Role::Button, "Never").press();

    let told = failure(|app| {
        app.program.turns_at = Some((app.now, false));
        app.wait(Duration::from_secs(1));
        app.program.turns_at = Some((app.now + Duration::from_millis(300), true));
        app.find(Role::Button, "Never").press();
    });
    assert!(told.starts_with("Button \"Never\" is disabled"), "{told}");
}

#[test]
fn a_button_whose_action_cannot_run_is_disabled_too() {
    let actions = Actions::new([Declaration::new("later", "Later", "tests")]);
    let actions = actions.expect("one action");
    let mut app = small();
    let program = &mut app.program;
    program.ui.set_actions(actions.clone());
    program.actions = Some(actions);
    program.revision += 1;
    program.build();
    app.find(Role::Button, "Later").press();

    app.program
        .ui
        .set_unavailable("later", Some("not before noon"));
    app.settle();
    assert!(
        app.tree().contains("Button \"Later\", disabled"),
        "{}",
        app.tree()
    );
    let press = || app.find(Role::Button, "Later").press();
    let told = std::panic::catch_unwind(std::panic::AssertUnwindSafe(press));
    let told = told.expect_err("a press on it fails");
    let told = told.downcast_ref::<String>().expect("a text");
    assert!(told.starts_with("Button \"Later\" is disabled"), "{told}");
}

#[test]
fn a_program_at_rest_is_given_no_turn() {
    let mut app = small();
    let before = app.program.turns;
    app.wait(Duration::from_secs(3600));
    assert!(
        app.program.turns - before <= 2,
        "{} turns at rest",
        app.program.turns - before
    );
}

#[test]
fn what_is_out_of_sight_shows_once_scrolled_to() {
    let mut app = small();
    let message = failure(|app| app.shows("Row 99"));
    assert_eq!(
        message,
        "Label \"Row 99\" says \"Row 99\" out of sight\n  \
         fix: scroll what holds it into sight first: `find` it, then `scroll`"
    );
    app.find(Role::ScrollView, "").scroll(1000.0);
    app.shows("Row 99");
}

#[test]
fn the_tree_is_read_as_text() {
    let mut app = small();
    app.find(Role::TextInput, "name").write("Milk");
    let tree = app.tree();
    let first: Vec<&str> = tree.lines().take(7).collect();
    assert_eq!(
        first,
        [
            "window 0 \"Small\", 300 x 200",
            "  TextInput \"name\" holding \"Milk\", focused",
            "  Button \"Add\"",
            "  Button \"Never\", disabled",
            "  CheckBox \"Done\", not checked",
            "  Label \"Milk\"",
            "  ScrollView",
        ]
    );
    assert!(
        tree.contains("\n    Label \"Row 99\", out of sight\n"),
        "{tree}"
    );
    app.close();
    assert_eq!(app.tree(), "no window is open\n");
}

#[test]
fn a_failure_says_what_was_found_instead() {
    let missing = failure(|app| drop(app.find(Role::Button, "Ad")));
    assert_eq!(
        missing,
        "no Button \"Ad\"\n  fix: name one that is there: Button \"Add\", Button \"Never\"; `tree` tells \
         them all"
    );
    let unsaid = failure(|app| app.shows("never"));
    assert_eq!(
        unsaid,
        "nothing says \"never\"\n  fix: ask for all that one says: near it, Button \"Never\""
    );
    let disabled = failure(|app| app.find(Role::Button, "Never").press());
    assert_eq!(
        disabled,
        "Button \"Never\" is disabled\n  fix: do first what enables it, as a person would"
    );
    let textless = failure(|app| app.find(Role::Button, "Add").write("a"));
    assert_eq!(
        textless,
        "Button \"Add\" takes no text\n  fix: write in a `TextInput`, or `press` this one"
    );
    let ended = failure(|app| {
        app.close();
        drop(app.find(Role::Button, "Add"));
    });
    assert_eq!(
        ended,
        "no Button \"Add\": the program ended, or has no window open\n  fix: look for it before the \
         window closes, or open one"
    );
    let ended = failure(|app| {
        app.close();
        app.press_keys("Enter");
    });
    assert_eq!(
        ended,
        "cannot press keys: the program ended, or has no window open\n  fix: do it before the window \
         closes, or open one"
    );
    let ended = failure(|app| {
        app.close();
        app.wait_to_show("Read");
    });
    assert!(
        ended.starts_with("cannot wait: the program ended"),
        "{ended}"
    );
    let late = failure(|app| app.wait_to_show("Read"));
    assert_eq!(
        late,
        "\"Read\" did not show within 10 s; wakes of the interface by the program's threads meanwhile: \
         0\n  fix: have the thread send what it has by a channel of `uwui::tasks`, and a task of the program's \
         write it in a signal; `tree` tells what shows"
    );
    let keys = failure(|app| app.press_keys("Hop+A"));
    assert!(
        keys.starts_with("no such keys: `Hop` is not a modifier"),
        "{keys}"
    );
}

#[test]
fn a_program_that_runs_on_with_something_wrong_fails_its_test() {
    let told = failure(|app| {
        app.program.ui.set_style(&[], &[]).expect("no look at all");
        app.wait(Duration::ZERO);
    });
    assert!(
        told.starts_with("the program runs on with what is wrong in it:\n"),
        "{told}"
    );
    assert!(told.contains("names no font\n  fix: "), "{told}");
}

#[test]
fn the_actions_that_no_agent_may_run_are_listed() {
    let mut app = small();
    assert_eq!(app.actions_kept_from_agents(), [""; 0]);
    let declared = ["pay", "find", "sign"].map(|name| {
        let declared = Declaration::new(name, name, "tests").described("What it does.");
        match name {
            "find" => declared.for_agents(),
            _ => declared,
        }
    });
    let actions = Actions::new(declared).expect("three actions");
    app.program.ui.set_actions(actions);
    assert_eq!(app.actions_kept_from_agents(), ["pay", "sign"]);
    let directory = std::env::temp_dir().join(format!("uwui-testing-kept-{}", std::process::id()));
    let told = crate::report::report(&app.program, "a test", &directory);
    assert!(
        told.contains("\nactions that no agent may run: pay, sign\n"),
        "{told}"
    );
    std::fs::remove_dir_all(&directory).expect("the test's own directory");
}

#[test]
fn a_report_holds_the_tree_and_the_path_of_a_picture_that_reads() {
    let app = small();
    let directory = std::env::temp_dir().join(format!("uwui-testing-{}", std::process::id()));
    let told = crate::report::report(&app.program, "module::a test", &directory);
    let path = directory.join("module-a_test-0.png");
    assert!(
        told.contains("what module::a test shows:\nwindow 0 \"Small\""),
        "{told}"
    );
    assert!(
        told.ends_with(&format!("picture of window 0: {}\n", path.display())),
        "{told}"
    );
    let file = std::fs::File::open(&path).expect("the picture");
    let reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    assert_eq!((reader.info().width, reader.info().height), (1, 2));
    std::fs::remove_dir_all(&directory).expect("the test's own directory");
}
