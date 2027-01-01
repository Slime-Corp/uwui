//! uwui's own widgets in the fake language of tests: each text of theirs is a message that a translation would
//! replace, and has room for a longer one.

use uwui::message;
use uwui::style::Align;
use uwui::text::Fonts;
use uwui::theme::{StyleSheet, Theme};
use uwui::tree::{Element, Ui};
use uwui_components::{CHECK_BOX, KINDS, check_box};
use uwui_testing::Kit;

fn interface() -> Ui {
    let mut fonts = Fonts::new();
    for font in [
        include_bytes!("../../uwui/tests/look/Geist.ttf").as_slice(),
        include_bytes!("../../uwui/tests/look/GeistMono.ttf"),
    ] {
        fonts.register(font).expect("a font that reads");
    }
    let mut ui = Ui::new(fonts);
    ui.declare_kinds(KINDS).expect("declared once");
    let sheet = include_str!("../../uwui/tests/look/tests.style.kdl");
    let base = include_str!("../../uwui/tests/look/base.theme.kdl");
    let dark = include_str!("../../uwui/tests/look/dark.theme.kdl");
    ui.set_style(
        &[StyleSheet::from_text("tests.style", sheet)],
        &[("base", base), ("dark", dark)].map(|(name, text)| Theme::from_text(name, text)),
    )
    .expect("the look of uwui's tests reads");
    ui
}

#[test]
fn every_widget_of_uwuis_speaks_the_fake_language() {
    // A widget of each kind, with its texts.
    type Shown = (&'static str, fn() -> Element);
    let shown: [Shown; 1] = [(CHECK_BOX.name(), || {
        check_box(message!("loop", "Loop the whole playlist"), false)
    })];
    let kinds: Vec<&str> = KINDS.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        shown.map(|(kind, _)| kind).as_slice(),
        kinds,
        "a kind without its case here"
    );
    for (_, widget) in shown {
        Kit::new(interface, move || {
            widget().style(|s| s.align_self(Some(Align::Start)))
        })
        .check_texts();
    }
}
