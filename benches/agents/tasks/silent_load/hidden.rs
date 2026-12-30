use super::{App, Role, open};

fn load(app: &mut App) {
    app.find(Role::Button, "Load").press();
}

#[test]
fn it_says_that_it_loads_at_once() {
    let mut app = open();
    app.shows("Songs: 0");
    load(&mut app);
    app.shows("Loading…");
    app.hides("Naima");
}

#[test]
fn the_songs_come_by_themselves() {
    let mut app = open();
    load(&mut app);
    app.wait_to_show("Songs: 3");
    app.shows("Naima");
    app.hides("Loading…");
}

#[test]
fn they_come_each_time() {
    let mut app = open();
    load(&mut app);
    app.wait_to_show("Songs: 3");
    load(&mut app);
    app.shows("Loading…");
    app.wait_to_show("Songs: 3");
}
