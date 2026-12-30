use super::{App, Role, open};

/// The dialog open for `file`.
fn asked(file: &str) -> App {
    let mut app = open();
    app.find(Role::Button, &format!("Delete {file}")).press();
    app
}

fn answer(app: &mut App, file: &str, button: &str) {
    app.find(Role::Dialog, &format!("Delete {file}?"))
        .find(Role::Button, button)
        .press();
}

fn asks(app: &App) -> bool {
    app.tree().contains("Dialog")
}

#[test]
fn the_files_are_listed_as_before() {
    let mut app = open();
    app.shows("3 files");
    app.shows("Photo.png");
    app.find(Role::Button, "Delete Song.ogg");
}

#[test]
fn nothing_is_deleted_before_the_answer() {
    let app = asked("Photo.png");
    app.shows("This cannot be undone.");
    assert!(app.tree().contains("Label \"Photo.png\""), "{}", app.tree());
}

#[test]
fn delete_deletes_the_file_asked_about() {
    let mut app = asked("Photo.png");
    answer(&mut app, "Photo.png", "Delete");
    assert!(!asks(&app));
    app.shows("2 files");
    app.hides("Photo.png");
    app.shows("Report.txt");
}

#[test]
fn cancel_deletes_nothing() {
    let mut app = asked("Photo.png");
    answer(&mut app, "Photo.png", "Cancel");
    assert!(!asks(&app));
    app.shows("3 files");
}

#[test]
fn escape_does_as_cancel() {
    let mut app = asked("Report.txt");
    app.press_keys("Escape");
    assert!(!asks(&app));
    app.shows("3 files");
    app.press_keys("Escape");
    app.shows("3 files");
}

#[test]
fn cancel_has_the_focus() {
    let mut app = asked("Song.ogg");
    let cancel = app
        .find(Role::Dialog, "Delete Song.ogg?")
        .find(Role::Button, "Cancel");
    assert!(cancel.meaning().state.focused);
    app.press_keys("Enter");
    assert!(!asks(&app));
    app.shows("3 files");
}

#[test]
fn nothing_behind_the_dialog_can_be_pressed() {
    let mut app = asked("Photo.png");
    assert!(asks(&app), "no dialog");
    // Where the dialog keeps the pointer from it, the press fails the test that makes it, unless caught.
    let press = || app.find(Role::Button, "Delete Song.ogg").press();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(press));
    assert!(!app.tree().contains("Delete Song.ogg?"), "{}", app.tree());
    answer(&mut app, "Photo.png", "Cancel");
    app.shows("3 files");
    app.find(Role::Button, "Delete Song.ogg").press();
    answer(&mut app, "Song.ogg", "Delete");
    app.shows("2 files");
}

#[test]
fn it_asks_each_time() {
    let mut app = asked("Photo.png");
    answer(&mut app, "Photo.png", "Cancel");
    for (file, left) in [("Photo.png", "2 files"), ("Song.ogg", "1 file")] {
        app.find(Role::Button, &format!("Delete {file}")).press();
        answer(&mut app, file, "Delete");
        app.shows(left);
    }
}
