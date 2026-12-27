//! Part 8 of the contract, Q16: a panic at each call of a widget and of its program in turn, their
//! states' drops included. The host catches it, closes that interface alone, and goes on; and every
//! move of a box that takes a press is told.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::task::Waker;
use std::time::Duration;

use slime_input::{
    ButtonState, CursorShape, Ime, Key as Pressed, KeyCode, KeyEvent, MouseButton, NamedKey,
    ScrollDelta,
};
use uwui::action::{Action, ActionKind, Origin};
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx,
    Lent, MeaningCx, MeasureCx, Measured, MountCx, Place, Refused, Room, Rows, ShownText, Stands,
    Text, TextEdit, TextView, View,
};
use uwui::display::DisplayItem;
use uwui::group::Group;
use uwui::host::{Person, TargetId, TargetSize, TextQuery, TextUnit};
use uwui::signals::{self, Signal, Signals};
use uwui::style::{Dimension, FlexDirection, StyleBuilder};
use uwui::text::Fonts;
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, ElementId, Key, RootSettings, Ui};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::mentions::{Mentions, Piece, Pieces, State as Held};

const MAIN: TargetId = TargetId::MAIN;
const AGENT: Origin = Origin::Agent(7);

thread_local! {
    /// How many calls are made before the one that panics; none for never.
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
    /// Whether each state panics again as it goes, once a call has.
    static AGAIN: Cell<bool> = const { Cell::new(false) };
    static THROWN: Cell<bool> = const { Cell::new(false) };
    static MADE: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// The call `name` is made: it panics if its turn has come.
fn step(name: &'static str) {
    MADE.with_borrow_mut(|made| made.push(name));
    match LEFT.get() {
        Some(0) => {
            LEFT.set(None);
            THROWN.set(true);
            panic!("thrown at {name}");
        }
        Some(left) => LEFT.set(Some(left - 1)),
        None => {}
    }
}

/// What a widget keeps, whose drop is a call as any other.
struct Fuse(&'static str);

impl Drop for Fuse {
    fn drop(&mut self) {
        // A task's own values go as it unwinds: nothing contains a second panic there.
        let unwinds = self.0 != "drop of a state" && std::thread::panicking();
        if AGAIN.get() && THROWN.get() && !unwinds {
            panic!("thrown again at {}", self.0);
        }
        step(self.0);
    }
}

/// A field with elements in its lines, each of whose calls may panic.
#[derive(Clone, Debug, PartialEq)]
struct Fused(Mentions);

struct State {
    held: Held,
    _fuse: Fuse,
}

static KIND: KindSpec = KindSpec::new("e1.fused")
    .focus()
    .acts(&[
        ActSpec::for_agents("set_value"),
        ActSpec::for_agents("fail"),
    ])
    .text::<Fused>()
    .rows::<Fused>();

fn held(state: &mut State) -> &mut Held {
    &mut state.held
}

impl Behaviour for Fused {
    type State = State;
    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, cx: &mut MountCx<'_>) -> State {
        // What it makes is its element's, whose panic leaves it too.
        signals::spawn(async {
            let _fuse = Fuse("drop of a widget's task");
            step("a widget's task");
            signals::sleep(Duration::from_secs(3600)).await;
        });
        let held = self.0.mount(cx);
        step("mount");
        State {
            held,
            _fuse: Fuse("drop of a state"),
        }
    }
    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        self.0.given(&mut state.part(held), cx);
        step("given");
        cx.wake_at(Instant::from_nanos(1_200_000_000));
    }
    fn measure(&self, state: &State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let measured = self.0.measure(&state.held, room, cx);
        step("measure");
        measured
    }
    fn laid_out(&self, state: &mut Lent<'_, State>, cx: &mut LaidCx<'_>) {
        self.0.laid_out(&mut state.part(held), cx);
        step("laid_out");
    }
    fn draw(&self, state: &State, cx: &mut DrawCx<'_>) {
        self.0.draw(&state.held, cx);
        step("draw");
    }
    fn input(
        &self,
        state: &mut Lent<'_, State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let handled = self.0.input(&mut state.part(held), event, cx);
        step(if matches!(event, Event::Woken) {
            "woken"
        } else {
            "input"
        });
        handled
    }
    fn cursor(&self, state: &State, at: [f32; 2], cx: &mut MeaningCx<'_>) -> CursorShape {
        step("cursor");
        self.0.cursor(&state.held, at, cx)
    }
    fn meaning(&self, state: &State, cx: &mut MeaningCx<'_>) {
        self.0.meaning(&state.held, cx);
        step("meaning");
    }
    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let done = self.0.act(&mut state.part(held), act, cx);
        step("act");
        done
    }
    fn unmount(&self, state: &mut Lent<'_, State>, cx: &mut ActCx<'_>) {
        self.0.unmount(&mut state.part(held), cx);
        step("unmount");
    }
}

