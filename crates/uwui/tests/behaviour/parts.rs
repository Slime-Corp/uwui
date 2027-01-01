//! The parts of a kind: what a rule sets of one takes the place of what the widget draws there, in the states
//! of the widget.

use std::cell::Cell;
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
use uwui::style::{Dimension, Display, PaintStyle};
use uwui::text::{TextBounds, literal};
use uwui::theme::{ACCENT, BUTTON_FACE, CANVAS_TEXT, StyleSheet};
use uwui::time::{FrameShown, Instant, RootClock, RootTime};
use uwui::tree::{Element, ElementState, Role, RootSettings};

use super::{App, MAIN};

static DIAL: KindSpec = KindSpec::new("tried.dial")
    .press()
    .parts(&[
        PartSpec::new("body").sized(),
        PartSpec::new("needle").reads(&["control.mark"]),
        PartSpec::new("name").reads(&["text"]),
        PartSpec::new("tip").reads(&["control.mark", "text"]),
    ])
    .reads(&[
        StyleLeaf::color("text", CANVAS_TEXT),
        StyleLeaf::color("control.track", BUTTON_FACE),
        StyleLeaf::color("control.mark", ACCENT),
        StyleLeaf::new("control.size"),
        StyleLeaf::new("control.radius"),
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

thread_local! {
    /// How many times a dial, or a lamp that flickers, was asked to draw.
    static DRAWN: Cell<usize> = const { Cell::new(0) };
}

impl Behaviour for Dial {
    type State = ();
    const KIND: &'static KindSpec = &DIAL;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let [width, height] = cx.part_size("body", [40.0, 40.0]);
        let name = cx.within_part("name", |cx| {
            cx.lay_out_own(&literal("Gain"), TextBounds::default())
        });
        Measured::new([
            width + name.width().ceil(),
            height.max(name.height().ceil()),
        ])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        DRAWN.set(DRAWN.get() + 1);
        let control = cx.control();
        let [width, height] = cx.part_size("body", [40.0, 40.0]);
        let body = Rect::new(0.0, 0.0, width, height);
        // As a widget may read a size for a color.
        let track = if control.size > 25.0 {
            BLUE
        } else {
            control.track
        };
        let rest = PaintStyle::filled(track).rounded(20.0);
        cx.part("body", body, rest, |_| {});
        let needle = Rect::new(width / 2.0 - 1.0, 0.0, 2.0, height / 2.0);
        let checked = cx.checked();
        let mark = cx.within_part("needle", |cx| cx.control().mark);
        let fill = if checked { control.track } else { mark };
        cx.part("needle", needle, PaintStyle::filled(fill), |cx| {
            if checked {
                let mark = cx.within_part("tip", |cx| cx.control().mark);
                let tip = Rect::new(needle.x, needle.y, 2.0, 2.0);
                cx.part("tip", tip, PaintStyle::filled(mark), |cx| {
                    let letter = cx.lay_out_own(&literal("T"), TextBounds::default());
                    let color = cx.text_look().color;
                    cx.text([needle.x, needle.y], letter, color);
                });
            }
        });
        let at = [width, 0.0];
        cx.part("name", beside(at), PaintStyle::default(), |cx| {
            let name = cx.lay_out_own(&literal("Gain"), TextBounds::default());
            let color = cx.text_look().color;
            cx.text(at, name, color);
        });
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name(&literal("Gain"));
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
    // On a way of its own already, it shows the same: its rule moves its border alone.
    let on_its_way = "x {\n    select kind=tried.dial part=body { states Hovered; }\n    paint border=\"#ff0000\"\n}\n";
    assert_eq!(body_under_the_pointer(on_its_way, &times), alone);
    let slower = format!(
        "{on_its_way}y {{\n    select kind=tried.dial part=body\n    transition duration=(ms)150\n}}\n"
    );
    assert_eq!(body_under_the_pointer(&slower, &times), alone);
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

/// The same where the widget's own style moved before, or moves meanwhile, whatever its colors.
#[test]
fn a_part_moves_for_what_its_widget_paints_otherwise_whatever_moves_the_widget() {
    let needle = |moved: &str, checked_at: u64| {
        let mut app = dial(&format!(
            "all {{\n    select kind=tried.dial\n    control mark=\"#ff0000\" track=\"#0000ff\"\n    \
             transition duration=(ms)100 easing=Linear\n}}\n\
             x {{\n    select kind=tried.dial part=needle\n    paint border_width=1\n}}\n\
             over {{\n    select kind=tried.dial {{ states Hovered; }}\n    {moved}\n}}\n"
        ));
        let at = |app: &mut App, ms| {
            let at = Instant::ZERO + Duration::from_millis(ms);
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
            // Known by its box: the widget may have a ground of its own under its parts.
            let needle =
                |drawn: &&BoxPrimitive| (drawn.rect.width, drawn.rect.height) == (2.0, 20.0);
            boxes(app).iter().find(needle).expect("a needle").fill
        };
        at(&mut app, 0);
        app.ui.pointer_moved(5.0, 5.0);
        let steps = (10..checked_at).step_by(10);
        let before = steps.map(|ms| at(&mut app, ms)).last().expect("a step");
        let widget = app.widget();
        app.ui
            .set_state(widget, ElementState::default().checked(true).hovered(true));
        let shown = [0, 50, 110].map(|ms| at(&mut app, checked_at + ms));
        assert_eq!(shown[0], before, "{moved}: it starts from what showed");
        assert_eq!(shown[2], BLUE, "{moved}");
        shown
    };
    let alone = needle("paint opacity=1", 200);
    assert!(alone[1] != RED && alone[1] != BLUE);
    // The ground of the widget, which its parts do not read, long before then on its way.
    assert_eq!(needle("paint background=\"#202020\"", 200), alone);
    assert_eq!(needle("paint background=\"#202020\"", 60), alone);
    // What the part shows, on its way.
    let meanwhile = needle("control mark=\"#00ff00\"", 60);
    assert!(meanwhile[0] != RED && meanwhile[1] != BLUE, "{meanwhile:?}");
}

/// The body of a dial whose own color moves, and which is checked meanwhile where `checked`, `more` styling it.
fn body_on_its_way(checked: bool, more: &str) -> Vec<Color> {
    let mut app = dial(&format!(
        "all {{\n    select kind=tried.dial\n    control track=\"#000000\"\n    \
         transition duration=(ms)100 easing=Linear\n}}\n\
         over {{\n    select kind=tried.dial {{ states Hovered; }}\n    control track=\"#ffffff\"\n}}\n\
         x {{\n    select kind=tried.dial part=body\n    paint border_width=1\n}}\n{more}"
    ));
    let mut shown = Vec::new();
    for ms in (0..=300).step_by(10) {
        if ms == 10 {
            app.ui.pointer_moved(5.0, 5.0);
        }
        if ms == 60 && checked {
            let widget = app.widget();
            app.ui
                .set_state(widget, ElementState::default().checked(true).hovered(true));
        }
        let at = Instant::ZERO + Duration::from_millis(ms);
        app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
        shown.push(boxes(&mut app)[0].fill);
    }
    shown
}

/// Something else that its widget reads changes on the way, and leaves the color of the part as it was.
#[test]
fn a_part_follows_its_widget_whatever_else_changes_meanwhile() {
    let alone = body_on_its_way(false, "");
    assert!(alone[6] != Color::BLACK && alone[7] != Color::WHITE);
    assert_eq!(body_on_its_way(true, ""), alone);
}

/// A widget whose colors the rules change at once, on its own way or long after: its part has a transition.
#[test]
fn a_part_moves_for_what_the_rules_change_at_once_of_its_widget() {
    for checked_at in [60, 300] {
        let mut app = dial(
            "all {\n    select kind=tried.dial\n    control track=\"#000000\"\n    transition duration=(ms)100\n}\n\
             over {\n    select kind=tried.dial { states Hovered; }\n    control track=\"#ffffff\"\n}\n\
             on {\n    select kind=tried.dial { states Checked; }\n    control track=\"#0000ff\"\n    \
             transition duration=(ms)0\n}\n\
             x {\n    select kind=tried.dial part=body\n    transition duration=(ms)100\n}\n",
        );
        let at = |app: &mut App, ms| {
            let at = Instant::ZERO + Duration::from_millis(ms);
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
            boxes(app)[0].fill
        };
        at(&mut app, 0);
        app.ui.pointer_moved(5.0, 5.0);
        let steps = (10..checked_at).step_by(10);
        let last = steps.map(|ms| at(&mut app, ms)).last().expect("a step");
        let widget = app.widget();
        app.ui
            .set_state(widget, ElementState::default().checked(true).hovered(true));
        assert_eq!(at(&mut app, checked_at), last, "it starts from what showed");
        let half = at(&mut app, checked_at + 50);
        assert!(half != last && half != BLUE, "{half:?}");
        assert_eq!(at(&mut app, checked_at + 110), BLUE);
    }
}

/// Neither what moved its widget long before, nor what the rules set besides at the last step of its way, changes
/// what its part shows.
#[test]
fn a_part_moves_alike_whatever_its_widget_did_before_and_whatever_is_set_besides() {
    let run = |sheet: &str, hovered: &[u64], checked_at: u64, times: [u64; 3]| {
        let mut app = dial(&format!(
            "all {{\n    select kind=tried.dial\n    control track=\"#000000\" size=16\n    \
             transition duration=(ms)100 easing=Linear\n}}\n\
             x {{\n    select kind=tried.dial part=body\n    paint border_width=1\n}}\n{sheet}"
        ));
        let body = |app: &mut App, ms| {
            let at = Instant::ZERO + Duration::from_millis(ms);
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
            let body =
                |drawn: &&BoxPrimitive| (drawn.rect.width, drawn.rect.height) == (40.0, 40.0);
            boxes(app).iter().rfind(body).expect("a body").fill
        };
        body(&mut app, 0);
        for ms in hovered {
            app.ui
                .pointer_moved(if ms % 2 == 0 { 5.0 } else { 390.0 }, 5.0);
            body(&mut app, *ms);
        }
        let hovers = hovered.last().is_some_and(|ms| ms % 2 == 0);
        times.map(|ms| {
            if ms == checked_at {
                let state = ElementState::default().checked(true).hovered(hovers);
                app.ui.set_state(app.widget(), state);
            }
            body(&mut app, ms)
        })
    };
    // Its size, by which this dial paints its body, and a ground that moves.
    let sized = "over {\n    select kind=tried.dial { states Hovered; }\n    paint background=\"#202020\"\n}\n\
         on {\n    select kind=tried.dial { states Checked; }\n    control size=30\n    paint background=\"#404040\"\n}\n";
    let never = run(sized, &[], 1000, [1000, 1050, 1110]);
    assert!(never[0] == Color::BLACK && never[1] != Color::BLACK && never[1] != never[2]);
    assert_eq!(
        run(
            sized,
            &[10, 60, 120, 201, 261, 321],
            1000,
            [1000, 1050, 1110]
        ),
        never
    );
    assert_eq!(run(sized, &[10, 60], 70, [70, 120, 180]), never);
    // A frame that comes late ends the way of the widget, and a size comes with it.
    let late = "over {\n    select kind=tried.dial { states Hovered; }\n    control track=\"#ffffff\"\n}\n\
         on {\n    select kind=tried.dial { states Checked; }\n    control radius=9\n}\n";
    let alone = run(late, &[10, 60], 0, [120, 170, 230]);
    assert_eq!(alone, [Color::WHITE; 3]);
    assert_eq!(run(late, &[10, 60], 120, [120, 170, 230]), alone);
}

/// A part that its rule no longer names goes back over the time that it began with, whatever time its widget takes
/// since.
#[test]
fn a_part_on_its_way_back_does_not_turn_round() {
    for duration in [0, 1000] {
        let mut app = dial(&format!(
            "all {{\n    select kind=tried.dial\n    control track=\"#000000\"\n    \
             transition duration=(ms)100 easing=Linear\n}}\n\
             over {{\n    select kind=tried.dial part=body {{ states Hovered; }}\n    paint background=\"#ffffff\"\n}}\n\
             on {{\n    select kind=tried.dial {{ states Checked; }}\n    transition duration=(ms){duration}\n}}\n"
        ));
        let at = |app: &mut App, ms| {
            let at = Instant::ZERO + Duration::from_millis(ms);
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
            boxes(app)[0].fill
        };
        at(&mut app, 0);
        app.ui.pointer_moved(5.0, 5.0);
        at(&mut app, 10);
        assert_eq!(at(&mut app, 200), Color::WHITE);
        app.ui.pointer_moved(390.0, 290.0);
        at(&mut app, 300);
        let half = at(&mut app, 350);
        let widget = app.widget();
        app.ui
            .set_state(widget, ElementState::default().checked(true));
        assert_eq!(at(&mut app, 350), half, "{duration}");
        assert_eq!(at(&mut app, 410), Color::BLACK, "{duration}");
    }
}

/// Where a part and its widget are each on their way, a frame draws once.
#[test]
fn a_part_and_its_widget_on_their_ways_are_drawn_once_a_frame() {
    let mut app = dial(
        "all {\n    select kind=tried.dial\n    control track=\"#000000\"\n    transition duration=(ms)100\n}\n\
         over {\n    select kind=tried.dial { states Hovered; }\n    control track=\"#ffffff\"\n}\n\
         x {\n    select kind=tried.dial part=body { states Hovered; }\n    paint border=\"#ff0000\"\n}\n",
    );
    app.ui.pointer_moved(5.0, 5.0);
    app.frame();
    for ms in [20, 40, 60] {
        let at = Instant::ZERO + Duration::from_millis(ms);
        app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
        let before = DRAWN.get();
        app.frame();
        assert_eq!(
            DRAWN.get() - before,
            2,
            "once, then by the check of the tests"
        );
    }
}

static BARS: KindSpec = KindSpec::new("tried.bars").parts(&[
    PartSpec::new("bar"),
    PartSpec::new("dot"),
    PartSpec::new("knob"),
]);

/// As many bars as it says, the first white, a knob before the second number, then a dot for each bar.
#[derive(Clone, Debug, PartialEq)]
struct Bars(usize, usize);

impl Behaviour for Bars {
    type State = ();
    const KIND: &'static KindSpec = &BARS;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        for part in ["bar", "dot"] {
            for place in 0..self.0 {
                let rect = Rect::new(10.0 * place as f32, 0.0, 5.0, 5.0);
                if part == "bar" && place == self.1 {
                    cx.part("knob", rect, PaintStyle::filled(RED), |_| {});
                }
                let fill = if place == 0 {
                    Color::WHITE
                } else {
                    Color::BLACK
                };
                cx.part(part, rect, PaintStyle::filled(fill), |_| {});
            }
        }
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
        cx.name(&literal("Bars"));
    }
}

static LAMP: KindSpec = KindSpec::new("tried.lamp").parts(&[PartSpec::new("bulb")]);

/// A lamp that shows whether its first description was lit.
#[derive(Clone, Debug, PartialEq)]
struct Lamp(bool);

impl Behaviour for Lamp {
    type State = bool;
    const KIND: &'static KindSpec = &LAMP;

    fn mount(&self, _: &mut MountCx<'_>) -> bool {
        self.0
    }

    fn draw(&self, lit: &bool, cx: &mut DrawCx<'_>) {
        let fill = if *lit { Color::WHITE } else { Color::BLACK };
        let bulb = Rect::new(0.0, 0.0, 5.0, 5.0);
        cx.part("bulb", bulb, PaintStyle::filled(fill), |_| {});
    }

    fn meaning(&self, _: &bool, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
        cx.name(&literal("Lamp"));
    }
}

static FLICKER: KindSpec = KindSpec::new("tried.flicker").parts(&[PartSpec::new("bulb")]);

/// A lamp that is lit one drawing out of two, by what no context tells.
#[derive(Clone, Debug, PartialEq)]
struct Flicker;

impl Behaviour for Flicker {
    type State = ();
    const KIND: &'static KindSpec = &FLICKER;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        DRAWN.set(DRAWN.get() + 1);
        let lit = DRAWN.get() % 2 == 0;
        let fill = if lit { Color::WHITE } else { Color::BLACK };
        let bulb = Rect::new(0.0, 0.0, 5.0, 5.0);
        cx.part("bulb", bulb, PaintStyle::filled(fill), |_| {});
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Image);
        cx.name(&literal("Flicker"));
    }
}

