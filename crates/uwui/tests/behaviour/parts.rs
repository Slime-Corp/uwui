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
use uwui::host::{Person as _, TargetId, TargetSize};
use uwui::preferences::Preferences;
use uwui::style::{Display, PaintStyle};
use uwui::text::TextBounds;
use uwui::theme::{ACCENT, BUTTON_FACE, CANVAS_TEXT, StyleSheet};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, ElementState, Role, RootSettings};

use super::{App, MAIN};

static DIAL: KindSpec = KindSpec::new("tried.dial")
    .press()
    .parts(&[
        PartSpec::new("body").sized(),
        PartSpec::new("needle").reads(&["control.mark"]),
        PartSpec::new("name").reads(&["text"]),
        PartSpec::new("tip").reads(&["control.mark"]),
    ])
    .reads(&[
        StyleLeaf::color("text", CANVAS_TEXT),
        StyleLeaf::color("control.track", BUTTON_FACE),
        StyleLeaf::color("control.mark", ACCENT),
    ]);

/// A dial: its body, a needle over it that it places, and its name beside. Once checked, its needle takes the
/// color of the track and holds a tip.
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
        let checked = cx.checked();
        let mark = cx.within_part("needle", |cx| cx.control().mark);
        let fill = if checked { control.track } else { mark };
        cx.part("needle", needle, PaintStyle::filled(fill), |cx| {
            if checked {
                let mark = cx.within_part("tip", |cx| cx.control().mark);
                let tip = Rect::new(needle.x, needle.y, 2.0, 2.0);
                cx.part("tip", tip, PaintStyle::filled(mark), |_| {});
            }
        });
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

/// The color of the body of a dial under the pointer since the first frame, `ms` after it: its own style goes from
/// black to white over 100 ms, `more` styling its parts.
fn body_under_the_pointer(more: &str, times: &[u64]) -> Vec<Color> {
    let sheet = format!(
        "all {{\n    select kind=tried.dial\n    control track=\"#000000\"\n    \
         transition duration=(ms)100 easing=Linear\n}}\n\
         over {{\n    select kind=tried.dial {{ states Hovered; }}\n    control track=\"#ffffff\"\n}}\n{more}"
    );
    let mut app = dial(&sheet);
    let at = |app: &mut App, ms| {
        let at = Instant::ZERO + Duration::from_millis(ms);
        app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
        boxes(app)[0].fill
    };
    at(&mut app, 0);
    app.ui.pointer_moved(5.0, 5.0);
    let shown = times.iter().map(|&ms| at(&mut app, ms)).collect();
    at(&mut app, 200);
    app.frame();
    assert!(!app.ui.needs_frame(MAIN));
    shown
}

/// What its widget paints on its own way, a part paints with it, neither later nor over a time of its own.
#[test]
fn a_part_follows_its_widget_on_its_way() {
    let times = [0, 20, 40, 60, 80, 100, 120];
    let alone = body_under_the_pointer("", &times);
    assert!(alone[2] != Color::BLACK && alone[2] != Color::WHITE);
    assert_eq!(alone[5], Color::WHITE);
    let of_another = "x {\n    select kind=tried.dial part=needle\n    paint border_width=1\n}\n";
    assert_eq!(body_under_the_pointer(of_another, &times), alone);
    let of_its_own = "x {\n    select kind=tried.dial part=body\n    paint border_width=1\n}\n";
    assert_eq!(body_under_the_pointer(of_its_own, &times), alone);
    // On a way of its own already, it goes on to where its widget now leads it.
    let on_its_way = "x {\n    select kind=tried.dial part=body { states Hovered; }\n    paint border=\"#ff0000\"\n}\n";
    let own = body_under_the_pointer(on_its_way, &times);
    assert!(own[1] != Color::BLACK && own[1] != Color::WHITE, "{own:?}");
    assert_eq!(own[6], Color::WHITE);
    // What a rule sets of the part goes its own way meanwhile.
    let faster = "x {\n    select kind=tried.dial part=body\n    transition duration=(ms)40\n}\n\
         y {\n    select kind=tried.dial part=body { states Hovered; }\n    paint background=\"#ff0000\"\n}\n";
    let own = body_under_the_pointer(faster, &times);
    assert!(own[1] != Color::BLACK && own[1] != RED);
    assert_eq!(own[2..], [RED; 5]);
}

/// What a widget at rest paints otherwise goes over a time where a rule names the part, and at once elsewhere, as
/// where no rule names any.
#[test]
fn what_a_widget_paints_otherwise_moves_the_parts_that_a_rule_names() {
    let checked = |part: &str| {
        let mut app = dial(&format!(
            "all {{\n    select kind=tried.dial\n    control mark=\"#ff0000\" track=\"#0000ff\"\n    \
             transition duration=(ms)100\n}}\n\
             x {{\n    select kind=tried.dial part={part}\n    paint border_width=1\n}}\n"
        ));
        let widget = app.widget();
        app.ui
            .set_state(widget, ElementState::default().checked(true));
        boxes(&mut app)[1].fill
    };
    assert_eq!(checked("body"), BLUE);
    assert_eq!(checked("needle"), RED, "it starts from what showed");
}

/// A part drawn within another reads its widget's style, and nothing of what a rule sets of the one around.
#[test]
fn a_part_within_another_reads_its_widget_s_style() {
    let mut app = dial(
        "all {\n    select kind=tried.dial\n    control mark=\"#ff0000\"\n}\n\
         x {\n    select kind=tried.dial part=needle\n    control mark=\"#0000ff\"\n}\n",
    );
    assert_eq!(boxes(&mut app)[1].fill, BLUE);
    let widget = app.widget();
    app.ui
        .set_state(widget, ElementState::default().checked(true));
    assert_eq!(boxes(&mut app)[2].fill, RED);
}

