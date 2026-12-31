//! What the `application` example draws in: the look of uwui's tests, `crates/uwui/tests/look`. A
//! program writes its own, as uwui holds none.

use uwui::preferences::ColorScheme;
use uwui::theme::{Look, StyleSheet, Theme};

/// The look, dark unless the person prefers a light one.
pub fn look() -> Look {
    let base = include_str!("../../../uwui/tests/look/base.theme.kdl");
    let dark = include_str!("../../../uwui/tests/look/dark.theme.kdl");
    let light = include_str!("../../../uwui/tests/look/light.theme.kdl");
    let sheet = include_str!("../../../uwui/tests/look/tests.style.kdl");
    Look::new()
        .font(include_bytes!("../../../uwui/tests/look/Geist.ttf"))
        .font(include_bytes!("../../../uwui/tests/look/GeistMono.ttf"))
        .kinds(uwui_components::KINDS)
        .theme(Theme::from_text("base.theme", base))
        .theme_in(ColorScheme::Dark, Theme::from_text("dark.theme", dark))
        .theme_in(ColorScheme::Light, Theme::from_text("light.theme", light))
        .sheet(StyleSheet::from_text("tests.style", sheet))
}
