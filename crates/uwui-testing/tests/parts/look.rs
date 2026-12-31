//! A program's look: it draws the widgets of two other crates, `uwui-components`' check box and those of
//! [`widgets`](super::widgets), with pieces of its own, light or dark as the person prefers.

use uwui::behaviour::{Parts, Piece};
use uwui::preferences::ColorScheme;
use uwui::theme::{Look, StyleSheet, Theme};
use uwui_components::CHECK_BOX;

use super::widgets::{self, CHOOSER, FADER, OPTION};

/// No filled part: a halo under the knob, and a dot on it.
static FADER_PARTS: Parts = Parts::of(
    &FADER,
    &[
        Piece::part("rail"),
        Piece::part("knob")
            .under(&[Piece::own("halo")])
            .holds(&[Piece::own("dot")]),
    ],
);

/// A frame around the whole, a pill around what is chosen, whatever its width, and a bar along the start.
static CHOOSER_PARTS: Parts = Parts::of(
    &CHOOSER,
    &[
        Piece::own("frame").holds(&[Piece::own("bar").at([0.0, 0.5])]),
        Piece::slot("chosen").under(&[Piece::own("pill")]),
        Piece::part("chevron"),
    ],
);

/// No ground: the mark, a line under the whole, then the label.
static OPTION_PARTS: Parts = Parts::of(
    &OPTION,
    &[
        Piece::part("mark"),
        Piece::own("line").at([0.5, 1.0]),
        Piece::part("label"),
    ],
);

/// A ring around the box, and nothing for the tick but what it holds.
static CHECK_PARTS: Parts = Parts::of(
    &CHECK_BOX,
    &[
        Piece::part("box").under(&[Piece::own("ring")]),
        Piece::part("tick"),
        Piece::part("label"),
    ],
);

const SHEET: &str = r"
all { select; text { style { fonts Geist; }; }; }
halo {
    select kind=mixer.fader part=halo
    layout { margin start=-6 end=-6 top=-6 bottom=-6; }
}
halo_held {
    select kind=mixer.fader part=halo { states held; }
    paint background=$halo { radii 12 12 12 12; }
}
dot {
    select kind=mixer.fader part=dot
    layout { size 4 (%)50; }
    paint background=$dot
}
frame { select kind=mixer.chooser part=frame; paint background=$ground; }
bar {
    select kind=mixer.chooser part=bar { states open; }
    layout { size 3 (%)100; }
    paint background=$dot
}
pill {
    select kind=mixer.chooser part=pill
    layout { margin start=-4 end=-4; }
    paint background=$halo
}
line { select kind=mixer.option part=line; layout { size (%)100 1; }; paint background=$halo; }
line_under_the_pointer {
    select kind=mixer.option part=line { states Hovered; }
    layout { size (%)100 2; }
}
ring {
    select kind=CheckBox part=ring
    layout { margin start=-2 end=-2 top=-2 bottom=-2; }
    paint border=$dot border_width=1
}
ring_checked { select kind=CheckBox part=ring { states Checked; }; paint border=$halo; }
label { select kind=CheckBox part=label; text color=$dot; }
";

/// Its own colors, then uwui's, which every theme gives.
const DARK: &str = r##"color {
    ground "#101010"; halo "#303030"; dot "#ff0000"
    canvas_text "#ffffff"; gray_text "#808080"; button_face "#202020"; accent "#4060c0"
    highlight "#304080"; highlight_text "#ffffff"; focus "#80a0ff"
}"##;
const LIGHT: &str = r##"color {
    ground "#f0f0f0"; halo "#c0c0c0"; dot "#0000ff"
    canvas_text "#000000"; gray_text "#707070"; button_face "#e0e0e0"; accent "#2040a0"
    highlight "#a0b0ff"; highlight_text "#000000"; focus "#2040a0"
}"##;
/// Those of what uwui asks the person of agents, which an interface built with them reads.
const BASE: &str = r##"color {
    agents_panel $ground; agents_border $halo; agents_text $canvas_text; agents_muted $gray_text
    agents_button $button_face; agents_button_hover $halo; agents_focus $focus; agents_asked $accent
    agents_backdrop "#00000080"
}"##;
const MORE: &str = "color { dot \"#ffff00\"; }";

pub fn look() -> Look {
    Look::new()
        .font(include_bytes!("../../../uwui/tests/look/Geist.ttf"))
        .kinds(uwui_components::KINDS)
        .kinds(widgets::KINDS)
        .parts(&FADER_PARTS)
        .parts(&CHOOSER_PARTS)
        .parts(&OPTION_PARTS)
        .parts(&CHECK_PARTS)
        .theme(Theme::from_text("base.theme", BASE))
        .theme_in(ColorScheme::Dark, Theme::from_text("dark.theme", DARK))
        .theme_in(ColorScheme::Light, Theme::from_text("light.theme", LIGHT))
        .theme_of_more_contrast(ColorScheme::Dark, Theme::from_text("more.theme", MORE))
        .sheet(StyleSheet::from_text("look.style", SHEET))
}
