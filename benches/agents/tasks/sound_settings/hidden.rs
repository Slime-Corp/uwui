use super::{App, Role, open};

fn on_sound() -> App {
    let mut app = open();
    app.find(Role::Tab, "Sound").press();
    app
}

/// Chooses `option` of the list `Language`.
fn choose(app: &mut App, option: &str) {
    app.find(Role::ComboBox, "Language").press();
    app.find(Role::ListBoxOption, option).press();
}

/// Changes the four settings, and stays on the tab `Sound`.
fn change_all(app: &mut App) {
    choose(app, "Deutsch");
    app.find(Role::CheckBox, "Start with the system").press();
    app.find(Role::Tab, "Sound").press();
    app.find(Role::Slider, "Volume").press();
    app.find(Role::CheckBox, "Mute").press();
    app.shows("4 changes");
}

#[test]
fn only_the_chosen_tab_shows() {
    let mut app = open();
    app.find(Role::ComboBox, "Language");
    app.find(Role::CheckBox, "Start with the system");
    assert!(!app.tree().contains("Slider"), "{}", app.tree());
    app.find(Role::Tab, "Sound").press();
    app.find(Role::Slider, "Volume");
    app.shows("Volume: 40 %");
    assert!(!app.tree().contains("ComboBox"), "{}", app.tree());
}

#[test]
fn a_press_on_the_slider_is_told() {
    let mut app = on_sound();
    // Its middle.
    app.find(Role::Slider, "Volume").press();
    app.shows("Volume: 50 %");
    app.shows("1 change");
}

#[test]
fn the_keys_move_the_slider_by_its_step() {
    let mut app = on_sound();
    for _ in 0..10 {
        if app.find(Role::Slider, "Volume").meaning().state.focused {
            break;
        }
        app.press_keys("Tab");
    }
    app.press_keys("ArrowRight");
    app.press_keys("ArrowRight");
    app.shows("Volume: 50 %");
}

#[test]
fn muted_the_volume_waits() {
    let mut app = on_sound();
    app.find(Role::Slider, "Volume").press();
    app.find(Role::CheckBox, "Mute").press();
    app.shows("Muted");
    app.hides("Volume: 50 %");
    assert!(
        app.find(Role::Slider, "Volume")
            .meaning()
            .state
            .shows_disabled()
    );
    app.shows("2 changes");
    app.find(Role::CheckBox, "Mute").press();
    app.shows("Volume: 50 %");
    assert!(
        !app.find(Role::Slider, "Volume")
            .meaning()
            .state
            .shows_disabled()
    );
}

#[test]
fn a_muted_slider_stays_so_when_its_tab_comes_back() {
    let mut app = on_sound();
    app.find(Role::CheckBox, "Mute").press();
    app.find(Role::Tab, "General").press();
    app.find(Role::Tab, "Sound").press();
    app.shows("Muted");
    assert!(app.find(Role::CheckBox, "Mute").meaning().state.checked);
    assert!(
        app.find(Role::Slider, "Volume")
            .meaning()
            .state
            .shows_disabled()
    );
}

#[test]
fn each_tab_keeps_its_values() {
    let mut app = open();
    choose(&mut app, "Deutsch");
    app.find(Role::CheckBox, "Start with the system").press();
    app.find(Role::Tab, "Sound").press();
    app.shows("2 changes");
    app.find(Role::Tab, "General").press();
    let language = app.find(Role::ComboBox, "Language");
    assert_eq!(language.meaning().value.as_deref(), Some("Deutsch"));
    let starts = app.find(Role::CheckBox, "Start with the system");
    assert!(starts.meaning().state.checked);
    app.find(Role::Tab, "Sound").press();
    app.find(Role::Slider, "Volume").press();
    app.find(Role::Tab, "General").press();
    app.find(Role::Tab, "Sound").press();
    app.shows("Volume: 50 %");
    app.shows("3 changes");
}

#[test]
fn a_value_given_back_is_no_change() {
    let mut app = open();
    app.shows("No change");
    choose(&mut app, "Français");
    app.shows("1 change");
    choose(&mut app, "English");
    app.shows("No change");
}

#[test]
fn reset_gives_both_tabs_their_defaults() {
    let mut app = open();
    assert!(
        app.find(Role::Button, "Reset")
            .meaning()
            .state
            .shows_disabled()
    );
    change_all(&mut app);
    app.find(Role::Button, "Reset").press();
    app.shows("No change");
    app.shows("Volume: 40 %");
    assert!(!app.find(Role::CheckBox, "Mute").meaning().state.checked);
    assert!(
        !app.find(Role::Slider, "Volume")
            .meaning()
            .state
            .shows_disabled()
    );
    assert!(
        app.find(Role::Button, "Reset")
            .meaning()
            .state
            .shows_disabled()
    );
    app.find(Role::Tab, "General").press();
    let language = app.find(Role::ComboBox, "Language");
    assert_eq!(language.meaning().value.as_deref(), Some("English"));
    let starts = app.find(Role::CheckBox, "Start with the system");
    assert!(!starts.meaning().state.checked);
}

#[test]
fn reset_does_so_from_the_other_tab() {
    let mut app = open();
    change_all(&mut app);
    app.find(Role::Tab, "General").press();
    app.find(Role::Button, "Reset").press();
    app.shows("No change");
    let starts = app.find(Role::CheckBox, "Start with the system");
    assert!(!starts.meaning().state.checked);
    app.find(Role::Tab, "Sound").press();
    app.shows("Volume: 40 %");
    assert!(!app.find(Role::CheckBox, "Mute").meaning().state.checked);
}
