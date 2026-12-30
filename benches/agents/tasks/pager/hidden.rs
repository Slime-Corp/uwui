use super::{App, Role, open};

/// The numbers of the pages that have a button, and 0 for each `…`, in their order.
fn pages(app: &App) -> Vec<u32> {
    let tree = app.tree();
    let told = tree.lines().filter_map(|line| {
        let line = line.trim_start();
        if line.starts_with("Label \"…\"") {
            return Some(0);
        }
        let number = line.strip_prefix("Button \"Page ")?.split('"').next()?;
        number.parse().ok()
    });
    told.collect()
}

fn go(app: &mut App, page: u32) {
    app.find(Role::Button, &format!("Page {page}")).press();
}

fn disabled(app: &mut App, button: &str) -> bool {
    app.find(Role::Button, button)
        .meaning()
        .state
        .shows_disabled()
}

#[test]
fn the_first_page_shows_at_first() {
    let mut app = open();
    app.shows("Page 1 of 24");
    app.shows("Result 1");
    app.shows("Result 10");
    app.hides("Result 11");
    assert!(disabled(&mut app, "Previous"));
    assert!(!disabled(&mut app, "Next"));
    assert_eq!(pages(&app), [1, 2, 0, 24]);
}

#[test]
fn next_and_previous_go_one_page() {
    let mut app = open();
    app.find(Role::Button, "Next").press();
    app.find(Role::Button, "Next").press();
    app.shows("Page 3 of 24");
    app.shows("Result 21");
    app.shows("Result 30");
    app.hides("Result 20");
    app.find(Role::Button, "Previous").press();
    app.shows("Page 2 of 24");
    assert!(!disabled(&mut app, "Previous"));
}

#[test]
fn the_last_page_is_the_last() {
    let mut app = open();
    go(&mut app, 24);
    app.shows("Result 240");
    assert!(disabled(&mut app, "Next"));
    assert_eq!(pages(&app), [1, 0, 23, 24]);
    go(&mut app, 1);
    assert!(!disabled(&mut app, "Next"));
    assert!(disabled(&mut app, "Previous"));
}

#[test]
fn a_single_page_left_out_has_its_button() {
    let mut app = open();
    for _ in 0..3 {
        app.find(Role::Button, "Next").press();
    }
    assert_eq!(pages(&app), [1, 2, 3, 4, 5, 0, 24]);
    app.find(Role::Button, "Next").press();
    assert_eq!(pages(&app), [1, 0, 4, 5, 6, 0, 24]);
    go(&mut app, 24);
    for _ in 0..3 {
        app.find(Role::Button, "Previous").press();
    }
    assert_eq!(pages(&app), [1, 0, 20, 21, 22, 23, 24]);
}

#[test]
fn the_page_shown_is_disabled_alone() {
    let mut app = open();
    go(&mut app, 2);
    assert!(disabled(&mut app, "Page 2"));
    assert!(!disabled(&mut app, "Page 1"));
    app.find(Role::Button, "Next").press();
    assert!(disabled(&mut app, "Page 3"));
    assert!(!disabled(&mut app, "Page 2"));
}