impl Text for Fused {
    fn text<'a>(&self, state: &'a State) -> TextView<'a> {
        step("text");
        self.0.text(&state.held)
    }
    fn shown(&self, state: &State, cx: &mut LaidCx<'_>) -> ShownText {
        let shown = self.0.shown(&state.held, cx);
        step("shown");
        shown
    }
    fn edit(&self, state: &mut Lent<'_, State>, edit: &TextEdit<'_>, cx: &mut ActCx<'_>) -> bool {
        let changed = self.0.edit(&mut state.part(held), edit, cx);
        step("edit");
        changed
    }
}

impl Rows for Fused {
    fn wanted(&self, state: &State, view: View, cx: &mut MeaningCx<'_>) -> Vec<Key> {
        step("wanted");
        self.0.wanted(&state.held, view, cx)
    }
    fn place(
        &self,
        state: &State,
        key: &Key,
        room: [f32; 2],
        cx: &mut MeaningCx<'_>,
    ) -> Option<Place> {
        step("place");
        self.0.place(&state.held, key, room, cx)
    }
    fn sized(&self, state: &mut Lent<'_, State>, key: &Key, size: [f64; 2]) {
        self.0.sized(&mut state.part(held), key, size);
        step("sized");
    }
    fn stands(&self, state: &State, key: &Key, cx: &mut MeaningCx<'_>) -> Stands {
        step("stands");
        self.0.stands(&state.held, key, cx)
    }
    fn extent(&self, state: &State, room: [f32; 2], cx: &mut MeaningCx<'_>) -> [f64; 2] {
        step("extent");
        self.0.extent(&state.held, room, cx)
    }
    fn renamed(&self, state: &mut Lent<'_, State>, old: &Key, new: &Key) {
        self.0.renamed(&mut state.part(held), old, new);
        step("renamed");
    }
    fn dropped(&self, state: &mut Lent<'_, State>, key: &Key) {
        self.0.dropped(&mut state.part(held), key);
        step("dropped");
    }
}

/// Every call of the contract, and what a program gives the graph.
const CALLS: [&str; 32] = [
    "a handler",
    "a memo",
    "a signal's drop",
    "a task",
    "a widget's task",
    "act",
    "an effect",
    "builder",
    "cursor",
    "draw",
    "drop of a program's task",
    "drop of a state",
    "drop of a widget's task",
    "dropped",
    "edit",
    "extent",
    "given",
    "input",
    "laid_out",
    "meaning",
    "measure",
    "mount",
    "place",
    "renamed",
    "rows' builder",
    "shown",
    "sized",
    "stands",
    "text",
    "unmount",
    "wanted",
    "woken",
];

fn letters(text: &str) -> Piece {
    Piece::Text(text.to_owned())
}

fn person(name: &'static str) -> Piece {
    Piece::Element(Key::from(name))
}

/// The Noto Sans of the tests: read once, as a host that gives the same to each interface.
fn fonts() -> Fonts {
    static NOTO: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uwui/tests/fonts/NotoSans.ttf"
        );
        std::fs::read(path).expect("the test font")
    });
    let mut fonts = Fonts::new();
    fonts.register(NOTO.clone()).expect("a font");
    fonts
}

struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    pieces: Signal<Pieces>,
    at: Instant,
    built: u64,
}

fn wide(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(300.0))
        .height(Dimension::Pixels(80.0))
        .shrink(0.0)
}

fn low(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(100.0))
        .height(Dimension::Pixels(20.0))
        .shrink(0.0)
}

