//! The parts of a kind: what a rule sets of one takes the place of what the widget draws there, in the states
//! of the widget.

use std::time::Duration;

use uwui::Rect;
use uwui::behaviour::{
    Behaviour, DrawCx, KindSpec, LayOut, MeaningCx, MeasureCx, Measured, MountCx, PartSpec, Room,
    StyleLeaf, World,
};
use uwui::color::Color;
use uwui::display::{BoxPrimitive, Primitive};
use uwui::host::Person as _;
use uwui::preferences::Preferences;
use uwui::style::PaintStyle;
use uwui::text::TextBounds;
use uwui::theme::{ACCENT, BUTTON_FACE, CANVAS_TEXT, StyleSheet};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, Role};

use super::{App, MAIN};

static DIAL: KindSpec = KindSpec::new("tried.dial")
    .press()
    .parts(&[
        PartSpec::new("body").sized(),
        PartSpec::new("needle").reads(&["control.mark"]),
        PartSpec::new("name").reads(&["text"]),
    ])
    .reads(&[
        StyleLeaf::color("text", CANVAS_TEXT),
        StyleLeaf::color("control.track", BUTTON_FACE),
        StyleLeaf::color("control.mark", ACCENT),
    ]);

/// A dial: its body, a needle over it that it places, and its name beside.
#[derive(Clone, Debug, PartialEq)]
struct Dial;

impl Dial {
    fn element() -> Element {
        Element::behaviour(Self, |values| values)
    }
}

impl Behaviour for Dial {
    type State = ();
    const KIND: &'static KindSpec = &DIAL;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let [width, height] = cx.part_size("body", [40.0, 40.0]);
        let name = cx.within_part("name", |cx| cx.lay_out_own("Gain", TextBounds::default()));
        Measured::new([
            width + name.width().ceil(),
            height.max(name.height().ceil()),
        ])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let control = cx.control();
        let [width, height] = cx.part_size("body", [40.0, 40.0]);
        let body = Rect::new(0.0, 0.0, width, height);
        let rest = PaintStyle::filled(control.track).rounded(20.0);
        cx.part("body", body, rest, |_| {});
        let needle = Rect::new(width / 2.0 - 1.0, 0.0, 2.0, height / 2.0);
        let mark = cx.within_part("needle", |cx| cx.control().mark);
        cx.part("needle", needle, PaintStyle::filled(mark), |_| {});
        let at = [width, 0.0];
        cx.part("name", beside(at), PaintStyle::default(), |cx| {
            let name = cx.lay_out_own("Gain", TextBounds::default());
            let color = cx.text_look().color;
            cx.text(at, name, color);
        });
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name("Gain");
    }
}

fn beside([x, y]: [f32; 2]) -> Rect {
    Rect::new(x, y, 30.0, 20.0)
}

fn styled(app: &mut App, sheet: &str) -> Result<(), String> {
    app.ui.declare_kinds(&[&DIAL]).expect("one dial");
    app.ui
        .set_style(&[StyleSheet::from_text("app.style.kdl", sheet)], &[])
        .map_err(|errors| errors.to_string())
}

/// A dial in the look `sheet`, drawn once.
fn dial(sheet: &str) -> App {
    let mut app = App::empty();
    styled(&mut app, sheet).unwrap_or_else(|error| panic!("{sheet}\n{error}"));
    app.give(Dial::element());
    app.frame();
    app
}

/// The boxes that the interface draws, in order.
fn boxes(app: &mut App) -> Vec<BoxPrimitive> {
    let (list, _) = app.ui.frame(MAIN);
    let drawn = list.items().filter_map(|item| match item.primitive {
        Primitive::Box(drawn) => Some(*drawn),
        _ => None,
    });
    drawn.collect()
}

const RED: Color = Color::linear(1.0, 0.0, 0.0);
const BLUE: Color = Color::linear(0.0, 0.0, 1.0);

#[test]
fn a_sheet_replaces_a_part_and_never_adds_to_it() {
    let before = boxes(&mut dial(""));
    assert_eq!(before.len(), 2, "its body and its needle");
    let mut app = dial(
        "needle {\n    select kind=tried.dial part=needle\n    paint background=\"#ff0000\" {\n        \
         radii 1 1 1 1\n    }\n}\n\
         held {\n    select kind=tried.dial part=needle { states Focused; }\n    \
         paint border=\"#0000ff\" border_width=2\n}\n",
    );
    let after = boxes(&mut app);
    assert_eq!(after.len(), 2, "in place of its own, not over it");
    assert_eq!(after[0], before[0], "the other part as it was");
    // Where the widget says, as the sheet says.
    assert_eq!((after[1].rect, after[1].fill), (before[1].rect, RED));
    assert_eq!((after[1].radii, after[1].border_width), ([1.0; 4], 0.0));
    // A state of the widget reaches its part.
    let widget = app.widget();
    app.ui.set_focus(Some(widget));
    let held = boxes(&mut app);
    assert_eq!(
        (held[1].fill, held[1].border_width, held[1].border),
        (RED, 2.0, BLUE)
    );
    app.ui.set_focus(None);
    assert_eq!(boxes(&mut app)[1], after[1]);
}

#[test]
fn what_no_rule_sets_of_a_part_is_its_widget_s() {
    let mut app = dial(
        "all {\n    select kind=tried.dial\n    control mark=\"#0000ff\" track=\"#ff0000\"\n}\n\
         body {\n    select kind=tried.dial part=body\n    paint opacity=0.5\n}\n",
    );
    let drawn = boxes(&mut app);
    assert_eq!(drawn[0].radii, [20.0; 4], "the widget's own corners");
    assert_eq!(drawn[0].fill, RED.with_alpha(0.5));
    assert_eq!(drawn[1].fill, BLUE);
    // Of the part alone, what it reads besides its paint.
    let mut app =
        dial("needle {\n    select kind=tried.dial part=needle\n    control mark=\"#0000ff\"\n}\n");
    assert_eq!(boxes(&mut app)[1].fill, BLUE);
}

