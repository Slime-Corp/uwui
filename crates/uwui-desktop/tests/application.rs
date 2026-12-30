//! The example `application` tested without a window, as whoever writes a program on uwui tests theirs:
//! opened whole, used by role and name as a person uses it, and read.

use std::collections::HashSet;
use std::time::Duration;

use uwui::host::TargetId;
use uwui_desktop::testing::{self, Role, Tested, Windowless};

#[path = "../examples/application.rs"]
#[expect(dead_code, reason = "the tests open the program without its `main`")]
mod application;

use application::Application;

fn open() -> Tested<Windowless<Application>> {
    testing::open(
        application::look::look(),
        application::window(),
        Application::default(),
    )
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
