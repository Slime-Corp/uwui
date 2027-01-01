//! What a look draws a kind with: what a sheet may say of its pieces, what is refused as it is written, and the
//! slots around which they lie.

use std::sync::Arc;

use uwui::behaviour::{
    Behaviour, DrawCx, KindSpec, MeaningCx, MountCx, PartSpec, Parts, Piece, World as _,
};
use uwui::display::Primitive;
use uwui::host::TargetSize;
use uwui::preferences::{ColorScheme, Preferences};
use uwui::style::PaintStyle;
use uwui::text::literal;
use uwui::theme::{Fallback, Length, Look, StyleSheet, Theme, Token, Tokens};
use uwui::time::{FrameShown, Instant, RootClock, RootTime};
use uwui::tree::{Children, Element, Role};
use uwui::{Rect, color::Color};

use super::{App, MAIN};

static SCALE: KindSpec = KindSpec::new("tried.scale")
    .parts(&[PartSpec::new("mark"), PartSpec::new("rail")])
    .slots(&["unit"]);

/// A scale: marks over a rail, which cuts them, and its unit, which the program puts there. It draws a box of 1
/// by 1 in no part, and another in its rail.
#[derive(Clone, Debug, PartialEq)]
struct Scale {
    marks: usize,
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
            cx.clipped(rail, |cx| {
                for place in 0..self.marks {
                    let mark = Rect::new(40.0 * place as f32, 2.0, 6.0, 6.0);
                    let lit = if place == self.lit {
                        Color::WHITE
                    } else {
                        Color::BLACK
                    };
                    cx.part("mark", mark, PaintStyle::filled(lit), |_| {});
                }
            });
            cx.fill(Rect::new(99.0, 0.0, 1.0, 1.0), 0.0, Color::WHITE);
        });
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
        cx.name(&literal("Scale"));
    }
}