#[test]
#[should_panic(expected = "draws something else once asked again")]
fn a_part_s_transition_hides_no_color_that_changes_by_itself() {
    let mut app = App::empty();
    app.ui.declare_kinds(&[&FLICKER]).expect("one");
    let sheet =
        "x {\n    select kind=tried.flicker part=bulb\n    transition duration=(ms)100\n}\n";
    app.ui
        .set_style(&[StyleSheet::from_text("app.style.kdl", sheet)], &[])
        .expect("a sheet");
    app.give(Element::behaviour(Flicker, |values| values));
    app.frame();
}

/// The check of the tests sees a color wrong, though the transition of its part would hide it as it begins.
#[test]
fn a_part_s_transition_hides_nothing_from_the_check() {
    for rule in [
        "",
        "x {\n    select kind=tried.lamp part=bulb\n    paint border_width=1\n}\n",
    ] {
        let mut app = App::empty();
        app.ui.declare_kinds(&[&LAMP]).expect("one");
        let sheet = format!("all {{\n    select\n    transition duration=(ms)100\n}}\n{rule}");
        app.ui
            .set_style(&[StyleSheet::from_text("app.style.kdl", &sheet)], &[])
            .expect("a sheet");
        for lit in [false, true] {
            app.give(Element::behaviour(Lamp(lit), |values| values));
            app.frame();
        }
        let told = app.problems();
        assert!(
            told.iter().any(|told| told.contains("given")),
            "{rule}: {told:?}"
        );
    }
}

