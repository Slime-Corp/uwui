use super::{App, Role, open};

fn quantity(app: &mut App, of: &str, quantity: &str) {
    app.find(Role::SpinButton, &format!("Quantity of {of}"))
        .write(quantity);
    app.press_keys("Enter");
}

fn remove(app: &mut App, name: &str) {
    app.find(Role::Button, &format!("Remove {name}")).press();
}

#[test]
fn a_line_is_removed_as_before() {
    let mut app = open();
    app.shows("Total: 22");
    remove(&mut app, "Bread");
    app.shows("Total: 19");
    app.hides("Bread, 3 each");
}

#[test]
fn the_total_follows_a_quantity() {
    let mut app = open();
    quantity(&mut app, "Cheese", "4");
    app.shows("Total: 36");
    quantity(&mut app, "Olives", "3");
    app.shows("Total: 46");
}

#[test]
fn as_many_in_all_is_another_total() {
    let mut app = open();
    quantity(&mut app, "Cheese", "0");
    app.shows("Total: 8");
    // A line of none goes too, though there are as many things as before.
    remove(&mut app, "Cheese");
    app.hides("Cheese, 7 each");
    app.shows("Total: 8");
}

#[test]
fn what_is_left_follows_after_a_line_is_removed() {
    let mut app = open();
    remove(&mut app, "Bread");
    quantity(&mut app, "Olives", "2");
    app.shows("Total: 24");
}
