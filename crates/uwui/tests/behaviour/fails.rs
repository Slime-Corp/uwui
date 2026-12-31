//! What panics: each call of a widget and of its program in turn, and each thing that they hold as it goes.
//! The host catches it, lets that interface alone go, and goes on.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use uwui::action::{Action, ActionKind, Origin};
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx, Lent,
    MeaningCx, MeasureCx, Measured, MountCx, Refused, Room,
};
use uwui::color::Color;
use uwui::host::Person;
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui::signals::{Memo, Signal, effect};
use uwui::tasks;
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Children, Element, Role, Ui};

use super::{AGENT, App, MAIN};

thread_local! {
    /// How many calls are made before the one that panics; none for never.
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
    /// Whether each thing held panics again as it goes, once a call has.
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

/// What a widget or its program holds, whose drop is a call as any other.
#[derive(Debug)]
struct Fuse(&'static str);

impl Drop for Fuse {
    fn drop(&mut self) {
        // What a task holds itself goes as its own poll unwinds, and a closure as the call that is handed it
        // does: nothing contains a second panic there.
        let on_its_way = self.0.contains("task") || self.0.contains("handler");
        let unwinds = on_its_way && std::thread::panicking();
        if AGAIN.get() && THROWN.get() && !unwinds {
            panic!("thrown again at {}", self.0);
        }
        step(self.0);
    }
}

/// A widget each of whose calls may panic.
#[derive(Clone, Debug)]
struct Fused {
    text: String,
    _fuse: Rc<Fuse>,
}

impl PartialEq for Fused {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Fused {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            _fuse: Rc::new(Fuse("drop of a description")),
        }
    }
}

struct Held {
    count: u32,
    _fuse: Fuse,
}

static FUSED: KindSpec = KindSpec::new("tried.fused").press().sets_value();

impl Behaviour for Fused {
    type State = Held;
    const KIND: &'static KindSpec = &FUSED;

    fn mount(&self, _: &mut MountCx<'_>) -> Held {
        // What it makes is its element's, which a panic of its own lets go too.
        tasks::spawn(async {
            let _fuse = Fuse("drop of a widget's task");
            step("a widget's task");
            tasks::sleep(Duration::from_secs(3600)).await;
        });
        step("mount");
        Held {
            count: 0,
            _fuse: Fuse("drop of a state"),
        }
    }

    fn given(&self, state: &mut Lent<'_, Held>, _: &mut GivenCx<'_>) {
        state.count += 1;
        step("given");
    }

    fn measure(&self, _: &Held, _: Room, _: &mut MeasureCx<'_>) -> Measured {
        step("measure");
        Measured::new([60.0, 20.0])
    }

    fn laid_out(&self, state: &mut Lent<'_, Held>, cx: &mut LaidCx<'_>) {
        if cx.size()[0] > 0.0 && state.count == 0 {
            state.count = 1;
        }
        step("laid_out");
    }

    fn draw(&self, state: &Held, cx: &mut DrawCx<'_>) {
        let mut mark = cx.content();
        mark.width = (4 * state.count) as f32;
        cx.fill(mark, 0.0, Color::WHITE);
        step("draw");
    }

    fn meaning(&self, state: &Held, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Button);
        cx.name(&self.text);
        cx.value(state.count.to_string());
        step("meaning");
    }

    fn input(&self, state: &mut Lent<'_, Held>, _: &Event<'_>, _: &mut InputCx<'_>) -> Handled {
        state.count += 1;
        step("input");
        Handled::No
    }

    fn act(
        &self,
        state: &mut Lent<'_, Held>,
        _: &Act<'_>,
        _: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        state.count += 1;
        step("act");
        // The program takes that one's press.
        if self.text == "Go" {
            Err(Refused::Unknown)
        } else {
            Ok(())
        }
    }

    fn unmount(&self, _: &mut Lent<'_, Held>, _: &mut ActCx<'_>) {
        step("unmount");
    }
}

/// Every call of the contract, and what a program gives.
const CALLS: [&str; 24] = [
    "a handler",
    "a live builder",
    "a memo",
    "a name",
    "a task",
    "a view",
    "a widget's task",
    "act",
    "an effect",
    "draw",
    "drop of a description",
    "drop of a handler",
    "drop of a kept value",
    "drop of a program's task",
    "drop of a signal",
    "drop of a state",
    "drop of a widget's task",
    "given",
    "input",
    "laid_out",
    "meaning",
    "measure",
    "mount",
    "unmount",
];

