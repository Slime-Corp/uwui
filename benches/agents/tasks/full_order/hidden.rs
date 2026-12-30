use super::{App, Role, open};

fn press(app: &mut App, topping: &str) {
    app.find(Role::CheckBox, topping).press();
}

fn checked(app: &mut App, topping: &str) -> bool {
    app.find(Role::CheckBox, topping).meaning().state.checked
}

/// Three toppings taken, and a press on a fourth.
fn refused() -> App {
    let mut app = open();
    for topping in ["Mushrooms", "Olives", "Onions", "Peppers"] {
        press(&mut app, topping);
    }
    app
}

#[test]
fn three_are_taken_as_before() {
    let mut app = open();
    app.shows("Toppings: 0 of 3");
    for topping in ["Mushrooms", "Olives", "Onions"] {
        press(&mut app, topping);
        assert!(checked(&mut app, topping));
    }
    app.shows("Toppings: 3 of 3");
    press(&mut app, "Olives");
    assert!(!checked(&mut app, "Olives"));
    app.shows("Toppings: 2 of 3");
}

#[test]
fn a_fourth_stays_unchecked() {
    let mut app = refused();
    app.shows("Toppings: 3 of 3");
    assert!(!checked(&mut app, "Peppers"));
    for topping in ["Mushrooms", "Olives", "Onions"] {
        assert!(checked(&mut app, topping), "{topping}");
    }
}

#[test]
fn it_is_refused_each_time() {
    let mut app = refused();
    for _ in 0..3 {
        press(&mut app, "Peppers");
        assert!(!checked(&mut app, "Peppers"));
        app.shows("Toppings: 3 of 3");
    }
    press(&mut app, "Capers");
    assert!(!checked(&mut app, "Capers"));
}

#[test]
fn the_refused_box_can_be_pressed_still() {
    let mut app = refused();
    assert!(
        !app.find(Role::CheckBox, "Peppers")
            .meaning()
            .state
            .shows_disabled()
    );
    press(&mut app, "Olives");
    press(&mut app, "Peppers");
    assert!(checked(&mut app, "Peppers"));
    app.shows("Toppings: 3 of 3");
}
