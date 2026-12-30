use super::{App, Role, open};

/// The form filled so that the account can be made.
fn filled() -> App {
    let mut app = open();
    app.find(Role::TextInput, "Email").write("ada@example.org");
    app.find(Role::PasswordInput, "Password")
        .write("correct horse");
    app.find(Role::PasswordInput, "Password again")
        .write("correct horse");
    app.find(Role::CheckBox, "I accept the terms").press();
    app
}

/// Whether the account can be made, the focus still where the person wrote last.
fn ready(app: &mut App) -> bool {
    !app.find(Role::Button, "Create account")
        .meaning()
        .state
        .shows_disabled()
}

#[test]
fn nothing_can_be_made_at_first() {
    let mut app = open();
    assert!(!ready(&mut app));
    app.hides("The passwords differ");
}

#[test]
fn an_account_is_made() {
    let mut app = filled();
    app.find(Role::Button, "Create account").press();
    app.shows("Welcome, ada@example.org");
    assert!(!app.tree().contains("Create account"), "{}", app.tree());
}

#[test]
fn the_button_waits_for_the_terms() {
    let mut app = filled();
    app.find(Role::CheckBox, "I accept the terms").press();
    assert!(!ready(&mut app));
    app.find(Role::CheckBox, "I accept the terms").press();
    assert!(ready(&mut app));
}

#[test]
fn the_button_follows_what_is_typed() {
    let mut app = filled();
    assert!(ready(&mut app));
    app.find(Role::TextInput, "Email").write("ada@");
    assert!(!ready(&mut app), "an address that ends with its @");
    app.find(Role::TextInput, "Email").write("@ada");
    assert!(!ready(&mut app), "an address that starts with its @");
    app.find(Role::TextInput, "Email").write("a@b");
    assert!(ready(&mut app));
}

#[test]
fn a_short_password_is_refused() {
    let mut app = filled();
    app.find(Role::PasswordInput, "Password").write("short");
    app.find(Role::PasswordInput, "Password again")
        .write("short");
    assert!(!ready(&mut app));
    app.find(Role::PasswordInput, "Password").write("12345678");
    app.find(Role::PasswordInput, "Password again")
        .write("12345678");
    assert!(ready(&mut app), "8 characters are enough");
}

#[test]
fn passwords_that_differ_are_told_as_they_are_typed() {
    let mut app = filled();
    app.hides("The passwords differ");
    app.find(Role::PasswordInput, "Password again")
        .write("correct house");
    app.shows("The passwords differ");
    assert!(!ready(&mut app));
    app.find(Role::PasswordInput, "Password again").write("");
    app.hides("The passwords differ");
}