/// The marks under the rail, each over a shade; and a cap that lies nowhere in particular.
static PARTS: Parts = Parts::of(
    &SCALE,
    &[
        Piece::part("mark").under(&[Piece::own("shade")]),
        Piece::part("rail").holds(&[Piece::own("line")]),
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
line {
    select kind=tried.scale part=line
    layout { size (%)100 2; }
    paint background="#0000ff"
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
    scale_of(3, lit)
}

fn scale_of(marks: usize, lit: usize) -> Element {
    let element = Element::behaviour(Scale { marks, lit }, |values| values);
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
        // Over the rail's box, and under what its widget draws in it.
        (rect(0.0, 4.0, 100.0, 2.0), BLUE),
        (rect(99.0, 0.0, 1.0, 1.0), Color::WHITE),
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

/// A shade is cut as the mark that it lies under, and what the look puts elsewhere is not.
#[test]
fn a_piece_is_cut_as_the_part_that_it_lies_around() {
    let mut app = App::empty();
    app.ui.set_look(look(SHEET)).expect("a look");
    app.give(scale(1));
    let (list, _) = app.ui.frame(MAIN);
    let boxes = list
        .items()
        .filter(|item| matches!(item.primitive, Primitive::Box(_)));
    let cuts: Vec<_> = boxes.map(|item| item.clip).collect();
    let rail = Some(Rect::new(0.0, 0.0, 100.0, 10.0));
    let (all, marks) = ([None; 6], [rail; 6]);
    assert_eq!(cuts, [&all[..1], &marks, &all[1..]].concat());
}

/// Through a part, all that its widget draws in it is seen, another part and the pieces around that one too, as
/// without a look.
#[test]
fn what_lies_in_a_part_is_seen_through_it() {
    let faint = "rail {\n    select kind=tried.scale part=rail\n    paint opacity=0.5\n}\n";
    let mut app = App::empty();
    let bare = Look::new().kinds(&[&SCALE]);
    let bare = bare.sheet(StyleSheet::from_text("look.style", faint));
    app.ui.set_look(bare).expect("a look");
    app.give(scale_of(1, 0));
    let [black, white, blue] =
        [Color::BLACK, Color::WHITE, BLUE].map(|color| color.with_alpha(0.5));
    let fills =
        |app: &mut App| -> Vec<Color> { boxes(app).into_iter().map(|each| each.1).collect() };
    assert_eq!(fills(&mut app), [Color::WHITE, black, white, white]);
    app.ui
        .set_look(look(&format!("{SHEET}{faint}")))
        .expect("a look");
    let red = RED.with_alpha(0.5);
    // The shade and the mark on it, the rail, its line and its point.
    assert_eq!(fills(&mut app)[1..6], [red, white, black, blue, white]);
}

/// The lengths of a sheet are logical pixels.
#[test]
fn a_piece_keeps_its_margins_and_its_size_at_the_display_s_scale() {
    let mut app = App::empty();
    app.ui
        .set_target_size(MAIN, TargetSize::new([800, 600], 2.0).expect("a size"));
    app.ui.set_look(look(SHEET)).expect("a look");
    app.give(scale(1));
    let drawn = boxes(&mut app);
    // The widget draws its marks in pixels of the screen, 6 of them each, and its box is 200 by 20.
    assert_eq!(drawn[1].0, Rect::new(0.0, 0.0, 6.0, 10.0));
    assert_eq!(drawn[10].0, Rect::new(150.0, 0.0, 40.0, 10.0));
    assert_eq!(drawn[11].0, Rect::new(166.0, 1.0, 8.0, 8.0));
}

const SLOW: &str = "mark {\n    select kind=tried.scale part=mark\n    transition duration=(ms)100 easing=Linear\n}\n";

fn at(app: &mut App, ms: u64) -> Vec<Color> {
    let at = Instant::ZERO + std::time::Duration::from_millis(ms);
    app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
    boxes(app).into_iter().map(|(_, fill)| fill).collect()
}

#[test]
fn a_part_drawn_again_after_it_was_not_starts_from_nothing() {
    let mut app = App::empty();
    app.ui.set_look(look(SLOW)).expect("a look");
    app.give(scale_of(3, 0));
    // Each mark lies under the rail, after the box that is no part.
    assert_eq!(
        at(&mut app, 0)[1..4],
        [Color::WHITE, Color::BLACK, Color::BLACK]
    );
    app.give(scale_of(2, 0));
    at(&mut app, 10);
    app.give(scale_of(3, 2));
    let drawn = at(&mut app, 20);
    assert_eq!(drawn[3], Color::WHITE, "it was not there to go from black");
    assert_eq!(drawn[1], Color::WHITE, "the first begins to go to black");
    assert!(app.ui.needs_frame(MAIN));
    assert_eq!(
        at(&mut app, 130)[1..4],
        [Color::BLACK, Color::BLACK, Color::WHITE]
    );
}

#[test]
fn a_part_holds_where_it_is_while_its_root_s_clock_is_paused() {
    let mut app = App::empty();
    app.ui.set_look(look(SLOW)).expect("a look");
    let root = app.root;
    let clock = |app: &mut App, ms: u64, speed: f64| {
        let time = RootTime::from_nanos(ms * 1_000_000);
        app.ui.set_root_clock(root, RootClock::new(time, speed));
    };
    clock(&mut app, 0, 1.0);
    app.give(scale(0));
    at(&mut app, 0);
    app.give(scale(1));
    at(&mut app, 0);
    clock(&mut app, 50, 1.0);
    let half = at(&mut app, 50);
    assert!(
        half[1] != Color::WHITE && half[1] != Color::BLACK,
        "{half:?}"
    );
    assert!(app.ui.needs_frame(MAIN));
    clock(&mut app, 50, 0.0);
    // It asks for no frame, and one drawn for another reason does not draw it again.
    app.frame();
    assert!(!app.ui.needs_frame(MAIN));
    assert_eq!(app.frame().painted, 0);
    assert_eq!(at(&mut app, 500), half);
    clock(&mut app, 50, 1.0);
    at(&mut app, 500);
    clock(&mut app, 110, 1.0);
    assert_eq!(at(&mut app, 560)[1], Color::BLACK);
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
    // One that is not shown leaves its slot empty.
    app.ui.build(root, 3, |children| {
        children.add("widget", scale(0), |children| {
            let hidden = Element::container().style(|s| s.display(uwui::style::Display::None));
            children.add("unit", hidden, |_| {});
        });
    });
    assert_ne!(plate(&mut app).1, yellow);
    // Nor does one that is no longer there keep it.
    app.ui.build(root, 4, |children| given(children, 50.0));
    assert_eq!(plate(&mut app).1, yellow);
    app.ui.build(root, 5, |children| {
        children.add("widget", scale(0), |_| {});
    });
    assert_ne!(plate(&mut app).1, yellow);
    // A child of no slot is told.
    app.ui.build(root, 6, |children| {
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

static PLAIN: KindSpec = KindSpec::new("tried.plain").press();

/// What no list declares.
const LOST: Token<Color> = Token::new("tried_lost", Fallback::Srgb(0xFF_FF_FF));

/// A widget that names no part.
#[derive(Clone, Debug, PartialEq)]
struct Plain;

impl Behaviour for Plain {
    type State = ();
    const KIND: &'static KindSpec = &PLAIN;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let color = cx.token(&LOST);
        cx.fill(Rect::new(0.0, 0.0, 1.0, 1.0), 0.0, color);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name(&literal("Plain"));
    }
}

static PLAIN_PARTS: Parts = Parts::of(&PLAIN, &[Piece::own("frame")]);
static OTHER_PARTS: Parts = Parts::of(&PLAIN, &[Piece::own("other")]);

#[test]
fn another_look_dresses_what_is_shown_under_the_program_s_own_style() {
    let of = |color: &str| {
        let sheet = format!(
            "frame {{\n    select kind=tried.plain part=frame\n    paint background=\"{color}\"\n}}\n"
        );
        let sheet = StyleSheet::from_text("look.style", sheet);
        // Of two that draw one kind, the later alone does.
        Look::new()
            .parts(&OTHER_PARTS)
            .parts(&PLAIN_PARTS)
            .sheet(sheet)
    };
    let mut app = App::empty();
    let element = Element::behaviour(Plain, |values| values);
    app.give(element.style(|s| {
        s.width(uwui::style::Dimension::Pixels(20.0))
            .height(uwui::style::Dimension::Pixels(10.0))
    }));
    let point = (Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
    let frame = |color| (Rect::new(0.0, 0.0, 20.0, 10.0), color);
    assert_eq!(boxes(&mut app), [point]);
    // A piece reaches a widget that never spoke of any.
    app.ui.set_look(of("#ff0000")).expect("a look");
    assert_eq!(boxes(&mut app), [point, frame(RED)]);
    let own = "own {\n    select kind=tried.plain part=frame { states Focused; }\n    paint background=\"#0000ff\"\n}\n";
    app.ui
        .set_style(&[StyleSheet::from_text("app.style", own)], &[])
        .expect("a sheet");
    let widget = app.widget();
    app.ui.set_focus(Some(widget));
    assert_eq!(boxes(&mut app), [point, frame(BLUE)]);
    app.ui.set_look(of("#00ff00")).expect("a look");
    assert_eq!(
        boxes(&mut app),
        [point, frame(BLUE)],
        "the program's own stays"
    );
    app.ui.set_focus(None);
    assert_eq!(boxes(&mut app), [point, frame(GREEN)]);
}

/// What is still wrong stays told, a widget whose calls read nothing that changed being asked again; and what one
/// scheme alone lacks is told as the look is given.
#[test]
fn what_is_wrong_with_a_look_is_told_whatever_the_scheme() {
    const GROUND: Token<Color> = Token::new("tried_ground", Fallback::Srgb(0));
    const GROUNDS: Tokens = Tokens::new(&[&GROUND]);
    let theme = |name, text| Theme::from_text(name, text);
    let look = Look::new()
        .tokens(GROUNDS)
        .theme_in(
            ColorScheme::Dark,
            theme("dark", "color { tried_ground \"#000000\"; }"),
        )
        .theme_in(
            ColorScheme::Light,
            theme("light", "color { another \"#ffffff\"; }"),
        );
    let mut app = App::empty();
    app.ui.check_behaviours(false);
    app.ui.set_look(look).expect("a look");
    let told = |app: &App, name: &str| {
        let problems = app.problems();
        problems.iter().filter(|told| told.contains(name)).count()
    };
    assert_eq!(told(&app, "tried_ground"), 1);
    app.give(Element::behaviour(Plain, |values| values));
    app.frame();
    assert_eq!(told(&app, "tried_lost"), 1);
    app.ui
        .set_preferences(Preferences::default().color_scheme(ColorScheme::Light));
    app.frame();
    assert_eq!(told(&app, "tried_lost"), 1);
    assert_eq!(told(&app, "tried_ground"), 1);
}

const GAP: Token<Length> = Token::new("tried_gap", Fallback::Value(3.0));
const GAPS: Tokens = Tokens::new(&[&GAP]);

/// Neither its tokens, its kinds nor its fonts.
#[test]
fn a_look_refused_leaves_nothing() {
    // The program gives the name of that token another kind, which nobody minds.
    let theme = [Theme::from_text(
        "app.theme",
        "color { tried_gap \"#ff0000\"; }",
    )];
    let named = [StyleSheet::from_text(
        "app.style",
        "a { select kind=tried.scale; paint opacity=0.5; }",
    )];
    let font = || {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/look/Geist.ttf");
        std::fs::read(path).expect("a font of the tests")
    };
    let mut app = App::empty();
    app.ui.set_style(&[], &theme).expect("a theme");
    let look = || Look::new().tokens(GAPS).kinds(&[&SCALE]).font(font());
    let broken = look().sheet(StyleSheet::from_text("look.style", "a {"));
    app.ui.set_look(broken).expect_err("it does not read");
    let fontless = look().font(b"no font".to_vec());
    // The token that the program names otherwise refuses it before.
    app.ui.set_look(fontless.clone()).expect_err("two kinds");
    app.ui.set_style(&[], &theme).expect("as before");
    app.ui.set_style(&[], &[]).expect("nothing");
    app.ui.set_look(fontless).expect_err("no font");
    // A kind that the look both gives and draws is named once by what is told.
    let wrong = look().parts(&PARTS);
    let wrong = wrong.sheet(StyleSheet::from_text("look.style", "a { select kind=1; }"));
    let told = app.ui.set_look(wrong).expect_err("no kind").to_string();
    assert_eq!(told.matches("`tried.scale`").count(), 1, "{told}");
    app.ui.set_style(&[], &theme).expect("as before");
    app.ui
        .set_style(&named, &[])
        .expect_err("no crate declares the kind");
    let shown = "a { select kind=Label; text { style { fonts Geist; }; }; }";
    app.ui
        .set_style(&[StyleSheet::from_text("app.style", shown)], &[])
        .expect("a sheet");
    app.give(Element::label("Text"));
    app.frame();
    assert_eq!(app.problems().len(), 1, "no font of `Geist`");
}

struct Bytes(Arc<[u8]>);

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// A program makes its look again to change its density.
#[test]
fn a_look_made_again_registers_its_fonts_once() {
    let look = || {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/look/Geist.ttf");
        Look::new().font(std::fs::read(path).expect("a font of the tests"))
    };
    let mut app = App::empty();
    app.ui.set_look(look()).expect("a look");
    app.give(scale(0));
    app.frame();
    app.ui.set_look(look()).expect("a look");
    // A font more lays every text out again.
    assert_eq!(app.frame().layouts, 0);
    // Nor are its bytes kept twice.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/look/Geist.ttf");
    let bytes: Arc<[u8]> = std::fs::read(path).expect("a font of the tests").into();
    app.ui
        .set_look(Look::new().font(Bytes(Arc::clone(&bytes))))
        .expect("a look");
    assert_eq!(Arc::strong_count(&bytes), 1);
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