/// Each is known by its order among those of its name, whatever lies between them.
#[test]
fn a_part_drawn_more_often_or_between_others_moves_none() {
    let mut app = App::empty();
    app.ui.declare_kinds(&[&BARS]).expect("one");
    let sheet = "all {\n    select kind=tried.bars\n    transition duration=(ms)100\n}\n\
         bar {\n    select kind=tried.bars part=bar\n    paint border_width=0\n}\n\
         dot {\n    select kind=tried.bars part=dot\n    paint border_width=0\n}\n";
    app.ui
        .set_style(&[StyleSheet::from_text("app.style.kdl", sheet)], &[])
        .expect("a sheet");
    for (bars, knob) in [(2, 9), (3, 9), (3, 1), (3, 2), (1, 0), (4, 3), (4, 3)] {
        // The frame's check draws each again beside.
        let element = Element::behaviour(Bars(bars, knob), |values| values);
        app.give(element.style(|s| {
            s.width(Dimension::Pixels(50.0))
                .height(Dimension::Pixels(5.0))
        }));
        let fills: Vec<Color> = boxes(&mut app).iter().map(|drawn| drawn.fill).collect();
        let each = (0..bars).map(|place| {
            if place == 0 {
                Color::WHITE
            } else {
                Color::BLACK
            }
        });
        let mut expected: Vec<Color> = each.clone().chain(each).collect();
        if knob < bars {
            expected.insert(knob, RED);
        }
        assert_eq!(fills, expected, "{bars} {knob}");
        app.frame();
        assert!(!app.ui.needs_frame(MAIN), "{bars} {knob}");
    }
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
    // Shown again, it is where it went.
    app.give(Dial::element());
    assert_eq!(boxes(&mut app)[0].fill, RED);
    // Shown again once it is no longer checked, it begins from nothing.
    app.give(Dial::element().style(|s| s.display(Display::None)));
    app.frame();
    let widget = app.widget();
    app.ui.set_state(widget, ElementState::default());
    app.frame();
    app.give(Dial::element());
    let shown = boxes(&mut app)[0].fill;
    assert_eq!(shown, boxes(&mut dial(MOVES))[0].fill);
    app.frame();
    assert!(!app.ui.needs_frame(MAIN));
}