impl App {
    fn new() -> Self {
        let signals = Signals::new(Waker::noop().clone());
        let mut ui = Ui::new(fonts());
        ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| {
            s.direction(FlexDirection::Column)
        });
        let pieces = vec![letters("ab"), person("ada"), letters("cd")];
        let pieces = signals.enter(|| signals::signal(pieces));
        Self {
            ui,
            signals,
            root,
            pieces,
            at: Instant::from_nanos(1_000_000_000),
            built: 0,
        }
    }

    /// The program: a field, unless it goes, and a button.
    fn build(&mut self, field: bool) {
        self.built += 1;
        let (root, built, pieces, ui) = (self.root, self.built, self.pieces, &mut self.ui);
        self.signals.enter(|| {
            ui.build(root, built, |children| {
                step("builder");
                if field {
                    let words = Fused(Mentions::new(pieces, true));
                    children.add("words", Element::behaviour(words).style(wide), |rows| {
                        step("rows' builder");
                        for key in rows.wanted() {
                            let chip = Element::container().style(|s| {
                                s.width(Dimension::Pixels(60.0))
                                    .height(Dimension::Pixels(20.0))
                            });
                            rows.add(key, chip, |chip| {
                                chip.add("note", field::text_field("n"), |_| {});
                            });
                        }
                    });
                }
                children.add("go", button("Go").style(low), |_| {});
            });
        });
    }

    /// What its program gives the graph: a handler, an effect that a memo feeds, a task.
    fn program(&mut self) {
        let go = self.id("go");
        self.signals.enter(|| {
            let count = signals::signal(0);
            let kept = signals::signal(Fuse("a signal's drop"));
            let twice = signals::memo(move || {
                step("a memo");
                count.get() * 2
            });
            signals::effect(move |_| {
                step("an effect");
                let _ = twice.get();
            });
            signals::on_press(go, move |_| {
                kept.with(|_| ());
                count.update(|count| *count += 1);
                step("a handler");
            });
            signals::spawn(async {
                let _fuse = Fuse("drop of a program's task");
                signals::sleep(Duration::from_millis(100)).await;
                step("a task");
                signals::sleep(Duration::from_secs(3600)).await;
            });
        });
    }

    /// A turn of its host, 50 ms later.
    fn turn(&mut self) -> Vec<DisplayItem> {
        self.at = self.at + Duration::from_millis(50);
        self.ui
            .set_frame_shown(MAIN, FrameShown::simulated(self.at));
        self.signals.dispatch(&mut self.ui);
        self.signals.update(&mut self.ui, self.at);
        let ui = &mut self.ui;
        self.signals.enter(|| {
            let (list, _) = ui.frame(MAIN);
            // What a screen reader reads.
            for path in ["main", "main/words", "main/words/ada", "main/go"] {
                if let Some(id) = ui.element_by_path(path) {
                    let _ = ui.meaning_of(id);
                }
            }
            let _ = ui.outputs(MAIN);
            list.items().to_vec()
        })
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{path}"))
            .expect("there")
    }

    fn on(&mut self, run: impl FnOnce(&mut Ui)) {
        let ui = &mut self.ui;
        self.signals.enter(|| run(ui));
        self.turn();
    }

    fn key(&mut self, logical: Pressed, text: Option<&str>) {
        let key = KeyEvent {
            physical: KeyCode::Unidentified,
            logical,
            text: text.map(str::to_owned),
            state: ButtonState::Pressed,
            repeat: false,
        };
        self.on(|ui| {
            ui.key(&key);
        });
    }

    /// A person, an input method, an agent and the program, each in turn.
    fn live(&mut self) -> Vec<DisplayItem> {
        self.build(true);
        self.program();
        self.turn();
        self.build(true);
        self.turn();
        let words = self.id("words");
        self.on(|ui| {
            ui.pointer_moved(20.0, 10.0);
            ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
            ui.pointer_moved(25.0, 10.0);
            ui.pointer_button(MouseButton::Left, ButtonState::Released);
            ui.wheel(ScrollDelta::Lines { x: 0.0, y: -1.0 });
        });
        self.key(Pressed::Character("x".to_owned()), Some("x"));
        self.on(|ui| {
            ui.ime(&Ime::Preedit {
                text: "ka".to_owned(),
                cursor: Some((2, 2)),
            });
            let query = TextQuery {
                before: 5,
                after: 5,
                unit: TextUnit::Utf8,
                composition: true,
            };
            let _ = ui.text_around(MAIN, query);
        });
        self.on(|ui| {
            ui.ime(&Ime::Commit("K".to_owned()));
        });
        self.key(Pressed::Named(NamedKey::ArrowLeft), None);
        // A server numbers one; the person is in it while its program takes it away, then leaves.
        self.on(|ui| {
            ui.rekey(words, &Key::from("ada"), "ada-1");
        });
        let note = self.id("words/ada-1/note");
        self.on(|ui| ui.set_focus(Some(note)));
        self.signals
            .enter(|| self.pieces.set(vec![letters("ef"), person("alan")]));
        self.build(true);
        self.turn();
        self.build(true);
        self.turn();
        self.on(|ui| ui.set_focus(None));
        self.build(true);
        self.turn();
        self.on(|ui| {
            ui.as_origin(AGENT, |ui| ui.set_value(words, "by an agent"));
        });
        self.on(|ui| {
            let _ = ui.as_origin(AGENT, |ui| ui.ask(words, "fail"));
        });
        let go = self.id("go");
        self.on(|ui| {
            ui.act(Action {
                element: Some(go),
                kind: ActionKind::Press,
                origin: Origin::Person,
            });
        });
        self.turn();
        // It goes, half typed.
        self.on(|ui| ui.set_focus(Some(words)));
        self.key(Pressed::Character("y".to_owned()), Some("y"));
        self.build(false);
        self.turn();
        self.build(true);
        self.turn();
        self.build(true);
        self.turn()
    }
}

