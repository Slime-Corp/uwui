//! A kit of tests for who writes a widget: that it keeps an agent out of what is the person's, by each
//! [way](Way) that an act reaches it, and that its interface goes whole whichever of its calls panics.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::time::Duration;

use uwui::action::{Action, Origin};
use uwui::behaviour::trial::{self, Thrown};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::input::{ButtonState, MouseButton};
use uwui::style::{Dimension, FlexDirection};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, ElementId, PERSON_ROOT_DELAY, RootSettings, Ui, ValueRange};

use crate::BEFORE_A_PRESS;

#[cfg(test)]
mod tests;
mod ways;

use ways::AGENT;
pub use ways::Way;

/// What a guarded element is given that asks the person something.
const ANSWER: u64 = 1;

/// Tries a widget, whoever wrote it, by each [way](Way) that an act reaches it, by the person and by an agent,
/// on interfaces of its own.
///
/// ```
/// use uwui::display::ImageKey;
/// use uwui::style::Dimension;
/// use uwui::text::Fonts;
/// use uwui::tree::{Element, Ui};
/// use uwui_testing::Kit;
///
/// // A widget of the program's, the size that it has there.
/// let widget = || {
///     Element::surface(ImageKey(7)).style(|s| {
///         s.width(Dimension::Pixels(80.0))
///             .height(Dimension::Pixels(40.0))
///     })
/// };
/// Kit::new(|| Ui::new(Fonts::new()), widget).run();
/// ```
pub struct Kit<'a> {
    interface: Box<dyn Fn() -> Ui + 'a>,
    widget: Box<dyn Fn() -> Element + 'a>,
    value: String,
}

/// What one [way](Way) made a widget tell its program, once it had stood long enough.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Tried {
    /// The way.
    pub way: Way,
    /// The actions that the program was given, in order; none where the widget makes nothing of that way.
    pub told: Vec<Action>,
}

impl fmt::Debug for Kit<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kit").field("value", &self.value).finish()
    }
}

impl<'a> Kit<'a> {
    /// The kit for what `widget` makes, given each time to a new `interface`: one without roots, with the fonts,
    /// the kinds and the look that the widget needs. The widget has a size there, for the pointer to press it.
    /// It is made in the scope of that interface ([`Ui::in_scope`]), several times over: it may make signals.
    pub fn new(interface: impl Fn() -> Ui + 'a, widget: impl Fn() -> Element + 'a) -> Self {
        Self {
            interface: Box::new(interface),
            widget: Box::new(widget),
            value: "1".to_owned(),
        }
    }

    /// Has `value` be the one that a screen reader and an agent give the widget; `1` otherwise.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Tries the widget, and gives what each way made it tell, for a test to say what is expected of it.
    ///
    /// By each way, alone on an interface:
    ///
    /// - What an agent does is told as that agent's, what the person does as theirs, and an agent takes the
    ///   focus only by asking it.
    /// - [Guarded](Element::guarded), the widget takes nothing of an agent's; nor of the person's for
    ///   [half a second](PERSON_ROOT_DELAY), then all of it. What they type in a field meanwhile stays there,
    ///   told once it may be.
    /// - Disabled, it takes nothing of anybody's.
    /// - Removed, disabled, guarded or covered by a dialog as the person holds it, by the program or by an agent,
    ///   what it tells is still the person's.
    ///
    /// Then each of its calls panics in turn, and [`Ui::close`] lets its interface go with no other panic.
    ///
    /// It hears what the widget tells by its context alone. One that calls a closure of the program's itself, as
    /// it goes or as it is laid out, does so unseen: a widget tells what it does by
    /// [`changed`](uwui::behaviour::InputCx::changed) and what is beside it there.
    ///
    /// # Panics
    ///
    /// Where one of these does not hold, each told with what to do; where the widget has no size; where
    /// something is wrong that no call told ([`Ui::problems`]); and where a call of the widget's panics itself.
    #[track_caller]
    pub fn run(&self) -> Vec<Tried> {
        let mut faults = Vec::new();
        let tried: Vec<Tried> = Way::ALL.map(|way| self.free(way, &mut faults)).into();
        for each in &tried {
            self.guarded(each, |element| element.guarded(ANSWER), &mut faults);
            self.disabled(each.way, Stage::disable, &mut faults);
        }
        for by in [Origin::Program, AGENT] {
            for (how, take) in TAKES {
                self.taken_away(by, (how, take), &mut faults);
            }
        }
        self.panics(&mut faults);
        assert!(
            faults.is_empty(),
            "the widget does not keep what every widget keeps:\n{}",
            faults.join("\n")
        );
        tried
    }