/// A program of one window, which its host drives.
struct Program {
    app: App,
    shown: Signal<bool>,
    text: Signal<u32>,
    at: Instant,
}

impl Program {
    fn new() -> Self {
        let app = App::empty();
        let (shown, text) = (app.ui).in_scope(|| (Signal::new(true), Signal::new(0)));
        Self {
            app,
            shown,
            text,
            at: Instant::from_nanos(1_000_000_000),
        }
    }

    /// Its view: a widget that a builder gives, unless it goes, and one that is given once, whose name
    /// follows a memo.
    fn view(&mut self) {
        let (shown, text) = (self.shown, self.text);
        self.app
            .ui
            .view(self.app.root, |children: &mut Children<'_>| {
                step("a view");
                let kept = Signal::new(Fuse("drop of a signal"));
                let twice = Memo::new(move || {
                    step("a memo");
                    text.get() * 2
                });
                effect(move |_| {
                    step("an effect");
                    kept.with(|_| ());
                    let _ = twice.get();
                });
                tasks::spawn(async {
                    let _fuse = Fuse("drop of a program's task");
                    tasks::sleep(Duration::from_millis(100)).await;
                    step("a task");
                    tasks::sleep(Duration::from_secs(3600)).await;
                });
                children.live("rows", Element::container(), move |rows| {
                    step("a live builder");
                    let given = text.get();
                    if shown.get() {
                        let widget =
                            Element::behaviour(Fused::new(&given.to_string()), |values| values);
                        rows.add("fused", widget, |fused| {
                            let inner = Element::behaviour(Fused::new("Inner"), |values| values);
                            fused.add("inner", inner, |_| {});
                        });
                    }
                });
                let pressed = Fuse("drop of a handler");
                let go = Element::behaviour(Fused::new("Go"), |values| values)
                    .named(move || {
                        step("a name");
                        format!("Go {}", twice.get())
                    })
                    .on_press(move |_| {
                        let _ = &pressed;
                        text.update(|text| *text += 1);
                        step("a handler");
                    });
                children.add("go", go, |go| {
                    go.once("kept", || Rc::new(Fuse("drop of a kept value")));
                });
            });
    }

    /// A turn of its host, 50 ms later; gives what it shows.
    fn turn(&mut self) -> String {
        self.at += Duration::from_millis(50);
        let ui = &mut self.app.ui;
        ui.set_now(self.at);
        ui.set_frame_shown(MAIN, FrameShown::simulated(self.at));
        let _ = ui.take_actions();
        let shown = {
            let (list, _) = ui.frame(MAIN);
            format!("{:?}", list.items().collect::<Vec<_>>())
        };
        // What a screen reader reads.
        for path in ["main", "main/rows/fused", "main/go"] {
            if let Some(id) = ui.element_by_path(path) {
                let _ = ui.meaning_of(id);
            }
        }
        shown
    }

    fn on(&mut self, run: impl FnOnce(&mut Ui)) {
        run(&mut self.app.ui);
        self.turn();
    }

    fn key(&mut self, named: NamedKey) {
        let key = KeyEvent::new(
            KeyCode::Unidentified,
            Key::Named(named),
            ButtonState::Pressed,
        );
        self.on(|ui| {
            ui.key(&key);
        });
    }

    /// A person, an agent and the program, each in turn.
    fn live(&mut self) -> String {
        self.view();
        self.turn();
        let widget = self.app.id("rows/fused");
        let at = self.app.ui.rect(widget).expect("laid out");
        self.on(|ui| {
            ui.pointer_moved(at.x + 2.0, at.y + 2.0);
            ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
            ui.pointer_moved(at.x + 9.0, at.y + 2.0);
            ui.pointer_button(MouseButton::Left, ButtonState::Released);
        });
        self.on(|ui| ui.set_focus(Some(widget)));
        self.key(NamedKey::ArrowLeft);
        self.key(NamedKey::Enter);
        self.on(|ui| {
            ui.as_origin(AGENT, |ui| ui.set_value(widget, "by an agent"));
        });
        let go = self.app.id("go");
        for origin in [Origin::Person, AGENT] {
            self.on(|ui| {
                ui.act(Action::new(Some(go), ActionKind::Press, origin));
            });
        }
        // It goes as it is held, and comes back.
        let shown = self.shown;
        self.on(|ui| {
            ui.pointer_moved(at.x + 2.0, at.y + 2.0);
            ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
        });
        self.on(|_| shown.set(false));
        self.on(|_| shown.set(true));
        // Another view takes the place of the first.
        self.view();
        self.turn();
        self.turn()
    }
}

