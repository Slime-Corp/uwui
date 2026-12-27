//! Q14 of the contract, from a widget's side: in a group turned, slanted and scaled, it reads the
//! pointer in its own box; menus, screen readers and input methods get the straight box around what
//! shows. The picture itself is compared in uwui-render's `tests/group.rs`.

use std::cell::RefCell;
use std::rc::Rc;
use std::task::Waker;

use slime_input::{ButtonState, MouseButton, Pointer};
use uwui::action::Origin;
use uwui::behaviour::{
    Behaviour, DrawCx, Event as Given, GivenCx, Handled, InputCx, KindSpec, Lent, MeaningCx,
    MountCx,
};
use uwui::group::Group;
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::signals::Signals;
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::time::{EventTime, FrameShown, Instant};
use uwui::tree::{Along, Element, ElementId, Layer, Place, RootSettings, Side, Ui};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;

const MAIN: TargetId = TargetId::MAIN;

/// What a probe was told, by name: where in its box, or how far.
type Told = Rc<RefCell<Vec<(&'static str, [f32; 2])>>>;

#[derive(Clone)]
struct Probe(Told);

impl PartialEq for Probe {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Probe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Probe")
    }
}

static PROBE: KindSpec = KindSpec::new("e1.probe").focus();

impl Behaviour for Probe {
    type State = ();

    const KIND: &'static KindSpec = &PROBE;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn given(&self, _: &mut Lent<'_, ()>, _: &mut GivenCx<'_>) {}

