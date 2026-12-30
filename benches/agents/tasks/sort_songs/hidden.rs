use super::{App, Role, open};

/// The songs in sight, from the top.
fn songs(app: &App) -> Vec<String> {
    let tree = app.tree();
    let shown = tree.lines().filter(|line| !line.contains("out of sight"));
    let titles = shown.filter_map(|line| {
        let title = line.trim_start().strip_prefix("Button \"Song ")?;
        title
            .split('"')
            .next()
            .map(|number| format!("Song {number}"))
    });
    titles.collect()
}

fn sort(app: &mut App, by: &str) {
    app.find(Role::ToggleButton, by).press();
}

fn is_on(app: &mut App, by: &str) -> bool {
    app.find(Role::ToggleButton, by).meaning().state.checked
}

#[test]
fn a_song_plays_as_before() {
    let mut app = open();
    app.shows("Nothing plays");
    app.find(Role::Button, "Song 4").press();
    app.shows("Playing: Song 4");
    app.find(Role::Button, "Song 4").scroll(500.0);
    app.find(Role::Button, "Song 200").press();
    app.shows("Playing: Song 200");
}

#[test]
fn it_starts_in_the_first_order() {
    let mut app = open();
    app.shows("First order");
    assert!(!is_on(&mut app, "By title"));
    assert!(!is_on(&mut app, "By length"));
    assert_eq!(songs(&app)[..3], ["Song 1", "Song 2", "Song 3"]);
}

#[test]
fn three_presses_go_round() {
    let mut app = open();
    sort(&mut app, "By title");
    app.shows("By title, up");
    assert!(is_on(&mut app, "By title"));
    assert_eq!(
        songs(&app)[..4],
        ["Song 1", "Song 10", "Song 100", "Song 101"]
    );
    sort(&mut app, "By title");
    app.shows("By title, down");
    assert!(is_on(&mut app, "By title"));
    assert_eq!(songs(&app)[..3], ["Song 99", "Song 98", "Song 97"]);
    sort(&mut app, "By title");
    app.shows("First order");
    assert!(!is_on(&mut app, "By title"));
    assert_eq!(songs(&app)[..3], ["Song 1", "Song 2", "Song 3"]);
}

#[test]
fn songs_of_one_length_stay_in_their_order() {
    let mut app = open();
    sort(&mut app, "By length");
    app.shows("By length, up");
    assert_eq!(
        songs(&app)[..4],
        ["Song 90", "Song 180", "Song 73", "Song 163"]
    );
    sort(&mut app, "By length");
    assert_eq!(
        songs(&app)[..4],
        ["Song 17", "Song 107", "Song 197", "Song 34"]
    );
}

#[test]
fn the_other_button_takes_over_from_its_first_way() {
    let mut app = open();
    sort(&mut app, "By title");
    sort(&mut app, "By title");
    sort(&mut app, "By length");
    app.shows("By length, up");
    assert!(!is_on(&mut app, "By title"));
    assert!(is_on(&mut app, "By length"));
    sort(&mut app, "By length");
    app.shows("By length, down");
    assert!(is_on(&mut app, "By length"));
    sort(&mut app, "By title");
    app.shows("By title, up");
    sort(&mut app, "By length");
    app.shows("By length, up");
    sort(&mut app, "By title");
    app.shows("By title, up");
}

#[test]
fn the_song_that_plays_goes_on() {
    let mut app = open();
    app.find(Role::Button, "Song 7").press();
    sort(&mut app, "By title");
    app.shows("Playing: Song 7");
    app.find(Role::Button, "Song 10").press();
    app.shows("Playing: Song 10");
    sort(&mut app, "By length");
    app.shows("Playing: Song 10");
}

#[test]
fn a_new_order_shows_its_top() {
    let mut app = open();
    for (by, first) in [
        ("By title", "Song 1"),
        ("By title", "Song 99"),
        ("By title", "Song 1"),
        ("By length", "Song 90"),
    ] {
        let top = songs(&app)[1].clone();
        app.find(Role::Button, &top).scroll(500.0);
        assert_ne!(songs(&app)[1], top);
        sort(&mut app, by);
        assert_eq!(songs(&app)[0], first);
    }
    app.find(Role::Button, "Song 90").press();
    app.shows("Playing: Song 90");
}