/// Lives `app` whole, with the panic after `left` calls: gives what it threw, if it did, and how
/// many panicked again as it closed.
fn thrown(left: usize, again: bool) -> (Option<String>, usize) {
    let mut app = App::new();
    THROWN.set(false);
    AGAIN.set(again);
    LEFT.set(Some(left));
    let lived = catch_unwind(AssertUnwindSafe(|| app.live()));
    let thrown = lived
        .err()
        .map(|what| *what.downcast::<String>().expect("a message"));
    let App { ui, signals, .. } = app;
    let closed = catch_unwind(AssertUnwindSafe(|| {
        ui.close() + signals.close().expect("the only one")
    }));
    let closed = closed.expect("closing panics never");
    LEFT.set(None);
    AGAIN.set(false);
    (thrown, closed)
}

#[test]
fn a_panic_at_each_call_closes_its_interface_alone() {
    // What is thrown here is meant: it says nothing.
    let told = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let meant = panic
            .payload_as_str()
            .is_some_and(|what| what.starts_with("thrown"));
        if !meant {
            told(panic);
        }
    }));
    let mut reference = App::new();
    MADE.with_borrow_mut(Vec::clear);
    let shown = reference.live();
    drop(reference);
    let calls = MADE.with_borrow(Clone::clone);
    let named: BTreeSet<&str> = calls.iter().copied().collect();
    assert_eq!(named, BTreeSet::from(CALLS), "each call is tried");
    // Another interface, there before, which its host draws after each.
    let mut beside = App::new();
    let beside_shown = beside.live();
    let mut again = 0;
    for left in 0..calls.len() {
        for each in [false, true] {
            let (what, closed) = thrown(left, each);
            again += closed;
            if let Some(what) = what {
                assert_eq!(what, format!("thrown at {}", calls[left]));
                assert!(each || closed == 0, "{what}: {closed} more");
            } else {
                // What the interface held till its end: its host is told as it closes it.
                assert!(closed > 0, "{} told by none", calls[left]);
            }
        }
        // The other is as it was, and lives on.
        assert_eq!(beside.turn(), beside_shown, "after {}", calls[left]);
        beside.key(Pressed::Character("z".to_owned()), Some("z"));
        beside.key(Pressed::Named(NamedKey::Backspace), None);
        // One made since, with the same fonts, draws the same picture.
        if left % 7 == 0 {
            assert_eq!(App::new().live(), shown, "after {}", calls[left]);
        }
    }
    assert!(
        again > calls.len(),
        "states panicked again as they went: {again}"
    );
    println!("{} calls, {again} panics as they closed", calls.len());
}

