//! Because of whom a widget does what a frame has it do.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use uwui::action::{ActionKind, FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx, Lent,
    MeaningCx, MeasureCx, Measured, MountCx, Refused, Room, World,
};
use uwui::host::{Person as _, TargetId, TargetSize};
use uwui::input::{ButtonState, MouseButton};
use uwui::signals::{Signal, cause, effect};
use uwui::style::Dimension;
use uwui::time::Instant;
use uwui::tree::{Element, ElementId, Layer, LayoutDirection, Place, RootSettings, Ui};

use super::{AGENT, App, MAIN};

/// A widget as tall as the width that it was last told, which it tells once it is so tall: what changes its
/// width reaches the program a frame later.
#[derive(Clone, Debug, PartialEq)]
struct Rows {
    wide: Signal<u32>,
    tall: Signal<u32>,
}

static ROWS: KindSpec = KindSpec::new("tried.rows");

impl Behaviour for Rows {
    type State = u32;
    const KIND: &'static KindSpec = &ROWS;

    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        0
    }

    fn measure(&self, width: &u32, _: Room, _: &mut MeasureCx<'_>) -> Measured {
        Measured::new([self.wide.get() as f32, *width as f32])
    }

    fn laid_out(&self, width: &mut Lent<'_, u32>, cx: &mut LaidCx<'_>) {
        let [wide, tall] = cx.size().map(|side| side as u32);
        if **width != wide {
            **width = wide;
        }
        self.tall.set(tall);
    }

    fn draw(&self, _: &u32, _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &u32, _: &mut MeaningCx<'_>) {}
}

#[test]
fn what_a_widget_does_of_its_box_frames_later_comes_of_who_changed_it() {
    let mut app = App::empty();
    let told: Rc<RefCell<Vec<(u32, Origin)>>> = Rc::default();
    let rows = app.ui.in_scope(|| {
        let (wide, tall) = (Signal::new(10), Signal::new(0));
        let told = Rc::clone(&told);
        effect(move |_| told.borrow_mut().push((tall.get(), cause())));
        Rows { wide, tall }
    });
    let start = |s: uwui::style::StyleBuilder| s.align_self(Some(uwui::style::Align::Start));
    let element = Element::behaviour(rows.clone(), |values| values).style(start);
    app.ui.as_origin(Origin::Program, |ui| {
        ui.view(app.root, |children| {
            children.add("rows", element, |_| {});
        });
    });
    let settle = |app: &mut App| {
        for _ in 0..4 {
            app.frame();
        }
        assert!(!app.ui.needs_frame(MAIN), "it rests");
        told.take()
    };
    settle(&mut app);
    for (wide, by) in [(20, AGENT), (30, Origin::Program), (40, AGENT)] {
        app.ui.as_origin(by, |_| rows.wide.set(wide));
        assert_eq!(settle(&mut app), [(wide, by)]);
    }
}

/// A widget that tells a number made of the direction and the scale that it was last told its box in.
#[derive(Clone, Debug, PartialEq)]
struct Turns(Signal<u32>);

static TURNS: KindSpec = KindSpec::new("tried.turns");

impl Behaviour for Turns {
    type State = ();
    const KIND: &'static KindSpec = &TURNS;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn laid_out(&self, _: &mut Lent<'_, ()>, cx: &mut LaidCx<'_>) {
        self.0
            .set(u32::from(cx.right_to_left()) + 10 * cx.scale() as u32);
    }

    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}

    fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
}

/// What a signal was set to, and because of whom.
type Set = Rc<RefCell<Vec<(u32, Origin)>>>;

fn turning() -> (App, Set) {
    let mut app = App::empty();
    let told = Set::default();
    let turns = app.ui.in_scope(|| {
        let turns = Signal::new(0);
        let told = Rc::clone(&told);
        effect(move |_| told.borrow_mut().push((turns.get(), cause())));
        turns
    });
    app.give(Element::behaviour(Turns(turns), |values| values));
    app.frame();
    app.frame();
    told.take();
    (app, told)
}

