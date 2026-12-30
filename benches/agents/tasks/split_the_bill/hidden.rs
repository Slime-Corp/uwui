use super::{App, Role, open};

/// The program with a bill of 120.
fn with_a_bill() -> App {
    let mut app = open();
    app.find(Role::SpinButton, "Bill").write("120");
    app.press_keys("Enter");
    app
}

#[test]
fn it_starts_with_nothing_to_pay() {
    let mut app = open();
    app.shows("Total: 0.00");
    app.shows("Each: 0.00");
    app.shows("2 people");
    let chosen = app.find(Role::RadioButton, "10 %");
    assert!(chosen.meaning().state.checked || chosen.meaning().state.selected);
}

#[test]
fn a_bill_is_shared_with_its_tip() {
    let app = with_a_bill();
    app.shows("Total: 132.00");
    app.shows("Each: 66.00");
}

#[test]
fn the_tip_chosen_counts_at_once() {
    let mut app = with_a_bill();
    app.find(Role::RadioButton, "20 %").press();
    app.shows("Total: 144.00");
    app.shows("Each: 72.00");
    app.find(Role::RadioButton, "15 %").press();
    app.shows("Total: 138.00");
}

#[test]
fn a_bill_left_without_enter_counts() {
    let mut app = open();
    app.find(Role::SpinButton, "Bill").write("50");
    app.shows("Total: 0.00");
    app.find(Role::Button, "More").press();
    app.shows("Total: 55.00");
    app.shows("3 people");
    app.shows("Each: 18.33");
}

#[test]
fn each_press_counts_one_more() {
    let mut app = with_a_bill();
    for _ in 0..3 {
        app.find(Role::Button, "More").press();
    }
    app.shows("5 people");
    app.shows("Each: 26.40");
}

#[test]
fn the_people_stay_between_one_and_twelve() {
    let mut app = open();
    app.find(Role::Button, "Fewer").press();
    app.shows("1 person");
    assert!(
        app.find(Role::Button, "Fewer")
            .meaning()
            .state
            .shows_disabled()
    );
    for _ in 0..11 {
        app.find(Role::Button, "More").press();
    }
    app.shows("12 people");
    assert!(
        app.find(Role::Button, "More")
            .meaning()
            .state
            .shows_disabled()
    );
    app.find(Role::Button, "Fewer").press();
    app.shows("11 people");
    assert!(
        !app.find(Role::Button, "More")
            .meaning()
            .state
            .shows_disabled()
    );
}
