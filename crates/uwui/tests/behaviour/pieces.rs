//! What a look draws a kind with: what a sheet may say of its pieces, what is refused as it is written, and the
//! slots around which they lie.

use uwui::behaviour::{Behaviour, DrawCx, KindSpec, MeaningCx, MountCx, PartSpec, Parts, Piece};
use uwui::display::Primitive;
use uwui::style::PaintStyle;
use uwui::theme::{Look, StyleSheet};
use uwui::tree::{Children, Element, Role};
use uwui::{Rect, color::Color};

use super::{App, MAIN};

static SCALE: KindSpec = KindSpec::new("tried.scale")
    .parts(&[PartSpec::new("mark"), PartSpec::new("rail")])
    .slots(&["unit"]);

/// A scale: three marks over a rail, and its unit, which the program puts there. What it draws in no part is a
/// box of 1 by 1.
#[derive(Clone, Debug, PartialEq)]
struct Scale {
    /// The mark that is lit.
    lit: usize,
}

impl Behaviour for Scale {
    type State = ();
    const KIND: &'static KindSpec = &SCALE;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        cx.fill(Rect::new(0.0, 0.0, 1.0, 1.0), 0.0, Color::WHITE);
        let rail = Rect::new(0.0, 0.0, 100.0, 10.0);
        cx.part("rail", rail, PaintStyle::filled(Color::BLACK), |cx| {
            // One part drawn within another.
            for place in 0..3 {
                let mark = Rect::new(40.0 * place as f32, 2.0, 6.0, 6.0);
                let lit = if place == self.lit {
                    Color::WHITE
                } else {
                    Color::BLACK
                };
                cx.part("mark", mark, PaintStyle::filled(lit), |_| {});
            }
        });
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
        cx.name("Scale");
    }
}

/// The marks under the rail, each over a shade; and a cap that lies nowhere in particular.
static PARTS: Parts = Parts::of(
    &SCALE,
    &[
        Piece::part("mark").under(&[Piece::own("shade")]),
        Piece::part("rail"),
        Piece::own("cap").at([1.0, 0.0]).holds(&[Piece::own("gem")]),
        Piece::slot("unit").under(&[Piece::own("plate")]),
    ],
);

const SHEET: &str = r##"
shade {
    select kind=tried.scale part=shade
    layout { margin top=-1 bottom=-1; }
    paint background="#ff0000"
}
cap {
    select kind=tried.scale part=cap
    layout { size 20 (%)50; margin end=5; }
    paint background="#00ff00" opacity=0.5
}
gem {
    select kind=tried.scale part=gem
    layout { size 4 4; }
    paint background="#0000ff" opacity=0.5
}
plate {
    select kind=tried.scale part=plate
    paint background="#ffff00"
    transition duration=(ms)100
}
"##;

fn look(sheet: &str) -> Look {
    let sheet = StyleSheet::from_text("look.style", sheet);
    Look::new().parts(&PARTS).sheet(sheet)
}

fn scale(lit: usize) -> Element {
    let element = Element::behaviour(Scale { lit }, |values| values);
    element.style(|s| {
        s.width(uwui::style::Dimension::Pixels(100.0))
            .height(uwui::style::Dimension::Pixels(10.0))
    })
}

fn boxes(app: &mut App) -> Vec<(Rect, Color)> {
    let (list, _) = app.ui.frame(MAIN);
    let boxes = list.items().filter_map(|item| match item.primitive {
        Primitive::Box(drawn) => Some((drawn.rect, drawn.fill)),
        _ => None,
    });
    boxes.collect()
}

const RED: Color = Color::linear(1.0, 0.0, 0.0);
const GREEN: Color = Color::linear(0.0, 1.0, 0.0);
const BLUE: Color = Color::linear(0.0, 0.0, 1.0);

