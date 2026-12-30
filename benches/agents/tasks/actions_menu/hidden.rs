use super::{App, Role, open};

fn is_open(app: &App) -> bool {
    app.tree().contains("MenuItem")
}

fn opened() -> App {
    let mut app = open();
    app.find(Role::Button, "Actions").press();
    app
}

#[test]
fn it_starts_closed() {
    let app = open();
    app.shows("Report");
    app.shows("Nothing done");
    assert!(!is_open(&app));
}

#[test]
fn an_item_closes_the_menu_and_does_its_work() {
    let mut app = opened();
    app.find(Role::MenuItem, "Rename").press();
    app.shows("Report 2");
    app.shows("Renamed");
    assert!(!is_open(&app), "{}", app.tree());
}

#[test]
fn the_menu_opens_again_after_an_item() {
    let mut app = opened();
    app.find(Role::MenuItem, "Rename").press();
    app.find(Role::Button, "Actions").press();
    app.find(Role::MenuItem, "Duplicate").press();
    app.shows("Duplicated");
    assert!(!is_open(&app), "{}", app.tree());
    app.shows("Report 2");
}

#[test]
fn escape_closes_it_and_a_press_opens_it_again() {
    let mut app = opened();
    app.press_keys("Escape");
    assert!(!is_open(&app));
    app.shows("Nothing done");
    app.find(Role::Button, "Actions").press();
    assert!(is_open(&app), "{}", app.tree());
}

#[test]
fn a_press_outside_closes_it() {
    let mut app = opened();
    app.find(Role::Label, "Report").press();
    assert!(!is_open(&app));
    app.find(Role::Button, "Actions").press();
    assert!(is_open(&app), "{}", app.tree());
}

#[test]
fn a_press_on_its_button_closes_it() {
    let mut app = opened();
    app.find(Role::Button, "Actions").press();
    assert!(!is_open(&app), "{}", app.tree());
    app.find(Role::Button, "Actions").press();
    assert!(is_open(&app), "{}", app.tree());
}

#[test]
fn a_document_locked_is_neither_renamed_nor_deleted() {
    let mut app = opened();
    let lock = app.find(Role::MenuItemCheckBox, "Lock");
    assert!(!lock.meaning().state.checked);
    lock.press();
    app.shows("Locked");
    app.find(Role::Button, "Actions").press();
    assert!(
        app.find(Role::MenuItemCheckBox, "Lock")
            .meaning()
            .state
            .checked
    );
    assert!(
        app.find(Role::MenuItem, "Rename")
            .meaning()
            .state
            .shows_disabled()
    );
    assert!(
        app.find(Role::MenuItem, "Delete")
            .meaning()
            .state
            .shows_disabled()
    );
    assert!(
        !app.find(Role::MenuItem, "Duplicate")
            .meaning()
            .state
            .shows_disabled()
    );
    app.find(Role::MenuItemCheckBox, "Lock").press();
    app.shows("Unlocked");
    app.find(Role::Button, "Actions").press();
    let lock = app.find(Role::MenuItemCheckBox, "Lock");
    assert!(!lock.meaning().state.checked);
    app.find(Role::MenuItem, "Rename").press();
    app.shows("Report 2");
}

#[test]
fn a_document_deleted_has_no_more_actions() {
    let mut app = opened();
    app.find(Role::MenuItem, "Delete").press();
    app.shows("Deleted");
    app.shows("No document");
    app.hides("Report");
    assert!(
        app.find(Role::Button, "Actions")
            .meaning()
            .state
            .shows_disabled()
    );
}
