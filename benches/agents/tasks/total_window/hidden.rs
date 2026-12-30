use super::{App, Role, open};

fn sell(app: &mut App, fruit: &str) {
    app.find(Role::Button, &format!("More {fruit}")).press();
}

fn open_total(app: &mut App) {
    app.find(Role::Button, "Open the total").press();
}

/// The windows' titles.
fn titles(app: &App) -> Vec<String> {
    app.windows()
        .into_iter()
        .map(|window| window.title)
        .collect()
}

/// Has the second window be the one in use, then closed.
fn close_total(app: &mut App) {
    app.find(Role::Button, "Reset").press();
    app.close();
}

#[test]
fn the_fruits_count_as_before() {
    let mut app = open();
    sell(&mut app, "Pears");
    sell(&mut app, "Pears");
    sell(&mut app, "Plums");
    app.shows("Apples: 0");
    app.shows("Pears: 2");
    app.shows("Plums: 1");
    assert_eq!(app.windows().len(), 1);
}

#[test]
fn the_total_opens_in_a_window_of_its_own() {
    let mut app = open();
    sell(&mut app, "Pears");
    open_total(&mut app);
    assert_eq!(app.windows().len(), 2);
    assert_eq!(app.windows()[1].title, "Total");
    assert_eq!(app.windows()[1].size, [320, 200]);
    app.shows("Total: 1");
}

#[test]
fn the_total_follows_the_first_window() {
    let mut app = open();
    open_total(&mut app);
    app.shows("Total: 0");
    sell(&mut app, "Apples");
    sell(&mut app, "Plums");
    app.shows("Total: 2");
}

#[test]
fn reset_reaches_both_windows() {
    let mut app = open();
    sell(&mut app, "Apples");
    sell(&mut app, "Plums");
    open_total(&mut app);
    app.find(Role::Button, "Reset").press();
    app.shows("Total: 0");
    app.shows("Apples: 0");
    app.shows("Plums: 0");
    sell(&mut app, "Apples");
    app.shows("Total: 1");
}

#[test]
fn one_such_window_at_most() {
    let mut app = open();
    open_total(&mut app);
    open_total(&mut app);
    assert_eq!(app.windows().len(), 2);
    sell(&mut app, "Plums");
    app.shows("Total: 1");
}

#[test]
fn closed_it_opens_again() {
    let mut app = open();
    open_total(&mut app);
    close_total(&mut app);
    assert_eq!(app.windows().len(), 1);
    assert_ne!(titles(&app), ["Total"]);
    sell(&mut app, "Apples");
    app.shows("Apples: 1");
    open_total(&mut app);
    assert_eq!(app.windows().len(), 2);
    app.shows("Total: 1");
    sell(&mut app, "Apples");
    app.shows("Total: 2");
}

#[test]
fn the_first_window_closed_ends_the_program() {
    let mut app = open();
    open_total(&mut app);
    sell(&mut app, "Apples");
    app.close();
    assert!(app.windows().is_empty(), "{:?}", titles(&app));
}