#[test]
fn a_root_that_an_agent_turns_has_its_widgets_told_because_of_the_agent() {
    let (mut app, told) = turning();
    let settings = RootSettings::on(MAIN).direction(LayoutDirection::RightToLeft);
    app.ui
        .as_origin(AGENT, |ui| ui.set_root(app.root, settings));
    app.frame();
    app.frame();
    assert_eq!(told.take(), [(11, AGENT)]);
}

const OTHER: TargetId = TargetId(1);

fn moved(app: &mut App, by: Origin, settings: RootSettings, scale: f32) {
    let size = TargetSize::new([400, 300], scale).expect("a size");
    app.ui.set_target_size(OTHER, size);
    // The other window has drawn already, at its own scale.
    app.ui.add_root("there", RootSettings::on(OTHER), |s| s);
    app.ui.frame(OTHER);
    app.ui.as_origin(by, |ui| ui.set_root(app.root, settings));
    app.ui.frame(OTHER);
    app.ui.frame(OTHER);
}

#[test]
fn what_an_agent_changed_goes_with_the_root_to_another_window() {
    // The agent moves it, to a window of another scale.
    let (mut app, told) = turning();
    moved(&mut app, AGENT, RootSettings::on(OTHER), 2.0);
    assert_eq!(told.take(), [(20, AGENT)]);
    // The agent turns it, then the program moves it before a frame.
    let (mut app, told) = turning();
    let turned = |on| RootSettings::on(on).direction(LayoutDirection::RightToLeft);
    app.ui
        .as_origin(AGENT, |ui| ui.set_root(app.root, turned(MAIN)));
    moved(&mut app, Origin::Program, turned(OTHER), 1.0);
    assert_eq!(told.take(), [(11, AGENT)]);
}

/// A widget that tells a value as each thing that it held is taken from it. The program writes its state by a
/// higher number.
#[derive(Clone, Debug, Default, PartialEq)]
struct Leaves(u32);

static LEAVES: KindSpec = KindSpec::new("tried.leaves").focus().sets_value();

impl Behaviour for Leaves {
    /// How often it was used.
    type State = u32;
    const KIND: &'static KindSpec = &LEAVES;

    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        0
    }

    fn given(&self, used: &mut Lent<'_, u32>, _: &mut GivenCx<'_>) {
        if self.0 > **used {
            **used = self.0;
        }
    }

    fn measure(&self, _: &u32, _: Room, _: &mut MeasureCx<'_>) -> Measured {
        Measured::new([50.0, 20.0])
    }

    fn draw(&self, _: &u32, _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &u32, _: &mut MeaningCx<'_>) {}

    fn input(&self, used: &mut Lent<'_, u32>, event: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        match event {
            Event::PressLost => {
                // Whoever takes it, this is no use of it.
                **used = 0;
                cx.changed(FieldValue::Number(0.0));
                cx.committed(FieldValue::Number(1.0));
            }
            Event::FocusLost => cx.committed(FieldValue::Number(2.0)),
            _ => **used += 1,
        }
        Handled::Yes
    }

    fn act(
        &self,
        used: &mut Lent<'_, u32>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let Act::SetValue(value) = act else {
            return Err(Refused::Unknown);
        };
        if *value == "ticked" {
            let checked = cx.checked();
            cx.set_checked(!checked);
            return Ok(());
        }
        **used += 1;
        if *value == "settled" {
            cx.committed(FieldValue::Number(4.0));
        }
        Ok(())
    }

    fn unmount(&self, _: &mut Lent<'_, u32>, cx: &mut ActCx<'_>) {
        cx.committed(FieldValue::Number(3.0));
    }
}