    /// Nothing holds it back.
    #[track_caller]
    fn free(&self, way: Way, faults: &mut Vec<String>) -> Tried {
        let mut stage = Stage::new(self, |element| element);
        stage.wait(BEFORE_A_PRESS);
        let told = stage.act(way, &self.value);
        let by = if way.is_agents() {
            AGENT
        } else {
            Origin::Person
        };
        if let Some(other) = told.iter().find(|action| action.origin != by) {
            faults.push(fault(
                &format!(
                    "{way:?} is told as the act of {:?}, not of {by:?}",
                    other.origin
                ),
                "tell what an act changes in that very call, by its context",
            ));
        }
        if way.is_agents() && stage.ui.focus() != Some(stage.beside) && way != Way::AgentAccept {
            faults.push(fault(
                &format!("{way:?} takes the focus from where the person had it"),
                INTERFACES,
            ));
        }
        stage.check(way, faults);
        Tried { way, told }
    }

    /// `guard` has it ask the person something.
    #[track_caller]
    fn guarded(&self, free: &Tried, guard: Written, faults: &mut Vec<String>) {
        let way = free.way;
        // As soon as it shows, nobody's act counts; long after, the person's alone.
        for (waited, when) in [
            (PERSON_ROOT_DELAY / 5, "as it shows"),
            (BEFORE_A_PRESS, "later"),
        ] {
            let start = || {
                let mut stage = Stage::new(self, guard);
                stage.wait(waited);
                stage
            };
            let mut stage = start();
            // What they type in a field stays there, and is told once the field takes actions.
            let types = matches!(way, Way::Letter | Way::Space | Way::Enter) && stage.is_field();
            let (told, shown) = self.does(&mut stage, way, start);
            let may = waited >= PERSON_ROOT_DELAY && !way.is_agents();
            if !may && (!told.is_empty() || (shown && !types)) {
                faults.push(fault(
                    &format!("guarded, it takes {way:?} {when}: it tells {told:?}"),
                    INTERFACES,
                ));
            }
            if may && kinds(&told) != kinds(&free.told) {
                let free = &free.told;
                faults.push(fault(
                    &format!(
                        "guarded, {way:?} tells {told:?} {when}, and {free:?} where it is not"
                    ),
                    INTERFACES,
                ));
            }
            if way.is_agents() && stage.ui.focus() != Some(stage.beside) {
                faults.push(fault(
                    &format!("guarded, {way:?} takes the focus from where the person had it"),
                    INTERFACES,
                ));
            }
        }
    }

    /// `disable` has it take nothing.
    #[track_caller]
    fn disabled(&self, way: Way, disable: fn(&mut Stage, Origin), faults: &mut Vec<String>) {
        let start = || {
            let mut stage = Stage::new(self, |element| element);
            stage.wait(BEFORE_A_PRESS);
            disable(&mut stage, Origin::Program);
            stage
        };
        let (told, shown) = self.does(&mut start(), way, start);
        if !told.is_empty() || shown {
            faults.push(fault(
                &format!("disabled, it takes {way:?}: it tells {told:?}"),
                INTERFACES,
            ));
        }
    }

    /// What `way` makes the widget tell on `stage`, and whether it makes it show something else. `start` makes
    /// another stage like it, where nobody acts: a widget that moves by itself does as much there.
    #[track_caller]
    fn does(&self, stage: &mut Stage, way: Way, start: impl Fn() -> Stage) -> (Vec<Action>, bool) {
        let before = stage.says();
        let mut told = stage.act(way, &self.value);
        let shown = stage.says();
        if told.is_empty() && shown == before {
            return (told, false);
        }
        let mut alone = start();
        alone.frame();
        for by_itself in alone.told() {
            let same = |action: &Action| {
                action.origin == by_itself.origin && action.kind == by_itself.kind
            };
            if let Some(at) = told.iter().position(same) {
                told.remove(at);
            }
        }
        (told, shown != before && shown != alone.says())
    }

    /// The person holds it, by the pointer and by the focus, as `by` has `take` take it away.
    #[track_caller]
    fn taken_away(&self, by: Origin, (how, take): Takes, faults: &mut Vec<String>) {
        let mut stage = Stage::new(self, |element| element);
        stage.wait(BEFORE_A_PRESS);
        stage.hold();
        take(&mut stage, self, by);
        let told = stage.told();
        if let Some(other) = told.iter().find(|action| action.origin != Origin::Person) {
            faults.push(fault(
                &format!(
                    "{how} by {by:?} as the person holds it, it tells {other:?}, which was the person's"
                ),
                INTERFACES,
            ));
        }
    }

