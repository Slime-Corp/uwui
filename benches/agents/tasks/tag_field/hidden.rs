use super::{App, Role, open};

/// Types `text` in the field.
fn write(app: &mut App, text: &str) {
    app.find(Role::TextInput, "New tag").write(text);
}

fn give(app: &mut App, tag: &str) {
    write(app, tag);
    app.press_keys("Enter");
}

fn typed(app: &mut App) -> String {
    let field = app.find(Role::TextInput, "New tag");
    field.meaning().value.clone().unwrap_or_default()
}

#[test]
fn it_starts_with_two_tags() {
    let mut app = open();
    app.shows("Tags: rust, ui");
    app.shows("rust");
    app.shows("ui");
    app.find(Role::Button, "Remove rust");
    app.find(Role::Button, "Remove ui");
}

#[test]
fn enter_gives_a_tag_and_empties_the_field() {
    let mut app = open();
    give(&mut app, "  Linux ");
    app.shows("Tags: rust, ui, linux");
    app.find(Role::Button, "Remove linux");
    assert_eq!(typed(&mut app), "");
}

#[test]
fn the_field_keeps_the_focus_for_the_next() {
    let mut app = open();
    give(&mut app, "a");
    let focused = app.find(Role::TextInput, "New tag").meaning().state.focused;
    assert!(focused, "{}", app.tree());
    app.press_keys("b");
    app.press_keys("Enter");
    app.shows("Tags: rust, ui, a, b");
}

#[test]
fn a_comma_does_as_enter() {
    let mut app = open();
    write(&mut app, "wayland,");
    app.shows("Tags: rust, ui, wayland");
    assert_eq!(typed(&mut app), "");
    app.press_keys("x");
    assert_eq!(typed(&mut app), "x");
}

#[test]
fn an_empty_field_gives_nothing() {
    let mut app = open();
    give(&mut app, "  ");
    write(&mut app, ",");
    app.shows("Tags: rust, ui");
}

#[test]
fn a_field_left_gives_nothing_and_keeps_its_text() {
    let mut app = open();
    write(&mut app, "linux");
    app.find(Role::Button, "Remove ui").press();
    app.shows("Tags: rust");
    assert_eq!(typed(&mut app), "linux");
}

#[test]
fn a_tag_there_already_is_told_until_the_next_letter() {
    let mut app = open();
    app.hides("rust is there already");
    give(&mut app, "Rust");
    app.shows("rust is there already");
    app.shows("Tags: rust, ui");
    assert_eq!(typed(&mut app).to_lowercase(), "rust");
    app.press_keys("y");
    app.hides("rust is there already");
}

#[test]
fn five_at_most_until_one_is_removed() {
    let mut app = open();
    for tag in ["a", "b", "c"] {
        give(&mut app, tag);
    }
    app.shows("Five tags at most");
    assert!(
        app.find(Role::TextInput, "New tag")
            .meaning()
            .state
            .shows_disabled()
    );
    app.find(Role::Button, "Remove b").press();
    app.shows("Tags: rust, ui, a, c");
    app.hides("Five tags at most");
    assert!(
        !app.find(Role::TextInput, "New tag")
            .meaning()
            .state
            .shows_disabled()
    );
    give(&mut app, "d");
    app.shows("Tags: rust, ui, a, c, d");
}

#[test]
fn every_tag_can_be_removed() {
    let mut app = open();
    app.find(Role::Button, "Remove rust").press();
    app.find(Role::Button, "Remove ui").press();
    app.shows("Tags: none");
}