/// How an agent takes something from a widget of a root, and the values that the widget tells then.
type Takes = (
    &'static str,
    fn(&mut Ui, ElementId, ElementId),
    &'static [f64],
);

const TAKES: [Takes; 4] = [
    (
        "disables it",
        |ui, widget, _| {
            let state = ui.state(widget).expect("there").disabled(true);
            ui.set_state(widget, state);
        },
        &[1.0, 2.0],
    ),
    (
        "opens a dialog over it",
        |ui, _, _| {
            ui.add_root("dialog", RootSettings::on(MAIN).modal(), |s| s);
        },
        &[1.0, 2.0],
    ),
    (
        "moves its root to another window",
        |ui, _, root| ui.set_root(root, RootSettings::on(OTHER)),
        &[1.0, 2.0],
    ),
    ("removes it", |ui, widget, _| ui.remove(widget), &[3.0]),
];

#[test]
fn what_a_widget_tells_as_an_agent_takes_it_is_the_persons_and_its_answer_the_agents() {
    for guarded in [false, true] {
        for (what, take, values) in TAKES {
            let heard = Rc::new(RefCell::new(Vec::new()));
            let hears = Rc::clone(&heard);
            let mut element = Element::behaviour(Leaves::default(), |values| values).on_action(
                move |_, action| {
                    if let ActionKind::Committed(FieldValue::Number(value)) = action.kind {
                        hears.borrow_mut().push((value, action.origin, cause()));
                    }
                },
            );
            if guarded {
                element = element.guarded(1);
            }
            let mut app = App::of(element);
            let size = TargetSize::new([400, 300], 1.0).expect("a size");
            app.ui.set_target_size(OTHER, size);
            app.ui.set_now(Instant::ZERO + Duration::from_secs(1));
            app.ui.pointer_moved(5.0, 5.0);
            app.ui
                .pointer_button(MouseButton::Left, ButtonState::Pressed);
            let (widget, root) = (app.widget(), app.root);
            assert_eq!(app.ui.focus(), Some(widget));
            app.frame();
            app.ui.as_origin(AGENT, |ui| take(ui, widget, root));
            for on in [MAIN, OTHER, MAIN, OTHER] {
                app.ui.frame(on);
            }
            let mut heard = heard.take();
            heard.sort_by(|(one, ..), (other, ..)| one.total_cmp(other));
            // A dialog that an agent opens leaves the focus to what is guarded.
            let keeps_focus = guarded && what.contains("dialog");
            let expected: Vec<_> = (values.iter())
                .filter(|&&value| value != 2.0 || !keeps_focus)
                .map(|&value| (value, Origin::Person, AGENT))
                .collect();
            assert_eq!(heard, expected, "{what}, guarded: {guarded}");
            let focus = keeps_focus.then_some(widget);
            assert_eq!(app.ui.focus_in(MAIN), focus, "{what}, guarded: {guarded}");
        }
    }
}

#[test]
fn a_press_that_a_guard_ends_as_an_agent_moves_the_widget_is_told_in_that_frame() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let mut app = App::empty();
    let build = |app: &mut App, by, above: f32, revision| {
        let hears = Rc::clone(&heard);
        app.ui.as_origin(by, |ui| {
            ui.build(app.root, revision, |children| {
                let space = Element::container().style(|s| s.height(Dimension::Pixels(above)));
                children.add("above", space, |_| {});
                let widget = Element::behaviour(Leaves::default(), |values| values)
                    .style(|s| s.align_self(Some(uwui::style::Align::Start)))
                    .on_action(move |_, action| {
                        let told = match action.kind {
                            ActionKind::Changed(_) => "changed",
                            ActionKind::Committed(_) => "committed",
                            _ => return,
                        };
                        hears.borrow_mut().push((told, action.origin, cause()));
                    });
                children.add("widget", widget.guarded(1), |_| {});
            });
        });
    };
    let column = |s: uwui::style::StyleBuilder| s.direction(uwui::style::FlexDirection::Column);
    app.root = app.ui.add_root("column", RootSettings::on(MAIN), column);
    build(&mut app, Origin::Program, 5.0, 1);
    app.frame();
    app.ui.set_now(Instant::ZERO + Duration::from_secs(1));
    app.ui.pointer_moved(10.0, 15.0);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    app.frame();
    assert!(heard.take().is_empty());
    build(&mut app, AGENT, 8.0, 2);
    app.frame();
    // What it told waits for the next turn of the program's.
    app.frame();
    assert_eq!(
        heard.take(),
        [("changed", Origin::Person, AGENT)],
        "and commits nothing"
    );
}

