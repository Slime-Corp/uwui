use super::{App, Role, open};

const STARS: [&str; 5] = ["1 star", "2 stars", "3 stars", "4 stars", "5 stars"];

fn press(app: &mut App, rated: &str, star: usize) {
    app.find(Role::RadioGroup, rated)
        .find(Role::RadioButton, STARS[star - 1])
        .press();
}

/// The stars that are checked.
fn checked(app: &mut App, rated: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for star in 1..=5 {
        let button = app
            .find(Role::RadioGroup, rated)
            .find(Role::RadioButton, STARS[star - 1]);
        let state = button.meaning().state;
        if state.checked || state.selected {
            found.push(star);
        }
    }
    found
}

#[test]
fn nothing_is_rated_at_first() {
    let mut app = open();
    app.shows("Food: not rated");
    app.shows("Service: not rated");
    app.shows("Average: none");
    assert_eq!(checked(&mut app, "Food"), []);
    assert_eq!(checked(&mut app, "Service"), []);
}

#[test]
fn a_star_pressed_is_the_only_one_checked() {
    let mut app = open();
    press(&mut app, "Food", 4);
    app.shows("Food: 4 of 5");
    assert_eq!(checked(&mut app, "Food"), [4]);
    press(&mut app, "Food", 2);
    app.shows("Food: 2 of 5");
    assert_eq!(checked(&mut app, "Food"), [2]);
}

#[test]
fn each_rating_is_its_own() {
    let mut app = open();
    press(&mut app, "Food", 4);
    app.shows("Service: not rated");
    app.shows("Average: 4.0");
    press(&mut app, "Service", 3);
    app.shows("Food: 4 of 5");
    app.shows("Average: 3.5");
    assert_eq!(checked(&mut app, "Food"), [4]);
    assert_eq!(checked(&mut app, "Service"), [3]);
}

#[test]
fn the_star_chosen_pressed_again_takes_the_rating_away() {
    let mut app = open();
    press(&mut app, "Food", 1);
    app.shows("Food: 1 of 5");
    press(&mut app, "Food", 1);
    app.shows("Food: not rated");
    app.shows("Average: none");
    assert_eq!(checked(&mut app, "Food"), []);
    press(&mut app, "Food", 1);
    app.shows("Food: 1 of 5");
}

#[test]
fn the_keys_do_as_the_pointer() {
    let mut app = open();
    for _ in 0..12 {
        let star = app
            .find(Role::RadioGroup, "Service")
            .find(Role::RadioButton, "1 star");
        if star.meaning().state.focused {
            break;
        }
        app.press_keys("Tab");
    }
    app.press_keys("Space");
    app.shows("Service: 1 of 5");
    app.press_keys("Space");
    app.shows("Service: not rated");
}
