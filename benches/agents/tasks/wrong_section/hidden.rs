use super::{App, Role, open};

const OPENING: &str = "When do you open?";
const PARKING: &str = "Where do I park?";

fn press(app: &mut App, question: &str) {
    app.find(Role::Details, question).press();
}

fn drop_first(app: &mut App) {
    app.find(Role::Button, "Drop the first question").press();
}

#[test]
fn a_question_opens_and_closes_as_before() {
    let mut app = open();
    app.hides("Every day at nine.");
    press(&mut app, OPENING);
    app.shows("Every day at nine.");
    // By the keyboard: a press on the middle of an open section falls on what it holds.
    app.press_keys("Tab");
    app.press_keys("Shift+Tab");
    app.press_keys("Enter");
    app.hides("Every day at nine.");
}

#[test]
fn the_first_goes_as_before() {
    let mut app = open();
    drop_first(&mut app);
    app.shows("Questions: 3");
    assert!(!app.tree().contains("How do I pay?"), "{}", app.tree());
}

#[test]
fn what_was_open_stays_open() {
    let mut app = open();
    press(&mut app, OPENING);
    drop_first(&mut app);
    app.shows("Every day at nine.");
    app.hides("Behind the station.");
}

#[test]
fn it_holds_as_several_go() {
    let mut app = open();
    press(&mut app, "May I bring my dog?");
    drop_first(&mut app);
    drop_first(&mut app);
    app.shows("On a leash, yes.");
    app.hides("Behind the station.");
    press(&mut app, PARKING);
    app.shows("Behind the station.");
    app.shows("On a leash, yes.");
}

#[test]
fn an_open_first_one_opens_no_other_as_it_goes() {
    let mut app = open();
    press(&mut app, "How do I pay?");
    drop_first(&mut app);
    app.hides("Every day at nine.");
}