/// The same while the clock of its root is paused, which ends no motion.
#[test]
fn a_widget_hidden_as_a_part_is_paused_shows_where_it_went() {
    let mut app = turning(0);
    let paused = RootClock::new(RootTime::from_nanos(10_000_000), 0.0);
    app.ui.set_root_clock(app.root, paused);
    assert_ne!(boxes(&mut app)[0].fill, RED);
    app.give(Dial::element().style(|s| s.display(Display::None)));
    app.frame();
    app.give(Dial::element());
    assert_eq!(boxes(&mut app)[0].fill, RED);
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

/// The person's size of text, a curve, is asked of the size that a text has before it, whatever a rule sets of its
/// part.
#[test]
fn a_part_whose_size_no_rule_sets_keeps_its_widget_s_under_a_curve() {
    let width = |more: &str| {
        let mut app = App::empty();
        let curve = uwui::preferences::TextSize::curve(&[(13.0, 26.0), (20.0, 30.0)]);
        app.ui
            .set_preferences(Preferences::default().text_size(curve.expect("a curve")));
        let sheet = "all {\n    select kind=tried.dial\n    text {\n        style size=13 {\n            fonts \"Noto Sans\"\n        }\n    }\n}\n";
        styled(&mut app, &format!("{sheet}{more}")).expect("a sheet");
        app.give(Dial::element());
        app.frame();
        app.ui.rect(app.widget()).expect("laid out").width
    };
    let named = |rule: &str| {
        width(&format!(
            "name {{\n    select kind=tried.dial part=name\n    {rule}\n}}\n"
        ))
    };
    assert_eq!(named("text color=\"#ff0000\""), width(""));
    assert_eq!(named("text { style size=13; }"), width(""));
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
    // Each of two parts.
    let both = format!(
        "{}tip {{\n    select kind=tried.dial part=tip\n    text {{ style {{ fonts Lost; }}; }}\n}}\n",
        named("Gone")
    );
    let mut app = dial(&both);
    let widget = app.widget();
    app.ui
        .set_state(widget, ElementState::default().checked(true));
    app.frame();
    let told = app.problems();
    assert_eq!(told.len(), 2, "{told:?}");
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
