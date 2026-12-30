use super::{App, Role, open};

/// Searches `text`.
fn search(app: &mut App, text: &str) {
    app.find(Role::SearchInput, "Search").write(text);
}

fn chosen(person: &str) -> App {
    let mut app = open();
    app.find(Role::Button, person).press();
    app
}

/// What the field `name` holds.
fn held(app: &mut App, name: &str) -> String {
    let field = app.find(Role::TextInput, name);
    field.meaning().value.clone().unwrap_or_default()
}

#[test]
fn all_are_listed_and_none_chosen() {
    let mut app = open();
    app.shows("500 contacts");
    app.shows("No contact chosen");
    app.find(Role::Button, "Person 1");
}

#[test]
fn the_list_scrolls_to_its_end() {
    let mut app = open();
    app.find(Role::Button, "Person 2").scroll(2000.0);
    app.find(Role::Button, "Person 500").press();
    assert_eq!(held(&mut app, "Telephone"), "555-0500");
}

#[test]
fn typing_filters_by_name_and_by_telephone() {
    let mut app = open();
    search(&mut app, "PERSON 49");
    app.shows("11 contacts");
    app.find(Role::Button, "Person 490");
    search(&mut app, "555-0007");
    app.shows("1 contact");
    app.find(Role::Button, "Person 7").press();
    assert_eq!(held(&mut app, "Name"), "Person 7");
    search(&mut app, "nobody");
    app.shows("0 contacts");
    search(&mut app, "");
    app.shows("500 contacts");
}

#[test]
fn a_list_filtered_far_down_shows_what_it_found() {
    let mut app = open();
    app.find(Role::Button, "Person 2").scroll(2000.0);
    search(&mut app, "Person 12");
    app.shows("11 contacts");
    app.find(Role::Button, "Person 12").press();
    assert_eq!(held(&mut app, "Telephone"), "555-0012");
}

#[test]
fn another_contact_shows_its_own_fields() {
    let mut app = chosen("Person 3");
    app.hides("No contact chosen");
    assert_eq!(held(&mut app, "Name"), "Person 3");
    app.find(Role::Button, "Person 4").press();
    assert_eq!(held(&mut app, "Name"), "Person 4");
    assert_eq!(held(&mut app, "Telephone"), "555-0004");
}

#[test]
fn a_new_name_shows_in_the_list() {
    let mut app = chosen("Person 3");
    app.find(Role::TextInput, "Name").write("Ada");
    app.press_keys("Enter");
    app.find(Role::Button, "Ada").press();
    assert_eq!(held(&mut app, "Telephone"), "555-0003");
}

#[test]
fn a_change_goes_to_the_contact_it_was_typed_for() {
    let mut app = chosen("Person 3");
    app.find(Role::TextInput, "Telephone").write("12");
    app.find(Role::Button, "Person 5").press();
    assert_eq!(held(&mut app, "Telephone"), "555-0005");
    app.find(Role::Button, "Person 3").press();
    assert_eq!(held(&mut app, "Telephone"), "12");
}

#[test]
fn each_field_counts_left_or_entered() {
    let mut app = chosen("Person 3");
    app.find(Role::TextInput, "Name").write("Ada");
    // Not yet.
    app.find(Role::Button, "Person 3");
    app.find(Role::Button, "Person 5").press();
    app.find(Role::TextInput, "Telephone").write("12");
    app.press_keys("Enter");
    app.find(Role::Button, "Ada").press();
    assert_eq!(held(&mut app, "Telephone"), "555-0003");
    app.find(Role::Button, "Person 5").press();
    assert_eq!(held(&mut app, "Telephone"), "12");
}

#[test]
fn an_empty_name_is_refused() {
    let mut app = chosen("Person 3");
    app.find(Role::TextInput, "Name").write("");
    app.press_keys("Enter");
    assert_eq!(held(&mut app, "Name"), "Person 3");
    app.find(Role::Button, "Person 3");
}

#[test]
fn a_contact_left_out_by_the_filter_stays_chosen() {
    let mut app = chosen("Person 3");
    search(&mut app, "Person 499");
    app.shows("1 contact");
    assert_eq!(held(&mut app, "Name"), "Person 3");
    app.find(Role::TextInput, "Name").write("Ada");
    app.press_keys("Enter");
    search(&mut app, "ada");
    app.shows("1 contact");
    app.find(Role::Button, "Ada");
}