/// What a widget told committed: the value, whose it is, and because of whom.
type Committed = Rc<RefCell<Vec<(f64, Origin, Origin)>>>;

fn leaving() -> (Element, Committed) {
    let heard = Committed::default();
    let hears = Rc::clone(&heard);
    let element =
        Element::behaviour(Leaves::default(), |values| values).on_action(move |_, action| {
            if let ActionKind::Committed(FieldValue::Number(value)) = action.kind {
                hears.borrow_mut().push((value, action.origin, cause()));
            }
        });
    (element, heard)
}

#[test]
fn what_an_agent_left_in_a_widget_is_never_told_as_the_persons() {
    for by in [AGENT, Origin::Program] {
        // Whatever the person does of it after, until it is told settled.
        for touched in [false, true] {
            let (element, heard) = leaving();
            let mut app = App::of(element);
            let widget = app.widget();
            app.ui.as_origin(AGENT, |ui| {
                ui.set_focus(Some(widget));
                assert!(ui.set_value(widget, "begun"));
            });
            if touched {
                app.ui.pointer_moved(5.0, 5.0);
                let (left, down) = (MouseButton::Left, ButtonState::Pressed);
                app.ui.pointer_button(left, down);
                app.ui.pointer_button(left, ButtonState::Released);
            }
            app.frame();
            app.ui.as_origin(by, |ui| ui.set_focus(None));
            app.frame();
            app.frame();
            assert_eq!(heard.take(), [(2.0, AGENT, AGENT)], "{by:?}, {touched}");
        }
    }
    // Once settled, what the person begins is theirs again.
    let (element, heard) = leaving();
    let mut app = App::of(element);
    let widget = app.widget();
    app.ui
        .as_origin(AGENT, |ui| ui.set_value(widget, "settled"));
    app.frame();
    app.ui.pointer_moved(5.0, 5.0);
    let (left, down) = (MouseButton::Left, ButtonState::Pressed);
    app.ui.pointer_button(left, down);
    app.frame();
    heard.take();
    app.ui.as_origin(Origin::Program, |ui| ui.remove(widget));
    app.frame();
    let told: Vec<_> = (heard.take().into_iter())
        .map(|(value, by, _)| (value, by))
        .collect();
    assert_eq!(told, [(3.0, Origin::Person)]);
}