/// The graph that an interface's panic went through serves the program that caught it.
#[test]
fn a_graph_is_whole_after_a_panic() {
    let signals = Signals::new(Waker::noop().clone());
    let mut ui = Ui::new(fonts());
    let caught = |run: &mut dyn FnMut()| {
        LEFT.set(None);
        catch_unwind(AssertUnwindSafe(|| signals.enter(run))).expect_err("it panics");
    };
    caught(&mut || signals.caused_by(AGENT, || std::panic::panic_any("meant")));
    assert_eq!(signals.enter(signals::cause), Origin::Program);
    let scope = signals.enter(signals::Scope::new);
    caught(&mut || scope.run(|| std::panic::panic_any("meant")));
    let after = signals.enter(|| signals::signal(1));
    signals.enter(|| scope.dispose());
    assert_eq!(signals.enter(|| after.try_get()), Some(1), "no scope's");
    signals.enter(|| signals::effect(|_| std::panic::panic_any("meant")));
    let run = catch_unwind(AssertUnwindSafe(|| signals.update(&mut ui, Instant::ZERO)));
    run.expect_err("it panics");
    signals.take_runs();
    signals.enter(|| after.set(after.get() + 1));
    signals.update(&mut ui, Instant::ZERO);
    assert_eq!(signals.take_runs(), 0, "what was read since is no effect's");
}

#[test]
fn every_move_of_a_box_that_takes_a_press_is_told() {
    let mut ui = Ui::new(fonts());
    ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
    let root = ui.add_root("main", RootSettings::on(MAIN), |s| {
        s.direction(FlexDirection::Column)
    });
    let mut built = 0;
    let mut build = |ui: &mut Ui, above: f32, second: bool, words: &str| {
        built += 1;
        ui.build(root, built, |children| {
            let gap =
                Element::container().style(|s| s.height(Dimension::Pixels(above)).shrink(0.0));
            children.add("gap", gap, |_| {});
            children.add(
                "scroll",
                Element::scroll().style(|s| wide(s).direction(FlexDirection::Column)),
                |rows| {
                    rows.add("allow", button("Allow").style(low), |_| {});
                    let tall = Element::label(words.to_owned())
                        .style(|s| s.height(Dimension::Pixels(200.0)).shrink(0.0));
                    rows.add("tall", tall, |_| {});
                },
            );
            if second {
                children.add("deny", button("Deny").style(low), |_| {});
            }
        });
    };
    let shown = |ui: &mut Ui| {
        let _ = ui.frame(MAIN);
        ui.boxes_shown(MAIN)
    };
    build(&mut ui, 10.0, false, "a");
    let mut last = shown(&mut ui);
    assert_eq!(shown(&mut ui), last, "nothing moved");
    // What only draws tells nothing.
    build(&mut ui, 10.0, false, "b");
    assert_eq!(shown(&mut ui), last, "other words beside");
    let mut moved = |ui: &mut Ui, how: &str| {
        let now = shown(ui);
        assert_ne!(now, last, "{how}");
        last = now;
        assert_eq!(shown(ui), last, "{how}, once");
    };
    build(&mut ui, 11.0, false, "b");
    moved(&mut ui, "pushed by a pixel");
    build(&mut ui, 11.0, true, "b");
    moved(&mut ui, "another comes");
    let scroll = ui.element_by_path("main/scroll").expect("there");
    let allow = ui.element_by_path("main/scroll/allow").expect("there");
    ui.scroll_to(scroll, [0.0, 5.0]);
    moved(&mut ui, "scrolled");
    let turned = Group {
        turn: 0.1,
        ..Group::default()
    };
    ui.set_group(allow, Some(turned));
    moved(&mut ui, "turned");
    let turned = Group {
        turn: 0.1001,
        ..Group::default()
    };
    ui.set_group(allow, Some(turned));
    moved(&mut ui, "turned a little more");
    let mut state = ui.state(allow).expect("there");
    state.disabled = true;
    ui.set_state(allow, state);
    moved(&mut ui, "disabled");
    let over = ui.add_root("over", RootSettings::on(MAIN), |s| {
        s.direction(FlexDirection::Column)
    });
    moved(&mut ui, "a root over it");
    ui.remove(over);
    moved(&mut ui, "uncovered");
    build(&mut ui, 11.0, false, "b");
    moved(&mut ui, "one goes");
}

