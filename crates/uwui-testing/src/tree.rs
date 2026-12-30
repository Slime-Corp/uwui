//! The interface as text: what a person sees and a screen reader reads, for a test's failure and for
//! who writes the test.

use std::fmt::Write;

use uwui::tree::{Meaning, Role, Ui};

use crate::Window;
use crate::find::{is_below, target_of};

/// Each of `windows`, then its elements that mean something, one a line, each two spaces further than
/// the one that holds it.
pub(crate) fn text(ui: &Ui, windows: &[Window]) -> String {
    if windows.is_empty() {
        return "no window is open\n".to_owned();
    }
    let elements = ui.meaning();
    let mut text = String::new();
    for window in windows {
        let [width, height] = window.size;
        // A `String` takes every write.
        let _ = writeln!(
            text,
            "window {} {:?}, {width} x {height}",
            window.target.0, window.title
        );
        let focus = ui.focus_in(window.target);
        // The paths of the elements that hold the next one, the nearest last.
        let mut above: Vec<&str> = Vec::new();
        for each in &elements {
            if target_of(ui, each.id) != Some(window.target) {
                continue;
            }
            while above.last().is_some_and(|last| !is_below(&each.path, last)) {
                above.pop();
            }
            let indent = 2 * (above.len() + 1);
            let line = line(each, focus == Some(each.id));
            let _ = writeln!(text, "{:indent$}{line}", "");
            above.push(&each.path);
        }
    }
    text
}

/// One element: its role, its name, what it holds, its states.
fn line(meaning: &Meaning, focused: bool) -> String {
    let mut line = meaning.role.name().to_owned();
    if !meaning.name.is_empty() {
        let _ = write!(line, " {:?}", meaning.name);
    }
    if let Some(value) = &meaning.value {
        let _ = write!(line, " holding {value:?}");
    }
    if let Some(placeholder) = &meaning.placeholder {
        let _ = write!(line, ", placeholder {placeholder:?}");
    }
    if let Some(description) = &meaning.description {
        let _ = write!(line, ", described {description:?}");
    }
    let state = &meaning.state;
    let checks = matches!(
        meaning.role,
        Role::CheckBox | Role::MenuItemCheckBox | Role::ToggleButton | Role::RadioButton
    );
    let opens = meaning.expandable || meaning.popup;
    let told = [
        (checks && state.checked, "checked"),
        (checks && !state.checked, "not checked"),
        (opens && state.expanded, "open"),
        (opens && !state.expanded, "closed"),
        (state.selected, "selected"),
        (state.shows_disabled(), "disabled"),
        (focused, "focused"),
        (meaning.bounds.is_none(), "out of sight"),
    ];
    for (_, word) in told.iter().filter(|(holds, _)| *holds) {
        let _ = write!(line, ", {word}");
    }
    line
}