#[test]
fn a_press_that_a_guard_ends_commits_nothing_and_comes_of_the_agent_that_uncovered_it() {
    let removes: fn(&mut Ui, ElementId) = |ui, panel| ui.remove(panel);
    let moves: fn(&mut Ui, ElementId) = |ui, panel| ui.set_root(panel, RootSettings::on(OTHER));
    for uncovers in [removes, moves] {
        for by in [AGENT, Origin::Program] {
            let told: Rc<RefCell<Vec<Origin>>> = Rc::default();
            let tells = Rc::clone(&told);
            let widget = Element::behaviour(Leaves::default(), |values| values);
            let mut app = App::of(widget.guarded(1).on_action(move |_, action| {
                if !matches!(action.kind, ActionKind::Press) {
                    assert!(matches!(action.kind, ActionKind::Changed(_)), "no answer");
                    tells.borrow_mut().push(cause());
                }
            }));
            let size = TargetSize::new([400, 300], 1.0).expect("a size");
            app.ui.set_target_size(OTHER, size);
            // Over its right side, and elsewhere, each in a root of its own.
            let panel = |app: &mut App, name: &str, start| {
                app.ui.add_root(name, RootSettings::on(MAIN), move |s| {
                    s.align_self(Some(uwui::style::Align::Start))
                        .width(Dimension::Pixels(20.0))
                        .height(Dimension::Pixels(20.0))
                        .margin(uwui::style::Sides {
                            start,
                            ..Default::default()
                        })
                })
            };
            let elsewhere = panel(&mut app, "elsewhere", 200.0);
            let over = panel(&mut app, "over", 30.0);
            app.frame();
            pressed(&mut app);
            app.frame();
            // What an agent removed a frame before is nothing to it.
            app.ui.as_origin(AGENT, |ui| ui.remove(elsewhere));
            app.frame();
            told.take();
            app.ui.as_origin(by, |ui| uncovers(ui, over));
            app.frame();
            app.frame();
            let because = if by == AGENT { AGENT } else { Origin::Person };
            assert_eq!(told.take(), [because]);
        }
    }
}

#[test]
fn a_field_that_an_agent_disabled_commits_because_of_it_though_the_program_moves_it_first() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hears = Rc::clone(&heard);
    let mut app = App::of(Element::text_field("").on_action(move |_, action| {
        if matches!(action.kind, ActionKind::Committed(_)) {
            hears.borrow_mut().push((action.origin, cause()));
        }
    }));
    let size = TargetSize::new([400, 300], 1.0).expect("a size");
    app.ui.set_target_size(OTHER, size);
    let field = app.widget();
    app.ui.set_focus(Some(field));
    app.ui.ime(&uwui::input::Ime::Commit("Ada".to_owned()));
    app.frame();
    app.ui.as_origin(AGENT, |ui| {
        let state = ui.state(field).expect("there").disabled(true);
        ui.set_state(field, state);
    });
    app.ui.as_origin(Origin::Program, |ui| {
        ui.set_root(app.root, RootSettings::on(OTHER));
    });
    app.ui.frame(OTHER);
    app.ui.frame(OTHER);
    assert_eq!(heard.take(), [(Origin::Person, AGENT)]);
}

#[test]
fn what_is_guarded_waits_again_in_the_window_that_it_goes_to() {
    let (element, _) = leaving();
    let mut app = App::of(element.guarded(1));
    let size = TargetSize::new([400, 300], 1.0).expect("a size");
    app.ui.set_target_size(OTHER, size);
    app.ui.set_now(Instant::ZERO + Duration::from_secs(1));
    app.frame();
    let widget = app.widget();
    let given = |app: &mut App| {
        app.ui
            .as_origin(Origin::Person, |ui| ui.set_value(widget, "begun"))
    };
    assert!(given(&mut app));
    app.ui.as_origin(AGENT, |ui| {
        ui.set_root(app.root, RootSettings::on(OTHER));
    });
    assert!(!given(&mut app));
    app.ui.frame(OTHER);
    assert!(!given(&mut app), "its half second begins");
    app.ui.set_now(Instant::ZERO + Duration::from_secs(2));
    assert!(given(&mut app));
}

/// The person presses what `app` holds, and a frame shows it.
fn pressed(app: &mut App) {
    app.ui.set_now(Instant::ZERO + Duration::from_secs(1));
    app.ui.pointer_moved(5.0, 5.0);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    app.frame();
}

