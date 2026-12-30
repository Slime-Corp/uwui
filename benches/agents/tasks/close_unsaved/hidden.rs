use super::{App, Role, open};

const DIALOG: &str = "Save before closing?";

fn write(app: &mut App, text: &str) {
    app.find(Role::MultilineTextInput, "Text").write(text);
}

/// The close asked with `text` typed, the person still in the field.
fn asked(text: &str) -> App {
    let mut app = open();
    write(&mut app, text);
    app.close();
    app
}

fn answer(app: &mut App, button: &str) {
    app.find(Role::Dialog, DIALOG)
        .find(Role::Button, button)
        .press();
}

fn asks(app: &App) -> bool {
    app.tree().contains(DIALOG)
}

#[test]
fn it_edits_and_saves_as_before() {
    let mut app = open();
    app.shows("Saved");
    write(&mut app, "Bye");
    app.find(Role::Button, "Save").press();
    app.shows("Saved");
    app.close();
    assert!(app.windows().is_empty());
}

#[test]
fn all_saved_it_closes_at_once() {
    let mut app = open();
    app.close();
    assert!(app.windows().is_empty());
}

#[test]
fn what_was_just_typed_is_asked_about() {
    let app = asked("Bye");
    assert_eq!(app.windows().len(), 1);
    assert!(asks(&app), "{}", app.tree());
}

#[test]
fn a_text_left_and_not_saved_is_asked_about() {
    let mut app = open();
    write(&mut app, "Bye");
    app.press_keys("Tab");
    app.close();
    assert_eq!(app.windows().len(), 1);
    assert!(asks(&app), "{}", app.tree());
}

// Whether `Save` saved shows nowhere once the window is closed: these tests do not say.
#[test]
fn save_and_discard_close() {
    for button in ["Save", "Discard"] {
        let mut app = asked("Bye");
        answer(&mut app, button);
        assert!(app.windows().is_empty(), "{button}");
    }
}

#[test]
fn cancel_goes_back_to_the_text() {
    let mut app = asked("Bye");
    answer(&mut app, "Cancel");
    assert!(!asks(&app));
    app.shows("Bye");
    app.shows("Not saved");
    app.close();
    assert!(asks(&app));
}

#[test]
fn escape_does_as_cancel() {
    let mut app = asked("Bye");
    app.press_keys("Escape");
    assert!(!asks(&app));
    assert_eq!(app.windows().len(), 1);
    app.shows("Bye");
}

#[test]
fn a_second_close_changes_nothing() {
    let mut app = asked("Bye");
    app.close();
    assert_eq!(app.windows().len(), 1);
    // One dialog, or `find` would name them both.
    answer(&mut app, "Cancel");
    assert!(!asks(&app));
}

#[test]
fn once_saved_it_closes_at_once() {
    let mut app = asked("Bye");
    answer(&mut app, "Cancel");
    app.find(Role::Button, "Save").press();
    app.shows("Saved");
    app.close();
    assert!(app.windows().is_empty());
}
