//! The example `application` tested without a window, as whoever writes a program on uwui tests theirs:
//! opened whole, used by role and name as a person uses it, and read.

use std::collections::HashSet;
use std::process::Command;
use std::time::Duration;

use uwui::host::{TargetId, TargetSize};
use uwui::tree::{RootSettings, Ui};
use uwui_desktop::testing::{self, Role, Tested, Windowless};

#[path = "../examples/application.rs"]
#[expect(dead_code, reason = "the tests open the program without its `main`")]
mod application;

use application::Application;
use application::view::{self, Shown};

fn open() -> Tested<Windowless<Application>> {
    testing::open(
        application::look::look(),
        application::window(),
        Application::default(),
    )
}

#[test]
fn its_view_runs_once_and_one_label_changed_draws_one_element() {
    let look = application::look::look();
    let mut ui = Ui::new(look.fonts);
    ui.declare_kinds(&look.kinds).expect("declared once");
    ui.set_style(&look.sheets, &look.themes).expect("its look");
    let size = TargetSize::new([720, 480], 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let shown = Shown::new(&ui);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    let mut ran = 0;
    ui.view(root, |children| {
        ran += 1;
        view::main(children, shown);
    });
    // The list builds its rows once a frame gave it its height.
    while ui.needs_frame(TargetId::MAIN) {
        ui.frame(TargetId::MAIN);
    }

    shown
        .rows
        .update(&2, |name| "Milk".clone_into(name))
        .expect("the third row");
    let (_, stats) = ui.frame(TargetId::MAIN);
    assert_eq!((stats.painted, stats.built), (1, 0), "{stats:?}");
    assert!(!ui.needs_frame(TargetId::MAIN));

    // A row more is built, and neither the bar nor the rows that show already.
    shown.rows.push(40, "Eggs".to_owned());
    let (_, stats) = ui.frame(TargetId::MAIN);
    assert!(stats.built <= 1, "{stats:?}");
    assert_eq!(ran, 1);
    let problems: Vec<String> = ui.problems().map(ToString::to_string).collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_name_written_then_added_is_the_lists_last_row() {
    let mut app = open();
    app.find(Role::TextInput, "name").write("Milk");
    app.find(Role::Button, "Add").press();
    // Added below the forty rows that it starts with.
    app.find(Role::List, "").scroll(100.0);
    app.shows("Milk");
    app.find(Role::Button, "Remove").press();
    app.hides("Row 41");
    assert!(
        !app.tree().contains("ListItem \"Milk\"") && app.tree().contains("Row 40"),
        "Remove takes the last row away:\n{}",
        app.tree()
    );
}

#[test]
fn a_row_added_without_a_name_takes_the_next_number() {
    let mut app = open();
    for _ in 0..2 {
        app.find(Role::Button, "Add").press();
    }
    app.find(Role::List, "").scroll(100.0);
    app.shows("Added 1");
    app.shows("Added 2");
}

#[test]
fn the_dialog_closes_by_its_button_and_by_escape() {
    let mut app = open();
    app.find(Role::Button, "About").press();
    app.shows("An application on uwui alone, in a window of its own.");
    app.find(Role::Dialog, "about")
        .find(Role::Button, "Close")
        .press();
    app.hides("An application on uwui alone, in a window of its own.");

    app.find(Role::Button, "About").press();
    app.press_keys("Escape");
    app.hides("An application on uwui alone, in a window of its own.");
}

/// No system chooses a file for a program that a test runs: it says so, and opens nothing on the desktop of who runs it.
#[test]
fn the_menu_that_opens_a_file_says_that_no_system_chooses_one() {
    let mut app = open();
    app.find(Role::Button, "File").press();
    app.find(Role::Menu, "File")
        .find(Role::MenuItem, "Open…")
        .press();
    app.shows("No file can be chosen: the system offers no window that chooses files");
    assert!(!app.tree().contains("Open…"), "the menu closed");

    app.find(Role::Button, "File").press();
    assert!(app.tree().contains("Open…"));
    app.find(Role::Button, "File").press();
    assert!(!app.tree().contains("Open…"), "its button closes it too");
}

#[test]
#[should_panic(expected = "is covered by")]
fn what_the_dialog_covers_cannot_be_pressed() {
    let mut app = open();
    app.find(Role::Button, "About").press();
    app.find(Role::Button, "Add").press();
}

#[test]
fn f11_fills_the_display_and_leaves_it() {
    let mut app = open();
    app.press_keys("F11");
    assert_eq!(app.windows()[0].size, [1920, 1080]);
    app.press_keys("F11");
    assert_eq!(app.windows()[0].size, [720, 480]);
}

/// No system says anything to a program that a test runs.
#[test]
fn the_line_of_the_preferences_says_that_none_is_known() {
    let app = open();
    app.shows("light or dark unsaid, contrast unsaid, text size unsaid, motion unsaid, transparency unsaid");
}

#[test]
fn at_rest_it_asks_for_no_frame() {
    let mut app = open();
    app.wait(Duration::from_secs(60));
    assert!(!app.ui().needs_frame(TargetId::MAIN));
}

#[test]
fn the_window_is_drawn_whole() {
    let app = open();
    let picture = app.picture(TargetId::MAIN);
    assert_eq!(picture.size, [720, 480]);
    // The window's background, its bar and its texts.
    let colors: HashSet<&[u8; 4]> = picture.pixels.as_chunks().0.iter().collect();
    assert!(colors.len() > 10, "{} colours alone", colors.len());
}

#[test]
fn closing_its_only_window_ends_it() {
    let mut app = open();
    app.close();
    assert!(app.windows().is_empty());
}

/// A test that fails, for the next one to run.
#[test]
#[ignore = "it fails, for `a_failure_gives_the_error_the_tree_and_a_picture` to read what it leaves"]
fn it_fails() {
    open().find(Role::Button, "Ad").press();
}

#[test]
fn a_failure_gives_the_error_the_tree_and_a_picture() {
    let output = Command::new(std::env::current_exe().expect("this program"))
        .args(["--ignored", "--exact", "it_fails"])
        .output()
        .expect("this program runs again");
    assert!(!output.status.success());
    let told = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    for part in [
        "no Button \"Ad\"\n  fix: name one that is there: Button \"Add\"",
        "crates/uwui-desktop/tests/application.rs:",
        "\n    Button \"Add\"\n",
    ] {
        let part = part.replace('/', std::path::MAIN_SEPARATOR_STR);
        assert!(told.contains(&part), "without {part:?}:\n{told}");
    }
    let picture = told
        .lines()
        .find_map(|line| line.strip_prefix("picture of window 0: "))
        .unwrap_or_else(|| panic!("no picture:\n{told}"));
    let bytes = std::fs::read(picture).expect("the picture");
    assert!(bytes.starts_with(b"\x89PNG"));
}
