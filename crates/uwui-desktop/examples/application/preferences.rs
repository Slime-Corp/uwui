//! What the example says of the person's preferences.

use uwui::preferences::{ColorScheme, Contrast, Preferences};

/// A line that names each of `preferences`, as they reach the interface: what the person chose in the application, then
/// what the system says.
pub(crate) fn said(preferences: &Preferences) -> String {
    let scheme = match preferences.color_scheme {
        Some(ColorScheme::Dark) => "dark",
        Some(ColorScheme::Light) => "light",
        _ => "light or dark unsaid",
    };
    let contrast = match preferences.contrast {
        Some(Contrast::More) => "more contrast",
        Some(Contrast::Normal) => "normal contrast",
        _ => "contrast unsaid",
    };
    let text = match &preferences.text_size {
        Some(size) => format!("text at {:.0} %", size.ratio(16.0) * 100.0),
        None => "text size unsaid".to_owned(),
    };
    let less = |what: &str, asked| match asked {
        Some(true) => format!("less {what}"),
        Some(false) => format!("full {what}"),
        None => format!("{what} unsaid"),
    };
    let motion = less("motion", preferences.reduced_motion);
    let transparency = less("transparency", preferences.reduced_transparency);
    format!("{scheme}, {contrast}, {text}, {motion}, {transparency}")
}
