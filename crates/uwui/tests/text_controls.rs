//! The text of labels and of buttons in the box that it was measured in, without a GPU.

use uwui::display::Primitive;
use uwui::host::{TargetId, TargetSize};
use uwui::style::{Dimension, FlexDirection};
use uwui::text::Fonts;
use uwui::tree::{Element, RootSettings, Ui};

/// A text breaks its lines where it was measured, whatever whole pixels its box ends on, and keeps on one line what was
/// given the room for it: it is never taller than its box.
#[test]
fn a_text_is_drawn_in_the_box_that_it_was_measured_in() {
    let mut fonts = Fonts::new();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
    let font = std::fs::read(path).expect("the test font");
    fonts.register(font).expect("a font");
    let mut ui = Ui::new(fonts);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    let mut drawn = 0;
    for case in 0..1200_usize {
        let scale = [1.0, 1.25, 1.5, 2.0][case % 4];
        let size = TargetSize::new([2000, 2000], scale).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let words = ["Save ", "WOMMAWW ", "a ", "illicit ", "letter "];
        let text: String = (0..4 + case % 9)
            .map(|index| words[(case / 7 + index * index) % 5])
            .collect();
        let width = match case % 3 {
            0 => Dimension::Auto,
            _ => Dimension::Pixels(60.0 + case as f32 * 0.137),
        };
        let mut shown = Vec::new();
        ui.build(root, case as u64, |children| {
            let column = Element::container().style(|s| s.direction(FlexDirection::Column));
            children.add("column", column, |children| {
                let kinds = [Element::label(text.trim()), Element::button(text.trim())];
                for (index, element) in kinds.into_iter().enumerate() {
                    let element = element.style(|s| {
                        let s = s.fonts(vec!["Noto Sans".to_owned()]).shrink(0.0);
                        s.padding([0.0, 7.3, 5.1][case % 5 % 3]).width(width)
                    });
                    shown.push(children.add(index, element, |_| {}));
                }
            });
        });
        let (list, _) = ui.frame(TargetId::MAIN);
        let texts = list.items().filter_map(|item| match item.primitive {
            Primitive::Text(text) => Some(text),
            _ => None,
        });
        for (text, id) in texts.zip(shown) {
            let rect = ui.rect(id).expect("laid out");
            let padding = 2.0 * [0.0, 7.3, 5.1][case % 5 % 3] * scale;
            let (height, room) = (text.layout.height(), rect.height - padding);
            assert!(height <= room + 1.0, "{case}: {height} in {room}, {rect:?}");
            drawn += 1;
        }
    }
    assert_eq!(drawn, 2400);
}

/// A label as wide as its text keeps it on a line whatever its padding, which the sums of a layout add and take away.
#[test]
fn a_text_of_whole_pixels_stays_on_a_line_in_any_padding() {
    let mut fonts = Fonts::new();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
    let font = std::fs::read(path).expect("the test font");
    fonts.register(font).expect("a font");
    let mut ui = Ui::new(fonts);
    let size = TargetSize::new([2000, 2000], 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    for tenths in 0..200_u16 {
        ui.build(root, u64::from(tenths), |children| {
            // At this size, a letter is 70.125 pixels wide and a space 32.5: the line, 1748.
            let label = Element::label("aaaaaaaa aaaaaaaa aaaaaaaa").style(|s| {
                let s = s.fonts(vec!["Noto Sans".to_owned()]).font_size(125.0);
                s.padding(f32::from(tenths) / 10.0).shrink(0.0)
            });
            children.add("text", label, |_| {});
        });
        let (list, _) = ui.frame(TargetId::MAIN);
        let mut texts = list.items().filter_map(|item| match item.primitive {
            Primitive::Text(text) => Some(text.layout.lines().count()),
            _ => None,
        });
        assert_eq!(texts.next(), Some(1), "{tenths}");
    }
}
