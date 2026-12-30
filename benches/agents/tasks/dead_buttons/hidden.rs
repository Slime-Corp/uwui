use super::{App, Role, open};

fn press(app: &mut App, button: &str) {
    app.find(Role::Button, button).press();
}

#[test]
fn it_opens_silent() {
    open().shows("Volume: 0");
}

#[test]
fn each_press_counts() {
    let mut app = open();
    for volume in 1..=5 {
        press(&mut app, "Louder");
        app.shows(&format!("Volume: {volume}"));
    }
    press(&mut app, "Quieter");
    app.shows("Volume: 4");
}

#[test]
fn the_buttons_answer_after_the_pointer_wandered() {
    let mut app = open();
    press(&mut app, "Louder");
    app.find(Role::Button, "Mute").hover();
    app.find(Role::Button, "Quieter").hover();
    press(&mut app, "Louder");
    app.shows("Volume: 2");
}

#[test]
fn the_buttons_answer_after_a_press_that_changes_nothing() {
    let mut app = open();
    press(&mut app, "Quieter");
    app.shows("Volume: 0");
    press(&mut app, "Louder");
    app.shows("Volume: 1");
    for _ in 0..6 {
        press(&mut app, "Louder");
    }
    app.shows("Volume: 5");
    press(&mut app, "Quieter");
    app.shows("Volume: 4");
}

#[test]
fn a_muted_radio_keeps_its_volume() {
    let mut app = open();
    press(&mut app, "Louder");
    press(&mut app, "Louder");
    press(&mut app, "Mute");
    app.shows("Muted");
    press(&mut app, "Unmute");
    app.shows("Volume: 2");
}