#[test]
fn a_press_that_ends_as_an_agent_has_the_widget_guarded_comes_of_the_agent() {
    let told: Rc<RefCell<Vec<Origin>>> = Rc::default();
    let mut app = App::empty();
    let build = |app: &mut App, by, guarded, revision| {
        let tells = Rc::clone(&told);
        let widget =
            Element::behaviour(Leaves::default(), |values| values).on_action(move |_, action| {
                if matches!(action.kind, ActionKind::Changed(_)) {
                    tells.borrow_mut().push(cause());
                }
            });
        let widget = if guarded { widget.guarded(1) } else { widget };
        app.ui.as_origin(by, |ui| {
            ui.build(app.root, revision, |children| {
                children.add("widget", widget, |_| {});
            });
        });
    };
    build(&mut app, Origin::Program, false, 1);
    app.frame();
    pressed(&mut app);
    build(&mut app, AGENT, true, 2);
    app.frame();
    app.frame();
    assert_eq!(told.take(), [AGENT]);
}

#[test]
fn an_agent_has_nothing_committed_on_a_root_of_the_persons() {
    let mut app = App::empty();
    let size = TargetSize::new([400, 300], 1.0).expect("a size");
    app.ui.set_target_size(OTHER, size);
    let settings = RootSettings::on(MAIN).person();
    app.root = app.ui.add_root("persons", settings, |s| s);
    app.ui.view(app.root, |children| {
        children.add(
            "widget",
            Element::behaviour(Leaves::default(), |v| v),
            |_| {},
        );
    });
    app.frame();
    pressed(&mut app);
    app.ui.as_origin(AGENT, |ui| {
        ui.set_root(app.root, RootSettings::on(OTHER).person());
    });
    app.ui.frame(OTHER);
    let told = app.ui.take_person_actions();
    let committed = |kind: &ActionKind| matches!(kind, ActionKind::Committed(_));
    assert!(!told.is_empty(), "its value changed back");
    assert!(
        !told.iter().any(|action| committed(&action.kind)),
        "{told:?}"
    );
}

#[test]
fn what_nobody_wrote_in_a_widget_is_told_as_of_who_made_it() {
    for (made, whose) in [
        (Origin::Person, Origin::Program),
        (Origin::Program, Origin::Program),
        (AGENT, AGENT),
    ] {
        let (element, heard) = leaving();
        let mut app = App::empty();
        app.ui.as_origin(made, |ui| {
            ui.view(app.root, |children| {
                children.add("widget", element, |_| {});
            });
        });
        app.frame();
        let widget = app.ui.children(app.root)[0];
        app.ui.as_origin(Origin::Program, |ui| ui.remove(widget));
        app.frame();
        let told: Vec<_> = heard.take().into_iter().map(|(_, by, _)| by).collect();
        assert_eq!(told, [whose], "made by {made:?}");
    }
}

/// Whose is what `writers` wrote together.
fn whose(writers: &[Origin]) -> Origin {
    let of = |origin| writers.contains(&origin).then_some(origin);
    of(AGENT).or(of(Origin::Person)).unwrap_or(Origin::Program)
}

