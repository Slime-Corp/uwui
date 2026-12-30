use super::{App, Role, open};

fn with(items: &[&str]) -> App {
    let mut app = open();
    for item in items {
        app.find(Role::TextInput, "Item").write(item);
        app.find(Role::Button, "Add").press();
    }
    app
}

/// What the field holds.
fn typed(app: &mut App) -> String {
    let field = app.find(Role::TextInput, "Item");
    field.meaning().value.clone().unwrap_or_default()
}

#[test]
fn an_empty_list_says_so() {
    let mut app = open();
    app.shows("Nothing to buy");
    assert!(
        app.find(Role::Button, "Remove checked")
            .meaning()
            .state
            .shows_disabled()
    );
}

#[test]
fn items_are_added_and_the_field_emptied() {
    let mut app = with(&["Milk", "  Bread "]);
    app.find(Role::CheckBox, "Milk");
    app.find(Role::CheckBox, "Bread");
    app.shows("2 left");
    app.hides("Nothing to buy");
    assert_eq!(typed(&mut app), "");
}

#[test]
fn enter_adds_too_each_time() {
    let mut app = open();
    for item in ["Milk", "Eggs", "Tea"] {
        app.find(Role::TextInput, "Item").write(item);
        app.press_keys("Enter");
    }
    app.shows("3 left");
    assert_eq!(typed(&mut app), "");
}

#[test]
fn a_field_left_adds_nothing() {
    let mut app = with(&["Bread"]);
    app.find(Role::TextInput, "Item").write("Milk");
    app.find(Role::CheckBox, "Bread").press();
    app.shows("All done");
}

#[test]
fn nothing_is_added_twice_nor_from_nothing() {
    let mut app = with(&["Milk", "milk", " "]);
    app.find(Role::Button, "Add").press();
    app.shows("1 left");
}

#[test]
fn checking_counts_and_can_be_undone() {
    let mut app = with(&["Milk", "Bread"]);
    app.find(Role::CheckBox, "Milk").press();
    app.shows("1 left");
    app.find(Role::CheckBox, "Bread").press();
    app.shows("All done");
    app.find(Role::CheckBox, "Milk").press();
    app.shows("1 left");
    assert!(!app.find(Role::CheckBox, "Milk").meaning().state.checked);
}

#[test]
fn one_removed_leaves_the_others_as_they_were() {
    let mut app = with(&["Milk", "Bread", "Eggs"]);
    app.find(Role::CheckBox, "Bread").press();
    app.find(Role::Button, "Remove Milk").press();
    app.shows("1 left");
    assert!(app.find(Role::CheckBox, "Bread").meaning().state.checked);
    assert!(!app.find(Role::CheckBox, "Eggs").meaning().state.checked);
}

#[test]
fn those_checked_go_together() {
    let mut app = with(&["Milk", "Bread", "Eggs"]);
    app.find(Role::CheckBox, "Milk").press();
    app.find(Role::CheckBox, "Eggs").press();
    app.find(Role::Button, "Remove checked").press();
    app.find(Role::CheckBox, "Bread");
    app.hides("Milk");
    app.hides("Eggs");
    app.shows("1 left");
    assert!(
        app.find(Role::Button, "Remove checked")
            .meaning()
            .state
            .shows_disabled()
    );
}

#[test]
fn a_list_emptied_says_so_again() {
    let mut app = with(&["Milk", "Bread"]);
    app.find(Role::Button, "Remove Milk").press();
    app.find(Role::CheckBox, "Bread").press();
    app.find(Role::Button, "Remove checked").press();
    app.shows("Nothing to buy");
}

#[test]
fn a_long_list_scrolls_below_its_field() {
    let mut app = open();
    for item in 1..=60 {
        app.find(Role::TextInput, "Item")
            .write(&format!("Item {item}"));
        app.press_keys("Enter");
    }
    app.find(Role::Button, "Add");
    app.shows("60 left");
    // The wheel over a row, wherever the list shows now, goes to its top, then to its end.
    for (lines, wanted) in [(-500.0, "Item 1"), (500.0, "Item 60")] {
        let row = (1..=60)
            .map(|item| format!("Item {item}"))
            .find(|item| shown(&app, item))
            .expect("an item in sight");
        app.find(Role::CheckBox, &row).scroll(lines);
        app.shows(wanted);
    }
    app.find(Role::CheckBox, "Item 60").press();
    app.shows("59 left");
    // What is above the list did not scroll away.
    app.find(Role::TextInput, "Item").write("Last");
    app.find(Role::Button, "Add").press();
    app.shows("60 left");
}

/// Whether a check box named `name` is in sight.
fn shown(app: &App, name: &str) -> bool {
    let line = format!("CheckBox {name:?}");
    app.tree()
        .lines()
        .any(|each| each.contains(&line) && !each.contains("out of sight"))
}