#[test]
fn a_part_s_size_and_text_lay_its_widget_out() {
    let fonts =
        "all {\n    select kind=tried.dial\n    text { style { fonts \"Noto Sans\"; }; }\n}\n";
    let mut app = dial(fonts);
    let before = app.ui.rect(app.widget()).expect("laid out");
    let sheet = "body {\n    select kind=tried.dial part=body\n    layout {\n        size 60 80\n    }\n}\n";
    styled(&mut app, &format!("{fonts}{sheet}")).expect("a sheet");
    let drawn = boxes(&mut app);
    assert_eq!((drawn[0].rect.width, drawn[0].rect.height), (60.0, 80.0));
    let after = app.ui.rect(app.widget()).expect("laid out");
    assert_eq!(after.width - before.width, 20.0);
    let sheet = "name {\n    select kind=tried.dial part=name\n    text {\n        style size=40\n    }\n}\n";
    styled(&mut app, &format!("{fonts}{sheet}")).expect("a sheet");
    app.frame();
    let name = |app: &App| app.ui.rect(app.widget()).expect("laid out").width - 40.0;
    let named = name(&app);
    assert!(named > before.width - 40.0, "{named:?} {before:?}");
    // The person's size of text multiplies what the part's rule sets, as any other's.
    let larger = uwui::preferences::TextSize::factor(2.0).expect("a size");
    app.ui
        .set_preferences(Preferences::default().text_size(larger));
    app.frame();
    let read = name(&app);
    assert!((read / named - 2.0).abs() < 0.05, "{read} {named}");
}

#[test]
fn a_part_s_colors_go_over_its_transition_and_rest_once_there() {
    let mut app = dial(
        "body {\n    select kind=tried.dial part=body\n    transition duration=(ms)100 easing=Linear\n}\n\
         under {\n    select kind=tried.dial part=body { states Hovered; }\n    paint background=\"#ff0000\"\n}\n",
    );
    let at = |app: &mut App, ms| {
        let at = Instant::ZERO + Duration::from_millis(ms);
        app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
        boxes(app)[0].fill
    };
    let rest = at(&mut app, 0);
    app.ui.pointer_moved(5.0, 5.0);
    assert_eq!(at(&mut app, 10), rest, "it starts from what showed");
    assert!(app.ui.needs_frame(MAIN));
    let half = at(&mut app, 60);
    assert!(half != rest && half != RED, "{half:?}");
    assert_eq!(at(&mut app, 120), RED);
    at(&mut app, 130);
    let (_, stats) = app.ui.frame(MAIN);
    assert!(!stats.animating && !app.ui.needs_frame(MAIN), "{stats:?}");
    // Turned back on the way, it goes from there.
    app.ui.pointer_moved(390.0, 290.0);
    at(&mut app, 200);
    let back = at(&mut app, 250);
    app.ui.pointer_moved(5.0, 5.0);
    assert_eq!(at(&mut app, 250), back);
    // Less motion ends it at once, and starts none.
    app.ui
        .set_preferences(Preferences::default().reduced_motion(true));
    assert_eq!(at(&mut app, 252), RED);
    app.ui.pointer_moved(390.0, 290.0);
    assert_eq!(at(&mut app, 253), rest);
}

#[test]
fn what_a_sheet_writes_wrongly_of_a_part_is_refused_at_its_line() {
    let cases = [
        (
            "a {\n    select kind=tried.dial part=neddle\n}\n",
            "app.style.kdl:2:28: `neddle` is not one of the names that go here\n  \
             fix: write `needle`; what goes here is one of `body`, `needle`, `name`",
        ),
        (
            "a {\n    select part=needle\n}\n",
            "app.style.kdl:2:12: `part` names a part of a kind, and this rule names no kind\n  \
             fix: name the one that has it, `select kind=… part=…`",
        ),
        (
            "a {\n    select kind=Slider part=knob\n}\n",
            "app.style.kdl:2:24: a `Slider` has no parts\n  \
             fix: leave `part` out, or select a kind that has them",
        ),
        (
            "a {\n    select kind=tried.dail part=needle\n}\n",
            "app.style.kdl:2:12: no crate declares the kind `tried.dail`\n  \
             fix: write `tried.dial`, or give the kinds of its crate to `Ui::declare_kinds`, or to the look \
             of the host, before the sheet",
        ),
        (
            "a {\n    select part=needle kind=tried.dial\n    layout grow=1\n}\n",
            "app.style.kdl:3:12: the part `needle` of a `tried.dial` never reads `layout.grow`, which its rule \
             sets\n  \
             fix: leave it out, or set it for the element itself, without `part`",
        ),
        (
            "a {\n    select kind=tried.dial part=body\n    text color=\"#ffffff\"\n}\n",
            "app.style.kdl:3:10: the part `body` of a `tried.dial` never reads `text.color`, which its rule \
             sets\n  \
             fix: leave it out, or set it for the element itself, without `part`",
        ),
        (
            "a {\n    select kind=tried.dial part=body { states Pressed; }\n    paint border_width=2\n    \
             layout { size 1 1; }\n}\n",
            "app.style.kdl:4:14: a rule for the state `Pressed` sets `layout.size`, which lays the element out: \
             one that shrinks under the pointer would leave it and come back without end\n  \
             fix: set it in a rule that names neither `Hovered` nor `Pressed`",
        ),
    ];
    let mut app = App::empty();
    for (sheet, text) in cases {
        assert_eq!(styled(&mut app, sheet).expect_err(sheet), text, "{sheet}");
    }
}