#[test]
fn what_a_widget_tells_at_the_end_is_of_who_wrote_it() {
    for seed in 0..300 {
        let mut random = super::random::Random(seed);
        let heard = Committed::default();
        let mut app = App::empty();
        let build = |app: &mut App, by, given, revision| {
            let hears = Rc::clone(&heard);
            let widget = Element::behaviour(Leaves(given), |v| v).on_action(move |_, action| {
                if let ActionKind::Committed(FieldValue::Number(value)) = action.kind {
                    hears.borrow_mut().push((value, action.origin, cause()));
                }
            });
            app.ui.as_origin(by, |ui| {
                ui.build(app.root, revision, |children| {
                    children.add("widget", widget, |_| {});
                });
            });
        };
        build(&mut app, Origin::Program, 0, 0);
        app.frame();
        let widget = app.ui.children(app.root)[0];
        // Who wrote what it did not tell committed yet, and whether it told all of it.
        let (mut writers, mut settled, mut given) = (vec![Origin::Program], true, 0);
        let mut steps = Vec::new();
        for step in 1..20 {
            let by = [Origin::Person, Origin::Program, AGENT][random.below(3) as usize];
            let what = ["begun", "ticked", "settled", "given", "left"][random.below(5) as usize];
            steps.push((what, by));
            // A description is the program's, though it answers the person.
            let writer = match (what, by) {
                ("given", Origin::Person) => Origin::Program,
                _ => by,
            };
            if what != "left" {
                if settled {
                    writers.clear();
                }
                // What it gives, the program knows.
                settled &= what == "given";
                writers.push(writer);
            }
            let mut expected = Vec::new();
            match what {
                "given" => {
                    given += 100;
                    build(&mut app, by, given, step);
                }
                "left" => {
                    app.ui
                        .as_origin(Origin::Program, |ui| ui.set_focus(Some(widget)));
                    app.ui.as_origin(by, |ui| ui.set_focus(None));
                    (expected, settled) = (vec![(2.0, whose(&writers))], true);
                }
                _ => {
                    assert!(app.ui.as_origin(by, |ui| ui.set_value(widget, what)));
                    if what == "settled" {
                        (expected, settled) = (vec![(4.0, by)], true);
                    }
                }
            }
            app.frame();
            let told: Vec<_> = (heard.take().into_iter())
                .map(|(value, by, _)| (value, by))
                .collect();
            assert_eq!(told, expected, "seed {seed}: {steps:?}");
        }
    }
}

#[test]
fn a_press_ends_because_of_the_agent_that_places_what_covered_it_over_another_window() {
    let told: Rc<RefCell<Vec<Origin>>> = Rc::default();
    let tells = Rc::clone(&told);
    let widget = Element::behaviour(Leaves::default(), |values| values);
    let mut app = App::of(widget.guarded(1).on_action(move |_, action| {
        if matches!(action.kind, ActionKind::Changed(_)) {
            tells.borrow_mut().push(cause());
        }
    }));
    let size = TargetSize::new([400, 300], 1.0).expect("a size");
    app.ui.set_target_size(OTHER, size);
    let there = app.ui.add_root("there", RootSettings::on(OTHER), |s| s);
    let base = app.ui.add_root("base", RootSettings::on(MAIN), |s| {
        s.margin(uwui::style::Sides {
            start: 200.0,
            ..Default::default()
        })
    });
    app.frame();
    let over = |over| Place::Floating {
        over,
        origin: [30.0, 0.0],
        size: [20.0, 20.0],
    };
    let panel = app.ui.open_layer("panel", Layer::new(over(base)), |s| s);
    app.frame();
    pressed(&mut app);
    app.frame();
    told.take();
    app.ui
        .as_origin(AGENT, |ui| ui.set_layer_place(panel, over(there)));
    app.frame();
    app.frame();
    assert_eq!(told.take(), [AGENT]);
}

#[test]
fn a_value_that_the_program_gives_back_in_answer_to_an_agent_leaves_the_persons_next_theirs() {
    let heard = Committed::default();
    let hears = Rc::clone(&heard);
    let mut app = App::empty();
    let kept = app.ui.in_scope(|| Signal::new(0));
    let widget = Element::behaviour(Leaves::default(), |values| {
        values.give(move || kept.get(), |leaves, value| leaves.0 = value)
    });
    let widget = widget.on_action(move |_, action| {
        if let ActionKind::Committed(FieldValue::Number(value)) = action.kind {
            hears.borrow_mut().push((value, action.origin, cause()));
            kept.set(kept.get() + 100);
        }
    });
    app.give(widget);
    app.frame();
    let widget = app.widget();
    for by in [AGENT, Origin::Person, Origin::Person] {
        app.ui.as_origin(by, |ui| {
            ui.set_focus(Some(widget));
            assert!(ui.set_value(widget, "begun"));
            ui.set_focus(None);
        });
        app.frame();
        app.frame();
        assert_eq!(heard.take(), [(2.0, by, by)]);
    }
}