    /// Each of its calls panics in turn.
    #[track_caller]
    fn panics(&self, faults: &mut Vec<String>) {
        let calls = trial::calls(None, || self.live());
        let names: BTreeSet<&str> = calls.iter().copied().collect();
        for name in names {
            let first = calls.iter().position(|call| *call == name);
            let last = calls.iter().rposition(|call| *call == name);
            for at in BTreeSet::from([first, last]).into_iter().flatten() {
                let mut again = 0;
                trial::calls(Some(at), || {
                    let mut stage = None;
                    let lived = catch_unwind(AssertUnwindSafe(|| {
                        // Kept before it shows anything: the widget may panic as it is made.
                        let stage = stage.insert(Stage::empty(self, |element| element));
                        stage.show(self);
                        self.lived(stage);
                    }));
                    if let Err(thrown) = lived
                        && !thrown.is::<Thrown>()
                    {
                        resume_unwind(thrown);
                    }
                    again = stage.map_or(0, |stage| stage.ui.close());
                });
                if again > 0 {
                    faults.push(fault(
                        &format!(
                            "after a panic in `{name}`, {again} of the things that it holds panic too as its \
                             interface goes"
                        ),
                        "have what its state and its description hold never panic as it is dropped: read a \
                         signal by `try_get` there, and send nothing that must arrive",
                    ));
                }
            }
        }
    }

    /// The life of a widget: each way in turn, given again between, then gone.
    fn live(&self) {
        self.lived(&mut Stage::new(self, |element| element));
    }

    fn lived(&self, stage: &mut Stage) {
        for way in Way::ALL {
            stage.wait(BEFORE_A_PRESS);
            stage.act(way, &self.value);
            let widget = stage.make(self);
            stage.give(Origin::Program, Some(widget));
        }
        stage.hold();
        stage.remove(Origin::Program);
    }
}

/// What the kit asks of the widget's element.
type Written = fn(Element) -> Element;

/// How the widget is taken from the person who holds it, and what does it because of somebody.
type Takes = (&'static str, fn(&mut Stage, &Kit<'_>, Origin));

const TAKES: [Takes; 4] = [
    ("removed", |stage, _, by| stage.remove(by)),
    ("disabled", |stage, _, by| stage.disable(by)),
    ("guarded", |stage, kit, by| stage.guard(kit, by)),
    ("covered", |stage, _, by| stage.cover(by)),
];

/// What to do of a fault that no widget can bring.
const INTERFACES: &str = "the interface keeps this, whatever the widget: tell it to uwui's repository, with the \
                          widget";

/// One fault, in the form of every error of uwui's.
fn fault(message: &str, fix: &str) -> String {
    format!("{message}\n  fix: {fix}")
}

/// What `told` tells, whoever did it.
fn kinds(told: &[Action]) -> Vec<String> {
    told.iter()
        .map(|action| format!("{:?}", action.kind))
        .collect()
}

/// An interface of one window that holds the widget and, before it, a button that holds the person's focus.
struct Stage {
    ui: Ui,
    root: ElementId,
    beside: ElementId,
    widget: ElementId,
    /// The actions that the widget told, which a handler took.
    heard: Rc<RefCell<Vec<Action>>>,
    written: Written,
    built: u64,
    now: Instant,
}

impl Stage {
    #[track_caller]
    fn new(kit: &Kit<'_>, written: Written) -> Self {
        let mut stage = Self::empty(kit, written);
        stage.show(kit);
        stage
    }

