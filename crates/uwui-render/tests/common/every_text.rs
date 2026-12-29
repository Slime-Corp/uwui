//! The display list that every graphics interface draws as in its references (`references.rs`): the
//! texts of every writing system of uwui's tests, emoji among them, images of colors and of coverage,
//! boxes, a gradient and a shadow, over a black target and within a window.

use std::sync::Arc;

use uwui::Rect;
use uwui::color::Color;
use uwui::display::{
    BoxPrimitive, DisplayList, GradientPrimitive, ImageKey, ImageKind, ImagePrimitive, Primitive,
    ShadowPrimitive, TextPrimitive, WindowPrimitive,
};
use uwui::style::Shadow;
use uwui::text::Fonts;

use crate::texts::{SCRIPTS, sentence};

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 480;

/// The images that the list draws: 4 × 2 texels of coverage, and 2 × 2 of colors.
pub const COVERAGE: [u8; 8] = [0, 64, 128, 255, 255, 128, 64, 0];
pub const COLORS: [u8; 16] = [
    255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 200, 200, 200, 255,
];

/// The text of every writing system, each in a color of its own over a box, in rows, and one cut by
/// its clip; images of both kinds beside them, and one that is not given; a gradient under a word,
/// small, for each of its pixels weighs in the references.
pub fn every_text(fonts: &mut Fonts) -> DisplayList {
    let mut list = DisplayList::new();
    list.push(
        Primitive::Gradient(GradientPrimitive::new(
            Rect::new(552.0, 0.0, 44.0, 30.0),
            [
                Color::linear(0.1, 0.1, 0.3),
                Color::linear(0.3, 0.1, 0.1),
                Color::linear(0.05, 0.2, 0.1),
                Color::linear(0.0, 0.0, 0.0).with_alpha(0.5),
            ],
        )),
        None,
    );
    for (index, &script) in SCRIPTS.iter().enumerate() {
        let (row, share) = (index as f32 * 58.0, index as f32 / SCRIPTS.len() as f32);
        let rect = Rect::new(8.0, row + 2.5, 624.0, 53.0);
        let shadow = Shadow::new(Color::BLACK.with_alpha(0.5), [0.0, 2.0], 5.0);
        let mut shadow = ShadowPrimitive::new(rect, [6.0; 4], shadow);
        shadow.covered = true;
        list.push(shadow, None);
        let fill = Color::linear(0.2, 0.2 + share / 4.0, 0.25).with_alpha(0.8);
        let mut bordered = BoxPrimitive::new(rect, fill);
        bordered.radii = [6.0; 4];
        bordered.border_width = 1.0;
        bordered.border = Color::linear(0.5, 0.5, 0.6);
        list.push(bordered, None);
        list.push(
            TextPrimitive::new(
                [16.4, row + 5.6],
                Arc::new(sentence(fonts, script, 1.0)),
                Color::linear(1.0, 1.0 - share, 0.4 + share / 2.0).with_alpha(0.95),
            ),
            (index == 2).then(|| Rect::new(0.0, row, 500.5, 40.25)),
        );
    }
    for (key, kind, x) in [
        (1, ImageKind::Coverage, 520.0),
        (2, ImageKind::Color, 560.0),
        (3, ImageKind::Color, 600.0),
    ] {
        let mut image = ImagePrimitive::new(Rect::new(x, 130.5, 36.0, 30.0), ImageKey(key));
        image.part = Rect::new(0.25, 0.0, 0.75, 1.0);
        image.kind = kind;
        image.color = Color::linear(1.0, 0.9, 0.8).with_alpha(0.9);
        list.push(image, Some(Rect::new(0.0, 0.0, 640.0, 156.75)));
    }
    list
}

/// `list` within a window, whose shadow lies in its margins, and which rounds what it holds.
pub fn in_a_window(list: &DisplayList) -> DisplayList {
    let mut list = list.clone();
    let rect = Rect::new(20.0, 16.0, 600.0, 440.0);
    let shadow = |offset, blur, spread, alpha| {
        let shadow =
            Shadow::new(Color::BLACK.with_alpha(alpha), [0.0, offset], blur).spread(spread);
        let mut shadow = ShadowPrimitive::new(rect, [12.0; 4], shadow);
        shadow.covered = true;
        shadow
    };
    list.set_window(Some(WindowPrimitive::new(
        Rect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
        rect,
        [12.0; 4],
        Color::linear(0.02, 0.02, 0.03).with_alpha(0.9),
        shadow(6.0, 14.0, 0.0, 0.5),
        shadow(0.0, 0.0, 1.0, 0.7),
    )));
    list
}