#[test]
fn pieces_lie_in_their_order_each_part_as_often_as_its_widget_draws_it() {
    let mut app = App::empty();
    app.ui.set_look(look(SHEET)).expect("a look");
    app.give(scale(1));
    let drawn = boxes(&mut app);
    let rect = |x: f32, y: f32, width: f32, height: f32| Rect::new(x, y, width, height);
    let expected = [
        (rect(0.0, 0.0, 1.0, 1.0), Color::WHITE),
        (rect(0.0, 1.0, 6.0, 8.0), RED),
        (rect(0.0, 2.0, 6.0, 6.0), Color::BLACK),
        (rect(40.0, 1.0, 6.0, 8.0), RED),
        (rect(40.0, 2.0, 6.0, 6.0), Color::WHITE),
        (rect(80.0, 1.0, 6.0, 8.0), RED),
        (rect(80.0, 2.0, 6.0, 6.0), Color::BLACK),
        (rect(0.0, 0.0, 100.0, 10.0), Color::BLACK),
        // At the end of the room that its margin leaves, half as tall as the widget.
        (rect(75.0, 0.0, 20.0, 5.0), GREEN.with_alpha(0.5)),
        // In the middle of it, seen through both.
        (rect(83.0, 1.0, 4.0, 4.0), BLUE.with_alpha(0.25)),
    ];
    assert_eq!(drawn, expected);
    // Nothing moves by itself, though one name was drawn in three colors.
    app.ui.frame(MAIN);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_piece_lies_around_what_the_program_puts_in_a_slot() {
    let given = |children: &mut Children<'_>, width: f32| {
        children.add("widget", scale(0), |children| {
            let unit = Element::container().style(|s| {
                s.width(uwui::style::Dimension::Pixels(width))
                    .height(uwui::style::Dimension::Pixels(8.0))
            });
            children.add("unit", unit, |_| {});
        });
    };
    let mut app = App::empty();
    app.ui.set_look(look(SHEET)).expect("a look");
    let root = app.root;
    app.ui.build(root, 1, |children| given(children, 30.0));
    let plate = |app: &mut App| *boxes(app).last().expect("drawn");
    let yellow = Color::linear(1.0, 1.0, 0.0);
    assert_eq!(plate(&mut app), (Rect::new(0.0, 0.0, 30.0, 8.0), yellow));
    // It follows what moves alone, which its widget did not.
    app.ui.build(root, 2, |children| given(children, 50.0));
    assert_eq!(plate(&mut app).0.width, 50.0);
    assert!(app.ui.problems().next().is_none());
    // A child of no slot is told.
    app.ui.build(root, 3, |children| {
        children.add("widget", scale(0), |children| {
            children.add("units", Element::container(), |_| {});
        });
    });
    let problem = app.ui.problems().next().expect("told").to_string();
    assert!(
        problem.contains("`tried.scale` has no slot `units`")
            && problem.contains("give it the key of one of them, `unit`"),
        "{problem}"
    );
}

#[test]
fn what_a_sheet_writes_wrongly_of_a_piece_is_refused_at_its_line() {
    let cases = [
        (
            "a {\n    select kind=tried.scale part=shad\n}\n",
            "look.style:2:29: `shad` is not one of the names that go here\n  \
             fix: write `shade`; what goes here is one of `mark`, `rail`, ",
        ),
        (
            "a {\n    select kind=tried.scale part=cap\n    layout grow=1\n}\n",
            "look.style:3:12: the piece `cap` that the look gives a `tried.scale` never reads `layout.grow`, which \
             its rule sets\n  \
             fix: leave it out: a box of the look's own has a paint, a transition, a size and margins",
        ),
        (
            "a {\n    select kind=tried.scale part=cap\n    paint backdrop=\"#ffffff\"\n}\n",
            "look.style:3:11: the piece `cap` that the look gives a `tried.scale` never reads `paint.backdrop`, \
             which its rule sets\n",
        ),
    ];
    let mut app = App::empty();
    for (sheet, text) in cases {
        let error = app.ui.set_look(look(sheet)).expect_err(sheet).to_string();
        assert!(error.starts_with(text), "{sheet}\n{error}");
    }
    // Its size under the pointer moves nothing of the widget's.
    let sheet = "a {\n    select kind=tried.scale part=cap { states Hovered; }\n    layout { size 1 1; }\n}\n";
    app.ui.set_look(look(sheet)).expect("a look");
    // Without the look, the name is nobody's.
    let error = app.ui.set_look(
        Look::new()
            .kinds(&[&SCALE])
            .sheet(StyleSheet::from_text("s", sheet)),
    );
    assert!(error.is_err());
}

/// What stops the build of pieces written in a `static` stops a call made as the program runs.
#[test]
fn pieces_that_break_the_contract_of_their_kind_are_refused() {
    const CASES: [(&[Piece], &str); 7] = [
        (&[Piece::part("knob")], "no part of this name"),
        (&[Piece::slot("rail")], "no slot of this name"),
        (&[Piece::own("rail")], "the name of a part or a slot"),
        (&[Piece::own("unit")], "the name of a part or a slot"),
        (&[Piece::own("Cap")], "named in lowercase letters"),
        (
            &[Piece::own("cap").holds(&[Piece::part("mark")])],
            "a widget places its own parts",
        ),
        (
            &[Piece::own("cap").under(&[Piece::own("cap")])],
            "two pieces have one name",
        ),
    ];
    for (pieces, why) in CASES {
        let refused = std::panic::catch_unwind(|| Parts::of(&SCALE, pieces));
        let error = refused.expect_err(why);
        let text = error.downcast_ref::<&str>().copied().unwrap_or_default();
        assert!(text.contains(why), "{pieces:?}: {text}");
    }
    let of_a_part = std::panic::catch_unwind(|| Piece::part("rail").at([0.0, 0.0]));
    assert!(of_a_part.is_err(), "its widget places it");
    let past = std::panic::catch_unwind(|| Piece::own("cap").at([0.0, f32::NAN]));
    assert!(past.is_err(), "a share is a number from 0 to 1");
}