/// Has what is thrown here say nothing: it is meant. One hook, however many tests ask.
fn hush() {
    static HUSHED: std::sync::Once = std::sync::Once::new();
    HUSHED.call_once(|| {
        let told = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            let meant = panic
                .payload_as_str()
                .is_some_and(|what| what.starts_with("thrown"));
            if !meant {
                told(panic);
            }
        }));
    });
}

/// Arms the panic after `left` calls, with those `again` as things go.
fn arm(left: usize, again: bool) {
    THROWN.set(false);
    AGAIN.set(again);
    LEFT.set(Some(left));
}

fn disarm() {
    LEFT.set(None);
    AGAIN.set(false);
    THROWN.set(false);
}

/// Lives a program whole, with the panic after `left` calls: gives what it threw, if it did, and how many
/// panicked again as it closed.
fn thrown(left: usize, again: bool) -> (Option<String>, usize) {
    let mut program = Program::new();
    arm(left, again);
    let lived = catch_unwind(AssertUnwindSafe(|| program.live()));
    let thrown = lived
        .err()
        .map(|what| *what.downcast::<String>().expect("a message"));
    let Program { app, .. } = program;
    let closed = catch_unwind(AssertUnwindSafe(|| app.ui.close()));
    disarm();
    (thrown, closed.expect("closing panics never"))
}

#[test]
fn a_panic_at_each_call_closes_its_interface_alone() {
    hush();
    let mut reference = Program::new();
    MADE.take();
    let shown = reference.live();
    drop(reference);
    let calls = MADE.take();
    let named: BTreeSet<&str> = calls.iter().copied().collect();
    assert_eq!(named, BTreeSet::from(CALLS), "each call is tried");
    // Another interface, there before, which its host draws after each.
    let mut beside = Program::new();
    let beside_shown = beside.live();
    let mut more = 0;
    for (left, &call) in calls.iter().enumerate() {
        for again in [false, true] {
            let (what, closed) = thrown(left, again);
            more += closed;
            if let Some(what) = what {
                assert_eq!(what, format!("thrown at {}", call));
                assert!(again || closed == 0, "{what}: {closed} more");
            } else {
                // What the interface held till its end: its host is told as it closes it.
                assert!(closed > 0, "{} told by none", call);
            }
        }
        // The other is as it was, and lives on.
        assert_eq!(beside.turn(), beside_shown, "after {}", call);
        // One made since draws the same picture.
        if left % 7 == 0 {
            assert_eq!(Program::new().live(), shown, "after {}", call);
        }
    }
    assert!(
        more > calls.len(),
        "things panicked again as they went: {more}"
    );
}

/// A program that catches nothing: its interface goes as the panic unwinds, and what panics then in it does
/// not end the process.
#[test]
fn an_interface_dropped_by_a_panic_contains_those_of_what_it_holds() {
    hush();
    let ended = catch_unwind(|| {
        let mut program = Program::new();
        program.live();
        arm(0, true);
        step("the program's own");
    });
    disarm();
    let what = ended.expect_err("it panics");
    assert_eq!(
        what.downcast_ref::<String>().expect("a message"),
        "thrown at the program's own"
    );
}

/// Several things of one element panic as it is removed: each goes, and the first panic alone goes on.
#[test]
fn what_an_element_removed_held_goes_whole_though_it_panics() {
    hush();
    let mut program = Program::new();
    program.live();
    MADE.take();
    // The state is the first to go.
    THROWN.set(true);
    AGAIN.set(true);
    let shown = program.shown;
    let gone = catch_unwind(AssertUnwindSafe(|| program.on(|_| shown.set(false))));
    disarm();
    let what = gone.expect_err("it panics");
    let what = what.downcast_ref::<String>().expect("a message").clone();
    assert!(what.starts_with("thrown again at drop of a"), "{what}");
    assert!(program.app.ui.element_by_path("main/rows/fused").is_none());
    assert_eq!(program.app.ui.close(), 0, "all of it went");
}