    fn input(&self, _: &mut Lent<'_, ()>, event: &Given<'_>, _: &mut InputCx<'_>) -> Handled {
        let mut told = self.0.borrow_mut();
        match event {
            Given::Pressed { at } => told.push(("pressed", *at)),
            Given::Dragged { at, moved } => {
                told.extend([("dragged", *at), ("moved", *moved)]);
            }
            Given::Released { at, over } => {
                told.push((if *over { "released" } else { "left" }, *at));
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    fn draw(&self, _: &(), _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &(), _: &mut MeaningCx<'_>) {}
}

struct App {
    signals: Signals,
    ui: Ui,
    told: Told,
    at: u64,
}

fn sized(element: Element, width: f32, height: f32) -> Element {
    element.style(move |s| {
        s.width(Dimension::Pixels(width))
            .height(Dimension::Pixels(height))
            .shrink(0.0)
    })
}

impl App {
    /// A group of 200 by 160 whose top left corner lies at 150, 100, holding a probe, a button and a
    /// field, one below the other.
    fn new() -> Self {
        let signals = Signals::new(Waker::noop().clone());
        let mut fonts = Fonts::new();
        let font = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uwui/tests/fonts/NotoSans.ttf"
        );
        fonts
            .register(std::fs::read(font).expect("the test font"))
            .expect("a font");
        let mut ui = Ui::new(fonts);
        ui.check_frames(true);
        ui.set_target_size(MAIN, TargetSize::new([500, 400], 1.0).expect("a size"));
        let told = Told::default();
        let probe = Probe(Rc::clone(&told));
        signals.enter(|| {
            let root = ui.add_root("root", RootSettings::on(MAIN), |s| {
                s.direction(uwui::style::FlexDirection::Column)
            });
            ui.build(root, 1, |children| {
                children.add("above", sized(Element::container(), 10.0, 100.0), |_| {});
                let row = sized(Element::container(), 400.0, 160.0);
                children.add("row", row, |row| {
                    row.add("before", sized(Element::container(), 150.0, 10.0), |_| {});
                    let group = sized(Element::container(), 200.0, 160.0)
                        .style(|s| s.direction(uwui::style::FlexDirection::Column))
                        .group(Group::default());
                    row.add("group", group, |group| {
                        let probe = sized(Element::behaviour(probe), 200.0, 80.0);
                        group.add("probe", probe, |_| {});
                        group.add("menu", sized(button("Menu"), 100.0, 40.0), |_| {});
                        group.add("name", sized(field::text_field("Ann"), 200.0, 40.0), |_| {});
                    });
                });
            });
        });
        let mut app = Self {
            signals,
            ui,
            told,
            at: 1_000_000_000,
        };
        app.frames();
        app
    }

    fn frames(&mut self) {
        for _ in 0..3 {
            self.at += 4_000_000;
            let now = Instant::from_nanos(self.at);
            self.ui.set_frame_shown(MAIN, FrameShown::simulated(now));
            self.signals.dispatch(&mut self.ui);
            self.signals.update(&mut self.ui, now);
            self.signals.enter(|| self.ui.frame(MAIN));
        }
    }

    fn id(&self, name: &str) -> ElementId {
        let path = format!("root/row/{name}");
        self.ui
            .element_by_path(&path)
            .unwrap_or_else(|| panic!("{path}"))
    }

    fn give(&mut self, input: Input<'_>) {
        let time = EventTime::simulated(Instant::from_nanos(self.at));
        self.signals.caused_by(Origin::Person, || {
            let _ = self.ui.event(Event::new(MAIN, time, input));
        });
    }

    fn point(&mut self, [x, y]: [f32; 2]) {
        let pointer = Pointer::MOUSE;
        self.give(Input::PointerMoved { pointer, x, y });
    }

    fn button(&mut self, state: ButtonState) {
        let (pointer, button) = (Pointer::MOUSE, MouseButton::Left);
        self.give(Input::PointerButton {
            pointer,
            button,
            state,
        });
    }
}

/// Where a group turned by `degrees`, `scale` times larger, shows the point `x` and `y` of its box,
/// worked out here by its angle and its distance from the middle, 250 and 180.
fn shown(degrees: f32, scale: f32, [x, y]: [f32; 2]) -> [f32; 2] {
    let (dx, dy) = (x - 100.0, y - 80.0);
    let far = dx.hypot(dy) * scale;
    let angle = dy.atan2(dx) + degrees.to_radians();
    [250.0 + far * angle.cos(), 180.0 + far * angle.sin()]
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}

const ANGLES: [f32; 10] = [
    0.0, 11.0, 30.0, 45.0, 77.0, 90.0, 135.0, 180.0, 233.0, 318.0,
];

#[test]
fn a_widget_reads_the_pointer_in_its_own_box_at_ten_angles() {
    let mut app = App::new();
    let group = app.id("group");
    for turn in ANGLES {
        for scale in [1.0, 0.8] {
            let placed = Group {
                turn,
                scale: [scale; 2],
                ..Group::default()
            };
            app.ui.set_group(group, Some(placed));
            app.frames();
            app.point(shown(turn, scale, [40.0, 30.0]));
            app.button(ButtonState::Pressed);
            app.point(shown(turn, scale, [70.0, 20.0]));
            app.button(ButtonState::Released);
            let told = std::mem::take(&mut *app.told.borrow_mut());
            let wanted = [
                ("pressed", [40.0, 30.0]),
                ("dragged", [70.0, 20.0]),
                ("moved", [30.0, -10.0]),
                ("released", [70.0, 20.0]),
            ];
            assert_eq!(told.len(), wanted.len(), "{turn}: {told:?}");
            for (told, wanted) in told.iter().zip(wanted) {
                let same = told.0 == wanted.0 && near(told.1, wanted.1);
                assert!(same, "{turn} {scale}: {told:?}, not {wanted:?}");
            }
        }
    }
}

#[test]
fn a_group_that_moves_under_a_still_pointer_hovers_what_comes_there() {
    let mut app = App::new();
    let group = app.id("group");
    app.point([250.0, 120.0]);
    app.frames();
    let hovered = |app: &App, name: &str| app.ui.state(app.id(name)).expect("there").hovered;
    assert!(hovered(&app, "group/probe") && !hovered(&app, "group/name"));
    // Turned over, its last line lies where its first was.
    let turned = Group {
        turn: 180.0,
        ..Group::default()
    };
    app.ui.set_group(group, Some(turned));
    assert!(app.ui.needs_frame(MAIN));
    app.frames();
    assert!(!hovered(&app, "group/probe") && hovered(&app, "group/name"));
}

#[test]
fn what_reads_a_box_from_outside_gets_the_straight_box_around_it() {
    let mut app = App::new();
    let (group, menu, name) = (app.id("group"), app.id("group/menu"), app.id("group/name"));
    let layer = app.ui.open_layer(
        "menu",
        Layer {
            place: Place::Beside {
                element: menu,
                side: Side::Below,
                along: Along::Start,
            },
            modal: false,
            dismiss: false,
        },
        |s| {
            s.width(Dimension::Pixels(50.0))
                .height(Dimension::Pixels(10.0))
        },
    );
    app.ui.set_focus(Some(name));
    for turn in ANGLES {
        let placed = Group {
            turn,
            ..Group::default()
        };
        app.ui.set_group(group, Some(placed));
        app.frames();
        // The button lies at 0, 80, 100 by 40, in the group.
        let corners = [[0.0, 80.0], [100.0, 80.0], [0.0, 120.0], [100.0, 120.0]]
            .map(|corner| shown(turn, 1.0, corner));
        let edge = |axis: usize, pick: fn(f32, f32) -> f32| {
            corners
                .iter()
                .map(|at| at[axis])
                .reduce(pick)
                .expect("four")
        };
        let around = app.ui.rect(menu).expect("there");
        let start = [edge(0, f32::min), edge(1, f32::min)];
        let end = [edge(0, f32::max), edge(1, f32::max)];
        assert!(near([around.x, around.y], start), "{turn}: {around:?}");
        let last = [around.x + around.width, around.y + around.height];
        assert!(near(last, end), "{turn}: {around:?}");
        // The menu follows, below that box, though nothing was laid out.
        let below = app.ui.rect(layer).expect("open");
        assert!(
            below.y >= around.y + around.height - 0.5,
            "{turn}: {below:?}"
        );
        assert!((below.x - around.x).abs() <= 1.0, "{turn}: {below:?}");
        // A screen reader is told it.
        let meaning = app
            .signals
            .enter(|| app.ui.meaning_of(menu))
            .expect("means");
        let bounds = meaning.bounds.expect("shown");
        assert!(near([bounds.x, bounds.y], start), "{turn}: {bounds:?}");
        // The caret of the field, whose window an input method opens there, lies in the field's.
        let field = app.ui.rect(name).expect("there");
        if let Some(caret) = app.ui.outputs(MAIN).input_area {
            let held = caret.x >= field.x - 0.5
                && caret.y >= field.y - 0.5
                && caret.x + caret.width <= field.x + field.width + 0.5
                && caret.y + caret.height <= field.y + field.height + 0.5;
            assert!(held, "{turn}: {caret:?} out of {field:?}");
        }
    }
}

/// Flattened, it shows nothing: nothing of it is pressed, and nothing fails.
#[test]
fn a_group_flattened_takes_nothing() {
    let mut app = App::new();
    let group = app.id("group");
    let flat = Group {
        scale: [0.0, 1.0],
        ..Group::default()
    };
    app.ui.set_group(group, Some(flat));
    app.frames();
    app.point([250.0, 120.0]);
    app.button(ButtonState::Pressed);
    app.button(ButtonState::Released);
    assert!(app.told.borrow().is_empty());
    app.ui.set_group(group, None);
    app.frames();
    app.button(ButtonState::Pressed);
    assert_eq!(app.told.borrow().len(), 1);
}
