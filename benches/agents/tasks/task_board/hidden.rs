use super::{App, Role, open};

/// The titles of `column`'s cards, in their order: what its texts say but its header.
fn cards(app: &App, column: &str) -> Vec<String> {
    let tree = app.tree();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut lines = tree.lines();
    let group = lines
        .find(|line| line.trim_start().starts_with(&format!("Group {column:?}")))
        .unwrap_or_else(|| panic!("no group {column:?}:\n{tree}"));
    lines
        .take_while(|line| indent(line) > indent(group))
        .filter_map(|line| {
            line.trim_start()
                .strip_prefix("Label \"")?
                .split('"')
                .next()
        })
        .filter(|text| !text.starts_with(&format!("{column} (")))
        .map(str::to_owned)
        .collect()
}

#[test]
fn it_starts_as_the_brief_says() {
    let app = open();
    app.shows("To do (2)");
    app.shows("Doing (1)");
    app.shows("Done (0)");
    assert_eq!(cards(&app, "To do"), ["Paint", "Sand"]);
    assert_eq!(cards(&app, "Doing"), ["Saw"]);
    assert_eq!(cards(&app, "Done"), ["Empty"]);
}

#[test]
fn a_card_moves_below_the_others() {
    let mut app = open();
    app.find(Role::Button, "Move Paint right").press();
    assert_eq!(cards(&app, "To do"), ["Sand"]);
    assert_eq!(cards(&app, "Doing"), ["Saw", "Paint"]);
    app.shows("To do (1)");
    app.shows("Doing (2)");
}

#[test]
fn a_card_goes_to_the_end_and_back() {
    let mut app = open();
    for _ in 0..2 {
        app.find(Role::Button, "Move Paint right").press();
    }
    assert_eq!(cards(&app, "Done"), ["Paint"]);
    assert!(!app.tree().contains("Move Paint right"), "{}", app.tree());
    for _ in 0..2 {
        app.find(Role::Button, "Move Paint left").press();
    }
    assert_eq!(cards(&app, "To do"), ["Sand", "Paint"]);
    assert_eq!(cards(&app, "Done"), ["Empty"]);
    assert!(!app.tree().contains("Move Paint left"), "{}", app.tree());
}

#[test]
fn a_column_emptied_says_so() {
    let mut app = open();
    app.find(Role::Button, "Move Saw right").press();
    assert_eq!(cards(&app, "Doing"), ["Empty"]);
    app.shows("Doing (0)");
}

#[test]
fn a_card_is_added_by_enter() {
    let mut app = open();
    for title in ["Glue", "Clean"] {
        app.find(Role::TextInput, "New card").write(title);
        app.press_keys("Enter");
    }
    assert_eq!(cards(&app, "To do"), ["Paint", "Sand", "Glue", "Clean"]);
    let field = app.find(Role::TextInput, "New card");
    assert_eq!(field.meaning().value.as_deref().unwrap_or_default(), "");
}

#[test]
fn a_field_left_adds_no_card() {
    let mut app = open();
    app.find(Role::TextInput, "New card").write("Glue");
    app.find(Role::Button, "Move Saw right").press();
    assert_eq!(cards(&app, "Done"), ["Saw"]);
    assert_eq!(cards(&app, "To do"), ["Paint", "Sand"]);
}

#[test]
fn two_cards_of_one_title_are_two() {
    let mut app = open();
    app.find(Role::TextInput, "New card").write("Saw");
    app.press_keys("Enter");
    assert_eq!(cards(&app, "To do"), ["Paint", "Sand", "Saw"]);
    app.find(Role::Group, "Doing")
        .find(Role::Button, "Move Saw right")
        .press();
    assert_eq!(cards(&app, "Done"), ["Saw"]);
    assert_eq!(cards(&app, "Doing"), ["Empty"]);
    assert_eq!(cards(&app, "To do"), ["Paint", "Sand", "Saw"]);
}