/// ADR-0405, its first rule, which no test of the prototype tries.
#[test]
fn review_a_signal_whose_scope_is_gone() {
    let graph = Signals::new(Waker::noop().clone());
    let scope = graph.enter(signals::Scope::new);
    let gone = graph.enter(|| scope.run(|| signals::signal(1)));
    graph.enter(|| scope.dispose());
    assert_eq!(graph.enter(|| gone.try_get()), None);
    graph.enter(|| gone.set(2));
    assert_eq!(graph.enter(|| gone.try_get()), None);
    let read = catch_unwind(AssertUnwindSafe(|| graph.enter(|| gone.get())));
    let what = read.expect_err("it panics");
    let what = what.downcast_ref::<String>().expect("a message");
    println!("{what}");
    assert_eq!(
        what.matches("failures.rs:").count(),
        2,
        "where made, where read"
    );
}

/// ADR-0405: "A box that another covers or uncovers is not told as moved."
#[test]
fn review_what_covers_a_box_that_takes_a_press() {
    use slime_color::LinearColor;
    use uwui::tree::Opens;
    let mut ui = Ui::new(fonts());
    ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
    let root = ui.add_root("main", RootSettings::on(MAIN), |s| {
        s.direction(FlexDirection::Column)
    });
    let mut built = 0;
    let mut shown = |drawn_over: bool, layer: bool| {
        built += 1;
        ui.build(root, built, |children| {
            children.add("allow", button("Allow").style(low), |_| {});
            let cover = Element::container()
                .style(|s| {
                    s.width(Dimension::Pixels(200.0))
                        .height(Dimension::Pixels(60.0))
                        .shrink(0.0)
                        .background(LinearColor::WHITE)
                })
                .group(Group {
                    shift: [0.0, if drawn_over { -60.0 } else { 0.0 }],
                    ..Group::default()
                });
            children.add("cover", cover, |_| {});
            if layer {
                children.layer("sheet", Opens::top(0.0), |sheet| {
                    let note = Element::label("over it").style(|s| {
                        s.width(Dimension::Pixels(400.0))
                            .height(Dimension::Pixels(200.0))
                    });
                    sheet.add("note", note, |_| {});
                });
            }
        });
        for _ in 0..3 {
            let _ = ui.frame(MAIN);
        }
        ui.boxes_shown(MAIN)
    };
    let alone = shown(false, false);
    assert_eq!(shown(false, false), alone);
    let drawn = shown(true, false);
    let layered = shown(true, true);
    let uncovered = shown(true, false);
    println!(
        "alone {alone}, drawn over {drawn}, a layer over {layered}, the layer gone {uncovered}"
    );
    assert_eq!(drawn, alone, "what only draws over it tells nothing");
    assert_ne!(layered, drawn, "a layer over it is told");
    assert_ne!(uncovered, layered, "and as it goes");
}

/// ADR-0404: "one item for each box and image, one for each glyph".
#[test]
fn review_a_box_with_a_shadow_sends_two_items() {
    use slime_color::LinearColor;
    use uwui::style::Shadow;
    let mut ui = Ui::new(fonts());
    ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
    let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
    let mut sent = |shadow: Option<Shadow>, revision: u64| {
        ui.build(root, revision, |children| {
            let card = Element::container().style(|s| {
                s.width(Dimension::Pixels(100.0))
                    .height(Dimension::Pixels(60.0))
                    .background(LinearColor::WHITE)
                    .shadow(shadow)
            });
            children.add("card", card, |_| {});
        });
        ui.frame(MAIN).0.items().len()
    };
    let shadow = Shadow {
        color: LinearColor::BLACK,
        offset: [0.0, 4.0],
        blur: 8.0,
        spread: 0.0,
    };
    let items = [sent(None, 1), sent(Some(shadow), 2)];
    println!(
        "one box: {} item; the same with a shadow: {}",
        items[0], items[1]
    );
    assert_eq!(items, [1, 2]);
}