/// What a part reads besides its paint follows its widget in the same way.
#[test]
fn a_part_reads_the_colors_that_its_widget_shows_on_its_way() {
    let sheet = |more: &str| {
        format!(
            "all {{\n    select kind=tried.dial\n    control mark=\"#000000\"\n    \
             transition duration=(ms)100 easing=Linear\n}}\n\
             over {{\n    select kind=tried.dial {{ states Hovered; }}\n    control mark=\"#ffffff\"\n}}\n{more}"
        )
    };
    let needle = |more: &str| {
        let mut app = dial(&sheet(more));
        app.ui.pointer_moved(5.0, 5.0);
        [0, 50, 150].map(|ms| {
            let at = Instant::ZERO + Duration::from_millis(ms);
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
            boxes(&mut app)[1].fill
        })
    };
    let alone = needle("");
    assert!(alone[1] != Color::BLACK && alone[1] != Color::WHITE);
    assert_eq!((alone[0], alone[2]), (Color::BLACK, Color::WHITE));
    let of_another = "x {\n    select kind=tried.dial part=body\n    paint border_width=1\n}\n";
    assert_eq!(needle(of_another), alone);
    let of_its_own = "x {\n    select kind=tried.dial part=needle\n    paint border_width=1\n}\n";
    assert_eq!(needle(of_its_own), alone);
    let its_own = "x {\n    select kind=tried.dial part=needle\n    control mark=\"#0000ff\"\n}\n";
    assert_eq!(needle(its_own), [BLUE; 3]);
}

const MOVES: &str = "body {\n    select kind=tried.dial part=body\n    transition duration=(ms)100\n}\n\
     on {\n    select kind=tried.dial part=body { states Checked; }\n    paint background=\"#ff0000\"\n}\n";

/// A dial whose body began to turn red at `ms`.
fn turning(ms: u64) -> App {
    let mut app = dial(MOVES);
    let at = |ms| FrameShown::simulated(Instant::ZERO + Duration::from_millis(ms));
    app.ui.set_frame_shown(MAIN, at(ms));
    let widget = app.widget();
    app.ui
        .set_state(widget, ElementState::default().checked(true));
    assert_ne!(boxes(&mut app)[0].fill, RED);
    app.ui.set_frame_shown(MAIN, at(ms + 10));
    assert_ne!(boxes(&mut app)[0].fill, RED);
    assert!(app.ui.needs_frame(MAIN));
    app
}

#[test]
fn a_widget_hidden_as_a_part_moves_rests() {
    let mut app = turning(0);
    app.give(Dial::element().style(|s| s.display(Display::None)));
    for ms in [30, 200] {
        let at = Instant::ZERO + Duration::from_millis(ms);
        app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
        app.frame();
    }
    app.frame();
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_part_is_there_at_once_on_another_target_whose_time_is_behind() {
    let other = TargetId(1);
    let mut app = turning(5_000);
    app.ui
        .set_target_size(other, TargetSize::new([400, 300], 1.0).expect("a size"));
    app.ui.set_root(app.root, RootSettings::on(other));
    let at = Instant::ZERO + Duration::from_millis(1_000);
    app.ui.set_frame_shown(other, FrameShown::simulated(at));
    let (list, _) = app.ui.frame(other);
    let body = list.items().find_map(|item| match item.primitive {
        Primitive::Box(drawn) => Some(drawn.fill),
        _ => None,
    });
    assert_eq!(body, Some(RED));
    app.ui.frame(other);
    assert!(!app.ui.needs_frame(other));
}

/// A text in the font of the icons stays in its box, a part's as an element's, whatever its rule writes first.
#[test]
fn a_part_in_the_font_of_the_icons_keeps_its_size_under_a_larger_text() {
    let width = |part: &str, rule: &str| {
        let sheet = format!(
            "all {{\n    select\n    icons font=\"Noto Sans\"\n    text {{ style {{ fonts Other; }}; }}\n}}\n\
             name {{\n    select kind=tried.dial{part}\n    text {{ {rule}; }}\n}}\n"
        );
        let mut app = App::empty();
        let larger = uwui::preferences::TextSize::factor(2.0).expect("a size");
        app.ui
            .set_preferences(Preferences::default().text_size(larger));
        styled(&mut app, &sheet).unwrap_or_else(|error| panic!("{sheet}\n{error}"));
        app.give(Dial::element());
        app.frame();
        app.ui.rect(app.widget()).expect("laid out").width
    };
    for rule in [
        "style size=10 { fonts \"Noto Sans\"; }",
        "style { fonts \"Noto Sans\"; }",
    ] {
        assert_eq!(width(" part=name", rule), width("", rule), "{rule}");
    }
}

/// Of the fonts of a part, as of an element's: told where they draw nothing, and enough where they are there.
#[test]
fn a_part_s_fonts_that_are_not_there_are_told() {
    let named = |font: &str| {
        format!(
            "name {{\n    select kind=tried.dial part=name\n    text {{ style {{ fonts \"{font}\"; }}; }}\n}}\n"
        )
    };
    let app = dial(&named("Gone"));
    let told = app.problems();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("no font of `Gone`"), "{told:?}");
    // The widget itself names none, and writes nothing out of its part.
    let app = dial(&named("Noto Sans"));
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn what_a_sheet_writes_wrongly_of_a_part_is_refused_at_its_line() {
    let cases = [
        (
            "a {\n    select kind=tried.dial part=neddle\n}\n",
            "app.style.kdl:2:28: `neddle` is not one of the names that go here\n  \
             fix: write `needle`; what goes here is one of `body`, `needle`, `name`, `tip`",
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
