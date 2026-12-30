use super::{App, Role, open};

/// The notes that show, in their order.
fn notes(app: &App) -> Vec<String> {
    let tree = app.tree();
    let removes = tree.lines().filter_map(|line| {
        let note = line.trim_start().strip_prefix("Button \"Remove ")?;
        note.split('"').next().map(str::to_owned)
    });
    removes.collect()
}

fn add(app: &mut App, note: &str) {
    app.find(Role::TextInput, "New note").write(note);
    app.find(Role::Button, "Add").press();
}

fn undo(app: &mut App) {
    app.find(Role::Button, "Undo").press();
}

fn can_undo(app: &mut App) -> bool {
    !app.find(Role::Button, "Undo")
        .meaning()
        .state
        .shows_disabled()
}

#[test]
fn notes_are_added_and_removed_as_before() {
    let mut app = open();
    assert_eq!(
        notes(&app),
        ["Call Ada", "Water the plants", "Read the mail"]
    );
    add(&mut app, "Sleep");
    app.shows("Notes: 4");
    app.find(Role::Button, "Remove Call Ada").press();
    app.shows("Notes: 3");
    assert_eq!(notes(&app), ["Water the plants", "Read the mail", "Sleep"]);
}

#[test]
fn an_addition_is_taken_back() {
    let mut app = open();
    assert!(!can_undo(&mut app));
    add(&mut app, "Sleep");
    assert!(can_undo(&mut app));
    undo(&mut app);
    app.shows("Notes: 3");
    app.hides("Sleep");
    assert!(!can_undo(&mut app));
}

#[test]
fn a_note_removed_comes_back_in_its_place() {
    let mut app = open();
    app.find(Role::Button, "Remove Water the plants").press();
    undo(&mut app);
    assert_eq!(
        notes(&app),
        ["Call Ada", "Water the plants", "Read the mail"]
    );
}

#[test]
fn every_step_is_taken_back_to_the_first() {
    let mut app = open();
    add(&mut app, "Sleep");
    app.find(Role::Button, "Remove Call Ada").press();
    app.find(Role::Button, "Remove Read the mail").press();
    add(&mut app, "Eat");
    for left in (0..4).rev() {
        undo(&mut app);
        assert_eq!(can_undo(&mut app), left > 0);
    }
    assert_eq!(
        notes(&app),
        ["Call Ada", "Water the plants", "Read the mail"]
    );
}

#[test]
fn the_keys_undo_too() {
    let mut app = open();
    app.find(Role::Button, "Remove Call Ada").press();
    app.press_keys("Primary+Z");
    assert_eq!(
        notes(&app),
        ["Call Ada", "Water the plants", "Read the mail"]
    );
    app.press_keys("Primary+Z");
    app.shows("Notes: 3");
}

#[test]
fn in_the_field_the_keys_stay_the_fields_own() {
    let mut app = open();
    app.find(Role::Button, "Remove Call Ada").press();
    app.find(Role::TextInput, "New note").write("Sleep");
    app.press_keys("Primary+Z");
    app.shows("Notes: 2");
    let field = app.find(Role::TextInput, "New note");
    assert_eq!(field.meaning().value.as_deref().unwrap_or_default(), "");
}

#[test]
fn a_note_taken_back_can_be_removed_again() {
    let mut app = open();
    app.find(Role::Button, "Remove Call Ada").press();
    undo(&mut app);
    app.find(Role::Button, "Remove Call Ada").press();
    app.shows("Notes: 2");
    assert!(can_undo(&mut app));
}

#[test]
fn an_empty_addition_is_nothing_to_take_back() {
    let mut app = open();
    app.find(Role::Button, "Add").press();
    assert!(!can_undo(&mut app));
}