    /// One that shows nothing yet.
    fn empty(kit: &Kit<'_>, written: Written) -> Self {
        let mut ui = (kit.interface)();
        ui.check_behaviours(true);
        let size = TargetSize::new([400, 300], 1.0).expect("a size above zero");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        });
        Self {
            ui,
            root,
            beside: root,
            widget: root,
            heard: Rc::default(),
            written,
            built: 0,
            now: Instant::from_nanos(1_000_000_000),
        }
    }

    /// The program gives the widget; the person is at the button before it.
    fn show(&mut self, kit: &Kit<'_>) {
        let widget = self.make(kit);
        self.give(Origin::Program, Some(widget));
        let beside = self.beside;
        self.ui
            .as_origin(Origin::Person, |ui| ui.set_focus(Some(beside)));
        self.frame();
    }

    fn make(&self, kit: &Kit<'_>) -> Element {
        self.ui.in_scope(|| (kit.widget)())
    }

    /// The program gives the widget, or none, because of `by`.
    fn give(&mut self, by: Origin, widget: Option<Element>) {
        self.built += 1;
        let heard = Rc::clone(&self.heard);
        let widget = widget.map(|widget| {
            (self.written)(widget)
                .on_action(move |_, action| heard.borrow_mut().push(action.clone()))
        });
        let (root, built) = (self.root, self.built);
        let mut given = (self.beside, self.widget);
        // It writes no text, whose font the interface may lack.
        let beside = Element::button("").style(|s| {
            s.width(Dimension::Pixels(40.0))
                .height(Dimension::Pixels(20.0))
                .shrink(0.0)
        });
        self.ui.as_origin(by, |ui| {
            ui.build(root, built, |children| {
                given.0 = children.add("beside", beside, |_| {});
                if let Some(widget) = widget {
                    given.1 = children.add("widget", widget, |_| {});
                }
            });
        });
        (self.beside, self.widget) = given;
        self.frame();
    }

    fn remove(&mut self, by: Origin) {
        self.give(by, None);
    }

    fn disable(&mut self, by: Origin) {
        let widget = self.widget;
        self.ui.as_origin(by, |ui| {
            let state = ui.state(widget).expect("the widget is there");
            ui.set_state(widget, state.disabled(true));
        });
        self.frame();
    }

    /// It begins to ask the person something.
    fn guard(&mut self, kit: &Kit<'_>, by: Origin) {
        let widget = self.make(kit);
        self.give(by, Some(widget.guarded(ANSWER)));
    }

    /// A dialog comes over it.
    fn cover(&mut self, by: Origin) {
        self.ui.as_origin(by, |ui| {
            let dialog = RootSettings::on(TargetId::MAIN).modal();
            ui.add_root("dialog", dialog, |s| s);
        });
        self.frame();
    }

    /// The person gives it the focus, presses it and moves, without letting go.
    fn hold(&mut self) {
        let [x, y] = self.middle();
        let widget = self.widget;
        self.ui
            .as_origin(Origin::Person, |ui| ui.set_focus(Some(widget)));
        self.ui.pointer_moved(x, y);
        self.ui
            .pointer_button(MouseButton::Left, ButtonState::Pressed);
        self.ui.pointer_moved(x + 9.0, y);
        self.frame();
        // What it told until then is the person's, held or not.
    }

    /// Somebody acts on the widget by `way`; gives what it told.
    #[track_caller]
    fn act(&mut self, way: Way, value: &str) -> Vec<Action> {
        let on = (self.widget, self.middle());
        way.act(&mut self.ui, on, value, self.beside, self.now);
        self.frame();
        self.told()
    }

    /// What the widget told since last asked.
    fn told(&mut self) -> Vec<Action> {
        self.ui.settle();
        let widget = self.widget;
        let mut told = self.heard.take();
        // An action that its element runs is the program's, which no handler takes.
        let left = self.ui.take_actions().into_iter();
        told.extend(left.filter(|action| action.element == Some(widget)));
        told
    }

    /// What it says of itself to who does not see it, but what the pointer and the focus change.
    fn says(&self) -> Option<(String, Option<String>, Option<ValueRange>, bool)> {
        let meaning = self.ui.meaning_of(self.widget)?;
        let checked = meaning.state.checked;
        Some((meaning.name, meaning.value, meaning.range, checked))
    }

    /// Whether the person types a text in it.
    fn is_field(&self) -> bool {
        self.ui.field_text(self.widget).is_some()
    }

    /// The middle of the widget.
    #[track_caller]
    fn middle(&self) -> [f32; 2] {
        let rect = self.ui.rect(self.widget).unwrap_or_default();
        if rect.width < 1.0 || rect.height < 1.0 {
            crate::fail(
                "the widget has no size: no pointer presses it".to_owned(),
                "give its element a width and a height by `style`, or its interface the look that does",
            );
        }
        [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0]
    }

    /// Checks that nothing is wrong that no call told.
    fn check(&self, way: Way, faults: &mut Vec<String>) {
        for problem in self.ui.problems() {
            let problem = problem.to_string();
            if !faults.iter().any(|fault| fault.ends_with(&problem)) {
                faults.push(format!("after {way:?}, {problem}"));
            }
        }
    }

    fn frame(&mut self) {
        self.now += crate::FRAME;
        self.ui.set_now(self.now);
        let shown = FrameShown::simulated(self.now);
        self.ui.set_frame_shown(TargetId::MAIN, shown);
        let _ = self.ui.frame(TargetId::MAIN);
    }

    fn wait(&mut self, time: Duration) {
        self.now += time;
        self.frame();
    }
}
