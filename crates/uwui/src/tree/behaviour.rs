//! The tree's side of a behaviour ([`crate::behaviour`]): its state lent to each call and taken
//! back, what each call read, what is made again and when, what a call asked done once it ended,
//! and the rules checked before one is made.

use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;

use slime_input::{CursorShape, KeyEvent};

use super::{ElementId, Key, Kind, Node, Ui};
use crate::Rect;
use crate::action::{ActionKind, Origin};
use crate::behaviour::{
    Act, ActCx, AnyBehaviour, Ask, Core, DrawCx, Event, Facts, GivenCx, Handled, InputCx, LaidCx,
    MeaningCx, Meant, MeasureCx, Measured, MountCx, Place, Reads, Refused, Room, RowsTable,
    ShownText, Stands, StateBox, TextEdit, TextTable, TextView, View,
};
use crate::display::Primitive;
use crate::host::{TargetId, TextCause};
use crate::signals::Scope;
use crate::time::Instant;

/// How many rooms a measure is kept for: a layout asks an element in a few.
const ROOMS: usize = 6;

/// What the tree keeps of a behaviour.
#[derive(Default)]
pub(crate) struct Living {
    /// Its state, which never leaves it: a call that panics drops nothing of it.
    state: Option<StateBox>,
    /// Moves when the program gives another description.
    description: u64,
    /// Moves when a call writes the state.
    version: u64,
    /// Whether it waits in [`Behaviours::touched`].
    touched: bool,
    measured: Option<(Reads, Vec<(Room, Measured)>)>,
    laid: Option<Reads>,
    drawn: Option<Reads>,
    /// What it drew, from its box's top left corner.
    pub(crate) primitives: Vec<(Primitive, Option<Rect>)>,
    meant: RefCell<Option<(Reads, Rc<Meant>)>>,
    /// The numbers of its text's runs, as a field's.
    pub(crate) runs: Vec<u64>,
    /// Who changed its text or its selection since the host last read the outputs.
    pub(super) changed_by: Option<TextCause>,
    /// Whether its text was ever a secret.
    pub(super) was_secret: bool,
    /// What its calls made of the graph of signals.
    scope: Option<Scope>,
    /// When it asked to be woken.
    wake: Option<Instant>,
    woken_for: Origin,
    /// The least trusted of those who wrote its state since it was last told its box.
    written_by: Origin,
    /// What its input was last told as, a secret or not, of several lines or not.
    told_input: Option<(bool, bool)>,
    /// The rows that its builder last gave, of those that it wanted.
    pub(crate) rows_built: Vec<Key>,
    /// Where each row built lay in its content when last laid out, in logical pixels, for rows as
    /// large as their contents.
    seen: Vec<Seen>,
    /// The row to show as soon as its size is known.
    showing: Option<Key>,
}

/// Drops `value` apart: its panic stops here, and what it had left goes no further. Gives whether
/// it panicked.
pub(crate) fn let_go<T>(value: T) -> bool {
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(value)));
    // What a panic carries may panic in its turn.
    dropped.map_err(std::mem::forget).is_err()
}

/// Drops `node`, what a widget's author wrote each apart: its state, then its description. Gives
/// how many panicked.
pub(super) fn let_go_node(mut node: Node) -> usize {
    let state = node
        .living
        .take()
        .and_then(|mut living| living.state.take());
    usize::from(let_go(state)) + usize::from(let_go(node))
}

/// An element that leaves the tree, which a panic of its widget's leaves whole.
pub(super) struct Leaving(pub(super) Option<Node>);

impl Drop for Leaving {
    fn drop(&mut self) {
        if let Some(node) = self.0.take() {
            let_go_node(node);
        }
    }
}

impl std::fmt::Debug for Living {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Living({})", self.version)
    }
}

/// A row as last laid out: where it lay in its content, and its size, in logical pixels.
#[derive(Clone)]
struct Seen {
    key: Key,
    at: [f64; 2],
    size: [f64; 2],
}

impl Seen {
    fn place(&self) -> Place {
        Place {
            at: self.at,
            size: self.size.map(|side| Some(side as f32)),
        }
    }
}

/// What the interface keeps of its behaviours.
#[derive(Debug, Default)]
pub(super) struct Behaviours {
    /// Those whose state, description or states changed since their target's last frame.
    touched: Vec<ElementId>,
    /// Those that asked to be woken.
    waking: Vec<ElementId>,
    calls: Calls,
    /// Whether each frame makes everything again beside itself, and compares.
    check: bool,
    /// The behaviours of rows that hold a row for a person busy in it.
    holding: Vec<ElementId>,
    /// The active rows to scroll into view at the next frame.
    to_show: Vec<ElementId>,
    /// The siblings of one key that a message named already.
    told_again: Vec<(ElementId, Key)>,
}

/// The calls made of behaviours, since last asked ([`Ui::take_calls`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Calls {
    /// Measures made.
    pub measured: usize,
    /// Boxes told.
    pub laid_out: usize,
    /// Drawings made.
    pub drawn: usize,
    /// Meanings made, but those made while the interface is only read.
    pub meant: usize,
    /// Calls made again though nothing that they had read had changed: none, or the tree is wrong.
    pub for_nothing: usize,
    /// Calls made again whose result was the one before: something that they read had changed, and
    /// made no difference.
    pub same: usize,
}

/// Who edits a text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    /// The input method, whose own composition goes on.
    Method,
    /// Anything else, which ends it.
    Other,
    /// The program, giving its description, or an action: its text is compared, for either may
    /// write the state and leave the text alone.
    Program,
}

/// What a call left once it ended.
struct Called<R> {
    done: R,
    written: bool,
    asks: Vec<Ask>,
    reads: Reads,
    drawn: Vec<(Primitive, Option<Rect>)>,
}

impl Kind {
    /// Its behaviour, for an element that has one.
    pub(crate) fn behaviour(&self) -> Option<&AnyBehaviour> {
        match self {
            Self::Behaviour(behaviour) => Some(behaviour),
            _ => None,
        }
    }

    /// Its table of rows, for a behaviour that builds its children while they show.
    pub(crate) fn rows_table(&self) -> Option<&'static RowsTable> {
        self.behaviour()?.0.kind().rows
    }

    pub(super) fn text_table(&self) -> Option<&'static TextTable> {
        self.behaviour()?.0.kind().text
    }
}

impl Node {
    /// What its behaviour's text holds; none for another element.
    pub(super) fn text_view(&self) -> Option<TextView<'_>> {
        let table = self.element.kind.text_table()?;
        let state = self.living.as_ref()?.state.as_ref()?;
        Some((table.text)(&*self.element.kind.behaviour()?.0, &**state))
    }

    /// Whether it holds a text that the person edits: a field of uwui's, or a behaviour's.
    pub(crate) fn holds_text(&self) -> bool {
        self.field.is_some() || self.element.kind.text_table().is_some()
    }
}

impl Ui {
    /// The world as a call of `id` reads it.
    fn facts(&self, id: ElementId) -> Option<Facts> {
        let rtl = self.root_settings(id).map(|root| root.direction)
            == Some(super::LayoutDirection::RightToLeft);
        Some(self.facts_of(id, self.node(id)?, self.scale_of(id), rtl))
    }

    fn facts_of(&self, id: ElementId, node: &Node, scale: f32, right_to_left: bool) -> Facts {
        let content = node.content_box();
        let rect = node.rect;
        let view = crate::layout::intersect(node.clip, rect);
        let living = node.living.as_deref();
        Facts {
            interface: self.identity,
            element: id,
            description: living.map_or(0, |living| living.description),
            version: living.map_or(0, |living| living.version),
            style: Arc::clone(&node.style),
            scale,
            right_to_left,
            state: node.state,
            size: [rect.width, rect.height],
            content: Rect::new(
                content.x - rect.x,
                content.y - rect.y,
                content.width,
                content.height,
            ),
            view: Rect::new(view.x - rect.x, view.y - rect.y, view.width, view.height),
            scroll: node.scroll,
            now: self.frame_time(node.drawn_on),
            reduced_motion: self.preferences.reduced_motion,
        }
    }

    /// Runs `run` with the behaviour of `id`, its state taken out of the tree meanwhile.
    fn call<R>(
        &mut self,
        id: ElementId,
        facts: Facts,
        run: impl for<'c> FnOnce(&AnyBehaviour, &mut dyn Any, &mut bool, Core<'c>) -> (R, Core<'c>),
    ) -> Option<Called<R>> {
        let t = self.input_target(id);
        let (modifiers, platform) = (self.interaction.of(t).modifiers, self.interaction.platform);
        let origin = self.acting();
        let slot = self.slots.get_mut(id.index as usize)?;
        let node = (slot.generation == id.generation)
            .then_some(slot.node.as_mut())
            .flatten()?;
        let behaviour = node.element.kind.behaviour()?.clone();
        let living = node.living.as_mut()?;
        let state = living.state.as_mut()?;
        let core = Core {
            fonts: &mut self.fonts,
            texts: &mut self.texts,
            reads: Reads::new(facts),
            asks: Vec::new(),
            drawn: Vec::new(),
            clip: None,
            held: Vec::new(),
            modifiers,
            platform,
            origin,
        };
        let mut written = false;
        let (done, core) = crate::signals::no_more_trusted_than(origin, || {
            crate::signals::apart(&mut living.scope, || {
                run(&behaviour, &mut **state, &mut written, core)
            })
        });
        if written {
            living.version += 1;
            living.written_by = living.written_by.least(origin);
        }
        let Core {
            asks, reads, drawn, ..
        } = core;
        Some(Called {
            done,
            written,
            asks,
            reads,
            drawn,
        })
    }

    /// Makes the state of `id`, a behaviour that the tree just took.
    pub(super) fn mount(&mut self, id: ElementId) {
        let Some(behaviour) = self
            .node(id)
            .and_then(|node| node.element.kind.behaviour().cloned())
        else {
            return;
        };
        let Some(facts) = self.facts(id) else {
            return;
        };
        let origin = self.acting();
        let core = Core {
            fonts: &mut self.fonts,
            texts: &mut self.texts,
            reads: Reads::new(facts),
            asks: Vec::new(),
            drawn: Vec::new(),
            clip: None,
            held: Vec::new(),
            modifiers: slime_input::Modifiers::default(),
            platform: self.interaction.platform,
            origin,
        };
        let mut cx = MountCx(core);
        let mut scope = None;
        let state = crate::signals::no_more_trusted_than(origin, || {
            crate::signals::apart(&mut scope, || behaviour.0.mount(&mut cx))
        });
        let asks = cx.0.asks;
        if let Some(node) = self.node_mut(id) {
            node.living = Some(Box::new(Living {
                state: Some(state),
                scope,
                ..Living::default()
            }));
            let told = node.text_view().map(|view| (view.secret, view.multiline));
            if let Some(living) = node.living.as_mut() {
                living.was_secret = told.is_some_and(|(secret, _)| secret);
                living.told_input = told;
            }
        }
        self.touch(id);
        self.answer(id, asks);
    }

    /// Notes that `id`'s behaviour changed: its target's next frame looks at what it read.
    pub(super) fn touch(&mut self, id: ElementId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let drawn_on = node.drawn_on;
        let Some(living) = node.living.as_mut() else {
            return;
        };
        if !std::mem::replace(&mut living.touched, true) {
            self.behaviours.touched.push(id);
        }
        self.changed_on(drawn_on);
    }

    /// Lends the state of `id` to `run`, a call that may write it, then does what it asked: what
    /// the call wrote is a change, what was composed and is no more ends the input, but for the
    /// input method's own edits.
    fn lend<R>(
        &mut self,
        id: ElementId,
        by: By,
        run: impl for<'c> FnOnce(&AnyBehaviour, &mut dyn Any, &mut bool, Core<'c>) -> (R, Core<'c>),
    ) -> Option<R> {
        let composes = |ui: &Self| {
            let view = ui.node(id).and_then(Node::text_view);
            view.is_some_and(|view| view.composition.is_some())
        };
        let focused = self.node(id).is_some_and(|node| node.state.focused);
        let print = |ui: &Self| {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let view = ui.node(id).and_then(Node::text_view)?;
            let mut hasher = DefaultHasher::new();
            (&view.text, view.anchor, view.focus).hash(&mut hasher);
            Some(hasher.finish())
        };
        let composed = composes(self);
        // What a build gives is asked more closely: it writes the state without the text changing.
        let before = (by == By::Program && focused).then(|| print(self));
        let facts = self.facts(id)?;
        let called = self.call(id, facts, run)?;
        if called.written {
            let changed = match by {
                By::Method => false,
                By::Other => true,
                By::Program => before.is_some_and(|before| before != print(self)),
            };
            if let Some(node) = self.node_mut(id) {
                let secret = node.text_view().is_some_and(|view| view.secret);
                if let Some(living) = node.living.as_mut() {
                    living.was_secret |= secret;
                    if changed {
                        living.changed_by = Some(TextCause::Other);
                    }
                }
            }
            self.touch(id);
            self.mark_meaning(id);
        }
        self.answer(id, called.asks);
        if composed && by != By::Method && !composes(self) {
            self.input_ended(id);
        }
        Some(called.done)
    }

    /// Does what a call of `id` asked, in order, each by the rules of anyone's.
    fn answer(&mut self, id: ElementId, asks: Vec<Ask>) {
        for ask in asks {
            match ask {
                Ask::Checked(checked) => self.change_state(id, |state| state.checked = checked),
                Ask::Tell(kind) => self.queue(Some(id), kind),
                Ask::Focus => {
                    let t = self.input_target(id);
                    self.focus_on(t, Some(id));
                }
                Ask::Commit => self.commit(id),
                Ask::SetValue(value) => {
                    self.set_value(id, &value);
                }
                Ask::Copy { cut } => self.clipboard_key(id, if cut { "x" } else { "c" }),
                Ask::Paste => self.clipboard_key(id, "v"),
                Ask::Show(place) => self.show_place(id, place),
                Ask::ShowRow(key) => self.show_key(id, key),
                Ask::WakeAt(at) => {
                    let origin = self.acting();
                    let node = self.node(id);
                    // A text under way is the person's, who types over what an agent did.
                    let typed = node
                        .and_then(Node::text_view)
                        .is_some_and(|view| view.uncommitted || view.composition.is_some());
                    if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
                        let waits = living.wake.replace(at).is_some();
                        living.woken_for = if waits && !typed {
                            living.woken_for.least(origin)
                        } else {
                            origin
                        };
                        if !self.behaviours.waking.contains(&id) {
                            self.behaviours.waking.push(id);
                        }
                    }
                }
            }
        }
    }

    /// The program gives the behaviour of `id` its description again.
    pub(super) fn give_behaviour(&mut self, id: ElementId, other: bool) {
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut())
            && other
        {
            living.description += 1;
            self.touch(id);
            self.mark_meaning(id);
        }
        let kind = |ui: &Self| {
            let view = ui.node(id).and_then(Node::text_view)?;
            Some((view.secret, view.multiline))
        };
        // What it was before, which the description alone tells for a text of several lines.
        let told = self
            .node(id)
            .and_then(|node| node.living.as_ref()?.told_input);
        let held: Vec<Key> = self
            .busy_rows(id)
            .into_iter()
            .filter_map(|row| Some(self.node(row)?.key.clone()))
            .collect();
        self.lend(id, By::Program, |behaviour, state, written, mut core| {
            core.held = held;
            let mut cx = GivenCx(core);
            behaviour.0.given(state, written, &mut cx);
            ((), cx.0)
        });
        self.rows_given(id);
        let now = kind(self);
        if told != now {
            if told.is_some() {
                self.leave_composition(id);
            }
            if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
                living.told_input = now;
            }
        }
    }

    /// Gives `event` to the behaviour of `id`.
    pub(super) fn behaviour_input(&mut self, id: ElementId, event: &Event<'_>) -> Handled {
        self.tell_box(id);
        // What it does once woken, it does of itself.
        let by = match event {
            Event::Woken => Origin::Program,
            _ => self.acting(),
        };
        crate::signals::in_the_name_of(by, || {
            self.lend(id, By::Other, |behaviour, state, written, core| {
                let mut cx = InputCx(core);
                let handled = behaviour.0.input(state, written, event, &mut cx);
                (handled, cx.0)
            })
        })
        .unwrap_or(Handled::No)
    }

    /// Whether `id` has a behaviour: the keys reach it, one that is pressed as a button too, before
    /// they press it.
    pub(super) fn lives(&self, id: ElementId) -> bool {
        self.node(id).is_some_and(|node| node.living.is_some())
    }

    /// Whether `id` has a behaviour that takes the pointer's events itself, rather than be pressed
    /// as a button.
    pub(super) fn takes_events(&self, id: ElementId) -> bool {
        self.node(id)
            .and_then(|node| node.element.kind.behaviour())
            .is_some_and(|behaviour| !behaviour.0.kind().press)
    }

    /// `x` and `y`, in pixels of the surface, from the top left corner of `id`'s box.
    pub(super) fn in_box(&self, id: ElementId, x: f32, y: f32) -> [f32; 2] {
        let rect = self.node(id).map(|node| node.rect).unwrap_or_default();
        // Flattened, it shows nowhere: the point lies out of it.
        let [x, y] = self.point_at(id, x, y).unwrap_or([f32::MIN; 2]);
        [x - rect.x, y - rect.y]
    }

    /// Gives a key to the behaviour of `id`.
    pub(super) fn behaviour_key(&mut self, id: ElementId, event: &KeyEvent) -> bool {
        let version = |ui: &Self| Some(ui.node(id)?.living.as_ref()?.version);
        let before = version(self);
        let taken = self.behaviour_input(id, &Event::Key(event)) == Handled::Yes;
        // Neither a press by Enter or Space nor Tab types anything.
        let text = event.text.as_deref();
        let text = text.is_some_and(|text| text.chars().any(|typed| !typed.is_control()));
        let kind = self.node(id).and_then(|node| node.element.kind.behaviour());
        let presses = kind.is_some_and(|behaviour| behaviour.0.kind().press);
        if text && !presses && (taken || version(self) != before) {
            let t = self.input_target(id);
            self.interaction.of_mut(t).typed_at = Some(self.now);
            crate::signals::person_types();
        }
        taken
    }

    /// Has the behaviour of `id` do `act`, whose rules the caller checked.
    pub(super) fn behaviour_act(&mut self, id: ElementId, act: &Act<'_>) -> Result<(), Refused> {
        self.tell_box(id);
        crate::signals::in_the_name_of(self.acting(), || {
            self.lend(id, By::Program, |behaviour, state, written, core| {
                let mut cx = ActCx(core);
                let done = behaviour.0.act(state, written, act, &mut cx);
                (done, cx.0)
            })
        })
        .unwrap_or(Err(Refused::Unavailable))
    }

    /// Whether the origin of what the interface does now may ask `id`'s behaviour for its action
    /// `name`: a kind's actions are the person's but those that it declares for agents.
    ///
    /// # Errors
    ///
    /// [`Refused`], which says why not.
    pub(super) fn may_ask(&self, id: ElementId, name: &str) -> Result<(), Refused> {
        let spec = self
            .node(id)
            .and_then(|node| node.element.kind.behaviour())
            .and_then(|behaviour| behaviour.0.kind().acts.iter().find(|act| act.name == name))
            .ok_or(Refused::Unknown)?;
        if !self.focusable(id) || !self.in_scope(id) {
            return Err(Refused::Unavailable);
        }
        if self.acting().is_agent() {
            if self.is_gone(id) {
                return Err(Refused::Unavailable);
            }
            if !spec.agents || self.kept_from_agents(id) {
                return Err(Refused::ThePersons);
            }
            if self.typing_by(self.input_target(id)) {
                return Err(Refused::PersonTyping);
            }
        }
        if !self.may_change(id) {
            return Err(Refused::ThePersons);
        }
        Ok(())
    }

    /// What an agent that reads `id` now is given with its answer, and gives back with what it asks
    /// ([`Ui::as_read`]): it changes with the element's role, name, value, what that value is of
    /// ([`Element::value_of`](super::Element::value_of)) and its states but those of the pointer
    /// and the focus. None for an element that does not show.
    pub fn read_mark(&self, id: ElementId) -> Option<u64> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let meaning = self.meaning_of(id)?;
        let node = self.node(id)?;
        let moves = self.meant(id).is_some_and(|meant| meant.moves);
        let state = meaning.state;
        let mut hasher = DefaultHasher::new();
        (id.index, id.generation, meaning.role, &meaning.name).hash(&mut hasher);
        (!moves).then_some(&meaning.value).hash(&mut hasher);
        (&node.element.value_of).hash(&mut hasher);
        (
            state.shows_disabled(),
            state.checked,
            state.expanded,
            state.selected,
        )
            .hash(&mut hasher);
        Some(hasher.finish())
    }

    /// Does `act` on `id` if what it means is still what `mark` was given of.
    ///
    /// # Errors
    ///
    /// [`Refused::Changed`] when it changed: who asks reads again.
    pub fn as_read<R>(
        &mut self,
        id: ElementId,
        mark: u64,
        act: impl FnOnce(&mut Self) -> R,
    ) -> Result<R, Refused> {
        if self.read_mark(id) != Some(mark) {
            return Err(Refused::Changed);
        }
        Ok(act(self))
    }

    /// Asks `id`'s behaviour for its action `name`, in the name of who the interface acts for: a
    /// screen reader's request is the person's, an agent's its own ([`Ui::as_origin`]).
    ///
    /// # Errors
    ///
    /// [`Refused`], which says why: nothing was done.
    pub fn ask(&mut self, id: ElementId, name: &str) -> Result<(), Refused> {
        self.may_ask(id, name)?;
        self.behaviour_act(id, &Act::Named(name))
    }

    /// Whether the kind of `id` declares its action `name` for agents.
    #[cfg(feature = "agents")]
    pub(crate) fn agents_ask(&self, id: ElementId, name: &str) -> bool {
        let kind = self.node(id).and_then(|node| node.element.kind.behaviour());
        let acts = kind.map_or(&[] as &[_], |kind| kind.0.kind().acts);
        acts.iter().any(|act| act.name == name && act.agents)
    }

    /// Edits the text of `id`'s behaviour; gives whether the text around what is composed changed,
    /// none for an element without a text.
    pub(super) fn behaviour_edit(
        &mut self,
        id: ElementId,
        by: By,
        edit: &TextEdit<'_>,
    ) -> Option<bool> {
        let table = self.node(id)?.element.kind.text_table()?;
        self.tell_box(id);
        let before = self.node(id)?.living.as_ref()?.changed_by;
        let changed = crate::signals::in_the_name_of(self.acting(), || {
            self.lend(id, by, |behaviour, state, written, core| {
                let mut cx = ActCx(core);
                let changed = (table.edit)(&*behaviour.0, state, written, edit, &mut cx);
                (changed, cx.0)
            })
        })?;
        if by == By::Method
            && let Some(living) = self.node_mut(id)?.living.as_mut()
        {
            living.changed_by = before.or(changed.then_some(TextCause::InputMethod));
        }
        Some(changed)
    }

    /// The text of `id`'s behaviour as it draws it now, its box told first if what that read
    /// changed, placed on the surface.
    pub(super) fn behaviour_shown(&mut self, id: ElementId) -> Option<ShownText> {
        let table = self.node(id)?.element.kind.text_table()?;
        self.tell_box(id);
        let facts = self.facts(id)?;
        let called = self.call(id, facts, |behaviour, state, _, core| {
            let mut cx = LaidCx(core);
            let shown = (table.shown)(&*behaviour.0, state, &mut cx);
            (shown, cx.0)
        })?;
        let mut shown = called.done;
        let rect = self.node(id)?.rect;
        shown.origin = [shown.origin[0] + rect.x, shown.origin[1] + rect.y];
        shown.caret.x += rect.x;
        shown.caret.y += rect.y;
        // Out of view, an input method's window stands at the edge that the caret lies past.
        if let Some(clip) = self.node(id)?.clip {
            let caret = &mut shown.caret;
            let kept =
                |at: f32, size: f32, start: f32, room: f32| at.min(start + room - size).max(start);
            caret.x = kept(caret.x, caret.width, clip.x, clip.width);
            caret.y = kept(caret.y, caret.height, clip.y, clip.height);
        }
        if let Some(placed) = self.placement(id) {
            shown.caret = placed.around(shown.caret);
        }
        Some(shown)
    }

    /// The pointer's shape over `id`'s behaviour, at `x` and `y` of the surface.
    pub(super) fn behaviour_cursor(&self, id: ElementId, x: f32, y: f32) -> Option<CursorShape> {
        let node = self.node(id)?;
        let behaviour = node.element.kind.behaviour()?;
        let state = node.living.as_ref()?.state.as_ref()?;
        let mut cx = self.meaning_cx(id)?;
        let at = self.in_box(id, x, y);
        Some(behaviour.0.cursor(&**state, at, &mut cx))
    }

    fn meaning_cx(&self, id: ElementId) -> Option<MeaningCx<'static>> {
        Some(MeaningCx {
            reads: Reads::new(self.facts(id)?),
            meant: Meant::default(),
            of: PhantomData,
        })
    }

    /// What the behaviour of `node` means, kept until something that it read changes.
    pub(super) fn meant(&self, id: ElementId) -> Option<Rc<Meant>> {
        let node = self.node(id)?;
        let living = node.living.as_ref()?;
        let facts = self.facts(id)?;
        if let Some((reads, meant)) = &*living.meant.borrow()
            && reads.hold(&facts)
        {
            return Some(Rc::clone(meant));
        }
        let (reads, meant) = self.mean_again(id)?;
        let meant = Rc::new(meant);
        *living.meant.borrow_mut() = Some((reads, Rc::clone(&meant)));
        Some(meant)
    }

    fn mean_again(&self, id: ElementId) -> Option<(Reads, Meant)> {
        let node = self.node(id)?;
        let behaviour = node.element.kind.behaviour()?;
        let state = node.living.as_ref()?.state.as_ref()?;
        let mut cx = self.meaning_cx(id)?;
        behaviour.0.meaning(&**state, &mut cx);
        Some((cx.reads, cx.meant))
    }

    /// The size of `id`'s behaviour in `room`, kept until something that it read changes.
    pub(crate) fn measure_behaviour(&mut self, id: ElementId, room: Room) -> Measured {
        let Some(facts) = self.facts(id) else {
            return Measured::default();
        };
        let mut stale = false;
        if let Some((reads, rooms)) = self
            .node(id)
            .and_then(|node| node.living.as_ref()?.measured.as_ref())
        {
            if !reads.hold(&facts) {
                stale = true;
            } else if let Some((_, measured)) = rooms.iter().find(|(each, _)| *each == room) {
                return *measured;
            }
        }
        let Some((reads, measured)) = self.measure_again(id, room, facts) else {
            return Measured::default();
        };
        self.behaviours.calls.measured += 1;
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            let held = living.measured.take().filter(|_| !stale);
            let mut rooms = held.map(|(_, rooms)| rooms).unwrap_or_default();
            if rooms.len() == ROOMS {
                rooms.remove(0);
            }
            rooms.push((room, measured));
            living.measured = Some((reads, rooms));
        }
        measured
    }

    fn measure_again(
        &mut self,
        id: ElementId,
        room: Room,
        facts: Facts,
    ) -> Option<(Reads, Measured)> {
        let called = self.call(id, facts, |behaviour, state, _, core| {
            let mut cx = MeasureCx(core);
            let measured = behaviour.0.measure(state, room, &mut cx);
            (measured, cx.0)
        })?;
        Some((called.reads, called.done))
    }

    /// Before `t`'s layout: gives the behaviours their time, and measures again those that read
    /// something that changed; the layout starts again above them only where a size did.
    pub(super) fn settle_behaviours(&mut self, t: TargetId) {
        self.wake_behaviours(t);
        self.settle_held(t);
        for id in crate::signals::watch::take_told(self.identity) {
            if self.node(id).is_some_and(|node| node.living.is_some()) {
                self.touch(id);
                self.mark_meaning(id);
            }
        }
        for at in 0..self.behaviours.touched.len() {
            let id = self.behaviours.touched[at];
            if self.target_of(id) != Some(t) {
                continue;
            }
            if self
                .node(id)
                .is_some_and(|node| node.element.kind.rows_table().is_some())
            {
                self.settle_rows(id);
            }
            self.settle_measure(id);
        }
    }

    /// The program refuses what the person gave `id`, or does not keep it: `id` shows again what the
    /// program gives it, though that did not change.
    pub fn refuse(&mut self, id: ElementId) {
        if self.node(id).is_some_and(|node| node.living.is_some()) {
            self.give_behaviour(id, false);
        }
    }

    /// Marks `id` laid out again if what its measure read changed, and gives another size.
    fn settle_measure(&mut self, id: ElementId) {
        let Some(facts) = self.facts(id) else {
            return;
        };
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return;
        };
        if living
            .measured
            .as_ref()
            .is_none_or(|(reads, _)| reads.hold(&facts))
        {
            return;
        }
        let (_, rooms) = living.measured.take().unwrap_or_else(|| unreachable!());
        let same = rooms
            .iter()
            .all(|&(room, before)| self.measure_behaviour(id, room) == before);
        if same {
            self.behaviours.calls.same += 1;
        } else {
            self.mark_layout(id);
        }
    }

    /// The rows of `t` that are as large as their contents whatever holds them tell their size
    /// before anything around them is laid out: what goes around them takes it in the same frame.
    pub(super) fn measure_free_rows(&mut self, t: TargetId) {
        let mut lists = self.relaid.clone();
        for root in self.roots.clone() {
            if self.node(root).is_some_and(|node| node.changed.layout) {
                lists.extend(self.lists(root));
            }
        }
        lists.retain(|&id| self.target_of(id) == Some(t));
        // One within another's row first: its size is a part of that row's.
        for list in lists.into_iter().rev() {
            let sizes = crate::layout::lay_out_free_rows(self, list);
            if sizes.is_empty() {
                continue;
            }
            let Some(living) = self.node(list).and_then(|node| node.living.as_ref()) else {
                continue;
            };
            let (by, seen) = (living.written_by, living.seen.clone());
            for (row, size) in sizes {
                let Some(key) = self.node(row).map(|node| node.key.clone()) else {
                    continue;
                };
                if !seen.iter().any(|row| row.key == key && row.size == size) {
                    self.tell_size(list, &key, size, by);
                }
            }
            self.settle_measure(list);
        }
    }

    /// Tells the behaviour of `list`, whose state was last written by `by`, that its child `key` is
    /// this large.
    fn tell_size(&mut self, list: ElementId, key: &Key, size: [f64; 2], by: Origin) {
        self.as_origin(self.acting().least(by), |ui| {
            ui.lend(list, By::Other, |behaviour, state, written, core| {
                if let Some(table) = behaviour.0.kind().rows {
                    (table.sized)(&*behaviour.0, state, written, key, size);
                }
                ((), core)
            });
        });
    }

    /// Wakes the behaviours whose time has come.
    fn wake_behaviours(&mut self, t: TargetId) {
        if self.behaviours.waking.is_empty() {
            return;
        }
        let now = self.now;
        for id in std::mem::take(&mut self.behaviours.waking) {
            let Some(at) = self
                .node(id)
                .and_then(|node| node.living.as_ref().and_then(|living| living.wake))
            else {
                continue;
            };
            if at > now || self.target_of(id) != Some(t) {
                self.behaviours.waking.push(id);
                continue;
            }
            let mut origin = Origin::Person;
            if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
                living.wake = None;
                origin = living.woken_for;
            }
            self.as_origin(origin, |ui| ui.behaviour_input(id, &Event::Woken));
        }
    }

    /// The first time that a behaviour of `t` asked to be woken at.
    pub(super) fn behaviour_due(&self, t: TargetId) -> Option<Instant> {
        self.behaviours
            .waking
            .iter()
            .filter(|&&id| self.target_of(id) == Some(t))
            .filter_map(|&id| self.node(id)?.living.as_ref()?.wake)
            .min()
    }

    /// Tells the behaviour of `id` its box, if what that call read changed since.
    pub(crate) fn tell_box(&mut self, id: ElementId) {
        let Some(facts) = self.facts(id) else {
            return;
        };
        let Some(living) = self.node(id).and_then(|node| node.living.as_ref()) else {
            return;
        };
        if living.laid.as_ref().is_some_and(|reads| reads.hold(&facts)) {
            return;
        }
        let by = self.acting().least(living.written_by);
        let Some(called) = self.as_origin(by, |ui| {
            ui.call(id, facts, |behaviour, state, written, core| {
                let mut cx = LaidCx(core);
                behaviour.0.laid_out(state, written, &mut cx);
                ((), cx.0)
            })
        }) else {
            return;
        };
        self.behaviours.calls.laid_out += 1;
        let written = called.written;
        let mut reads = called.reads;
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            reads.wrote(living.version);
            living.laid = Some(reads);
            living.written_by = Origin::Person;
        }
        if written {
            self.touch(id);
        }
    }

    /// Draws the behaviour of `id` again if something that it read changed; gives whether it did.
    pub(crate) fn draw_behaviour(
        &mut self,
        id: ElementId,
        scale: f32,
        direction: super::LayoutDirection,
    ) -> bool {
        self.tell_box(id);
        let rtl = direction == super::LayoutDirection::RightToLeft;
        let Some(node) = self.node(id) else {
            return false;
        };
        if node.style.layout.display == crate::style::Display::None {
            return false;
        }
        let facts = self.facts_of(id, node, scale, rtl);
        let again = match node
            .living
            .as_ref()
            .and_then(|living| living.drawn.as_ref())
        {
            Some(reads) if reads.hold(&facts) => return false,
            again => again.is_some(),
        };
        let Some((reads, primitives)) = self.draw_again(id, facts) else {
            return false;
        };
        self.behaviours.calls.drawn += 1;
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            living.drawn = Some(reads);
            let same = again && living.primitives == primitives;
            living.primitives = primitives;
            self.behaviours.calls.same += usize::from(same);
        }
        true
    }

    #[allow(clippy::type_complexity, reason = "what a node keeps")]
    fn draw_again(
        &mut self,
        id: ElementId,
        facts: Facts,
    ) -> Option<(Reads, Vec<(Primitive, Option<Rect>)>)> {
        let called = self.call(id, facts, |behaviour, state, _, core| {
            let mut cx = DrawCx(core);
            behaviour.0.draw(state, &mut cx);
            ((), cx.0)
        })?;
        Some((called.reads, called.drawn))
    }

    /// After `t`'s frame: what waited was looked at.
    pub(super) fn behaviours_drawn(&mut self, t: TargetId) {
        for id in std::mem::take(&mut self.behaviours.touched) {
            match self.target_of(id) {
                Some(on) if on != t => self.behaviours.touched.push(id),
                Some(_) => {
                    if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
                        living.touched = false;
                    }
                }
                None => {}
            }
        }
        if self.behaviours.check {
            self.check_behaviours(t);
        }
    }

    /// Has each frame make every behaviour's measure, drawing and meaning again beside itself, and
    /// panic where one differs from what was kept: for tests.
    pub fn check_frames(&mut self, check: bool) {
        self.behaviours.check = check;
    }

    /// The calls made of behaviours since last asked.
    pub fn take_calls(&mut self) -> Calls {
        std::mem::take(&mut self.behaviours.calls)
    }

    fn check_behaviours(&mut self, t: TargetId) {
        let living: Vec<ElementId> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.node.as_ref().is_some_and(|node| node.living.is_some()))
            .map(|(index, slot)| ElementId {
                index: index as u32,
                generation: slot.generation,
            })
            .collect();
        let mut faults = Vec::new();
        for id in living {
            if self.target_of(id) != Some(t) || !self.drawn(id) {
                continue;
            }
            let path = self.path_text(id).unwrap_or_default();
            let Some(facts) = self.facts(id) else {
                continue;
            };
            let held = |ui: &Self, id: ElementId| {
                ui.node(id)
                    .and_then(|node| node.living.as_ref())
                    .map(|living| living.primitives.clone())
                    .unwrap_or_default()
            };
            if let Some((_, again)) = self.draw_again(id, facts.clone())
                && again != held(self, id)
            {
                faults.push(format!("{path}: drawn otherwise once made again"));
            }
            faults.extend(self.leaks(id).map(|how| format!("{path}: {how}")));
            let rooms = self
                .node(id)
                .and_then(|node| node.living.as_ref()?.measured.as_ref())
                .map(|(_, rooms)| rooms.clone())
                .unwrap_or_default();
            for (room, kept) in rooms {
                if let Some((_, again)) = self.measure_again(id, room, facts.clone())
                    && again != kept
                {
                    faults.push(format!("{path}: measured otherwise in {room:?}"));
                }
            }
            if let (Some(kept), Some((_, again))) = (self.meant(id), self.mean_again(id))
                && *kept != again
            {
                faults.push(format!("{path}: means otherwise once made again"));
            }
        }
        assert!(
            faults.is_empty(),
            "kept what changed: {}",
            faults.join("; ")
        );
    }

    /// How `id` shows the secret that it holds, if it does: a drawing or a meaning that holds more
    /// of it than its mask. One of less than four characters says too little to tell.
    fn leaks(&self, id: ElementId) -> Option<&'static str> {
        let node = self.node(id)?;
        let view = node.text_view().filter(|view| view.secret)?;
        if view.text.chars().count() < 4 {
            return None;
        }
        let drawn = node.living.as_ref()?.primitives.iter().any(|(primitive, _)| {
            matches!(primitive, Primitive::Text(text) if text.layout.text().contains(&*view.text))
        });
        let meant = self.meant(id)?;
        let mut said = [&meant.name, &meant.value, &meant.placeholder]
            .into_iter()
            .flatten();
        if drawn {
            Some("draws its secret")
        } else {
            said.any(|said| said.contains(&*view.text))
                .then_some("says its secret")
        }
    }

    /// The behaviour of `node`, which left the tree, is told so; what it tells the program goes
    /// under `id`, which no longer exists.
    pub(super) fn unmount(&mut self, id: ElementId, node: &mut Node) {
        let Some(behaviour) = node.element.kind.behaviour().cloned() else {
            return;
        };
        let facts = self.facts_of(id, node, self.laid_out_size(node.drawn_on).scale(), false);
        let half_typed = node
            .text_view()
            .is_some_and(|view| view.uncommitted || view.composition.is_some());
        let Some(living) = node.living.as_mut() else {
            return;
        };
        let Some(state) = living.state.as_mut() else {
            return;
        };
        let origin = self.acting();
        let core = Core {
            fonts: &mut self.fonts,
            texts: &mut self.texts,
            reads: Reads::new(facts),
            asks: Vec::new(),
            drawn: Vec::new(),
            clip: None,
            held: Vec::new(),
            modifiers: slime_input::Modifiers::default(),
            platform: self.interaction.platform,
            origin,
        };
        let mut cx = ActCx(core);
        crate::signals::no_more_trusted_than(origin, || {
            crate::signals::apart(&mut living.scope, || {
                behaviour.0.unmount(&mut **state, &mut cx);
            });
        });
        crate::signals::left(living.scope.take());
        // Its last words alone: it can be given nothing more. What it holds and did not commit is the
        // person's, who alone leaves a text half typed, whoever takes it away.
        let by = if half_typed { Origin::Person } else { origin };
        let asks = cx.0.asks;
        self.as_origin(by, |ui| {
            for ask in asks {
                if let Ask::Tell(kind @ (ActionKind::Changed(_) | ActionKind::Committed(_))) = ask {
                    ui.queue(Some(id), kind);
                }
            }
        });
    }

    /// The focus leaves the behaviour `id`: it commits, then is told.
    pub(super) fn behaviour_left(&mut self, id: ElementId) {
        self.commit(id);
        self.behaviour_input(id, &Event::FocusLost);
    }

    // Rows.

    /// Where each child of `id`, a behaviour of rows, lies in its content, in logical pixels; none
    /// for one that its behaviour does not know.
    pub(crate) fn row_places(&self, id: ElementId) -> Option<Vec<(ElementId, Option<Place>)>> {
        let node = self.node(id)?;
        node.element.kind.rows_table()?;
        let place = |&child: &ElementId| {
            let key = &self.node(child)?.key;
            Some((child, self.row_place(id, key)))
        };
        Some(node.children.iter().filter_map(place).collect())
    }

    /// Where the row `key` of `id` lies, whether built or not.
    fn row_place(&self, id: ElementId, key: &Key) -> Option<Place> {
        let node = self.node(id)?;
        let table = node.element.kind.rows_table()?;
        let state = node.living.as_ref()?.state.as_ref()?;
        let mut cx = self.meaning_cx(id)?;
        let behaviour = node.element.kind.behaviour()?;
        (table.place)(&*behaviour.0, &**state, key, self.rows_room(id), &mut cx)
    }

    /// The size of the part in view of `id`'s content, as last laid out, in logical pixels.
    fn rows_room(&self, id: ElementId) -> [f32; 2] {
        let scale = self.scale_of(id);
        self.node(id).map_or([0.0; 2], |node| {
            [
                node.layout.content_box_width() / scale,
                node.layout.content_box_height() / scale,
            ]
        })
    }

    /// The size of the whole content of `id`'s rows, in logical pixels.
    pub(crate) fn rows_extent(&self, id: ElementId) -> Option<[f64; 2]> {
        let node = self.node(id)?;
        let table = node.element.kind.rows_table()?;
        let state = node.living.as_ref()?.state.as_ref()?;
        let mut cx = self.meaning_cx(id)?;
        Some((table.extent)(
            &*node.element.kind.behaviour()?.0,
            &**state,
            self.rows_room(id),
            &mut cx,
        ))
    }

    /// The rows that `id` wants built for what it shows, with those that a person is busy in,
    /// wherever they lie, each on its side of the others.
    pub(super) fn rows_wanted(&self, id: ElementId) -> Option<Vec<Key>> {
        let node = self.node(id)?;
        let table = node.element.kind.rows_table()?;
        let state = node.living.as_ref()?.state.as_ref()?;
        let view = View {
            at: node.scroll,
            size: self.rows_room(id),
        };
        let mut cx = self.meaning_cx(id)?;
        let behaviour = node.element.kind.behaviour()?;
        let mut wanted = (table.wanted)(&*behaviour.0, &**state, view, &mut cx);
        for row in self.busy_rows(id) {
            let key = &self.node(row)?.key;
            if wanted.contains(key) {
                continue;
            }
            let Some(place) = self.row_place(id, key) else {
                continue;
            };
            let first = wanted.first().and_then(|first| self.row_place(id, first));
            let along = |place: Place| (place.at[1], place.at[0]);
            if first.is_some_and(|first| along(place) < along(first)) {
                wanted.insert(0, key.clone());
            } else {
                wanted.push(key.clone());
            }
        }
        Some(wanted)
    }

    /// Something that the rows of `id` read may have changed: they are placed again, and its
    /// builder asked for others where it wants others.
    fn settle_rows(&mut self, id: ElementId) {
        if let Some(node) = self.node_mut(id) {
            node.changed.layout = true;
        }
        self.stand_rows(id);
        self.relay(id);
    }

    /// Each row of `id` learns where it stands among all, and whether it is chosen.
    pub(super) fn stand_rows(&mut self, id: ElementId) {
        let Some(table) = self
            .node(id)
            .and_then(|node| node.element.kind.rows_table())
        else {
            return;
        };
        for row in self.children(id).to_vec() {
            let stands = (|| {
                let (list, key) = (self.node(id)?, &self.node(row)?.key);
                let state = list.living.as_ref()?.state.as_ref()?;
                let mut cx = self.meaning_cx(id)?;
                let behaviour = list.element.kind.behaviour()?;
                Some((table.stands)(&*behaviour.0, &**state, key, &mut cx))
            })();
            let Some(Stands { of, chosen }) = stands else {
                continue;
            };
            if let Some(node) = self.node_mut(row)
                && std::mem::replace(&mut node.stands, of) != of
            {
                self.mark_meaning(row);
            }
            if let Some(chosen) = chosen {
                self.change_state(row, |state| state.selected = chosen);
            }
        }
    }

    /// The rows of `id` were laid out, `sizes` those of the ones as large as their contents, in
    /// logical pixels, `before` where each lay by what its behaviour knew: tells it their sizes,
    /// then moves the scroll by as much as the row that the person looks at moved, or shows the one
    /// asked.
    pub(crate) fn rows_laid_out(
        &mut self,
        id: ElementId,
        before: &[(ElementId, Option<Place>)],
        sizes: &[(ElementId, [f64; 2])],
    ) {
        let key = |ui: &Self, row: ElementId| ui.node(row).map(|node| node.key.clone());
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return;
        };
        let seen = std::mem::take(&mut living.seen);
        let written_by = living.written_by;
        let known = |key: &Key| seen.iter().find(|row| row.key == *key);
        let new: Vec<Seen> = before
            .iter()
            .filter_map(|&(row, place)| {
                let (key, at) = (key(self, row)?, place?.at);
                let size = [0.0; 2];
                known(&key).is_none().then_some(Seen { key, at, size })
            })
            .collect();
        let mut corrected = false;
        let mut now = Vec::with_capacity(sizes.len());
        for &(row, size) in sizes {
            if let Some(key) = key(self, row) {
                if known(&key).is_none_or(|row| row.size != size) {
                    corrected = true;
                    self.tell_size(id, &key, size, written_by);
                }
                now.push((key, size));
            }
        }
        let now: Vec<Seen> = now
            .into_iter()
            .filter_map(|(key, size)| {
                let at = self.row_place(id, &key)?.at;
                Some(Seen { key, at, size })
            })
            .collect();
        let living = self.node(id).and_then(|node| node.living.as_ref());
        let showing = living.and_then(|living| living.showing.clone());
        let asked = showing
            .as_ref()
            .and_then(|key| now.iter().find(|row| row.key == *key));
        if let Some(row) = asked {
            self.show_place(id, row.place());
        } else {
            self.keep_in_place(id, &seen, &new);
        }
        // The rows around the one asked may be corrected still.
        let showing = showing.filter(|_| asked.is_none() || corrected);
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            living.showing = showing;
            living.seen = now;
        }
    }

    /// The rows of `id` may lie elsewhere in its content: moves the scroll by as much as the one
    /// that the person looks at moved, by whole pixels of the screen, as both are placed. At the
    /// content's start, what comes before the first row shows.
    fn keep_in_place(&mut self, id: ElementId, seen: &[Seen], new: &[Seen]) {
        let Some(Seen { key, at: from, .. }) = self.looked_at(id, seen, new).cloned() else {
            return;
        };
        let scale = f64::from(self.scale_of(id));
        let to = self.row_place(id, &key);
        if let (Some(to), Some(node)) = (to, self.node_mut(id)) {
            for (axis, (to, from)) in to.at.into_iter().zip(from).enumerate() {
                let by = crate::layout::whole(to * scale) - crate::layout::whole(from * scale);
                if by != 0.0 && node.scroll[axis] > 0.0 {
                    node.scroll[axis] = ((node.scroll[axis] * scale).round() + by) / scale;
                }
            }
        }
    }

    /// The row of `id` that the person looks at, and where it lay: the one that they are busy in
    /// while it shows, else the first that starts in view, else the first in view, of those `seen`;
    /// where none is, as after a jump, the first of those `new`.
    fn looked_at<'s>(&self, id: ElementId, seen: &'s [Seen], new: &'s [Seen]) -> Option<&'s Seen> {
        let view = self.node(id)?.scroll;
        let room = self.rows_room(id);
        // Still there: a row that left keeps nothing in place.
        let shows = |row: &&Seen| {
            (0..2).all(|axis| {
                row.at[axis] < view[axis] + f64::from(room[axis])
                    && row.at[axis] + row.size[axis] > view[axis]
            }) && self.row_place(id, &row.key).is_some()
        };
        let busy: Vec<&Key> = self
            .busy_rows(id)
            .into_iter()
            .filter_map(|row| Some(&self.node(row)?.key))
            .collect();
        let starts = |row: &&Seen| row.at[0] >= view[0] && row.at[1] >= view[1];
        let mut busy = seen.iter().filter(|row| busy.contains(&&row.key));
        busy.find(shows)
            .or_else(|| seen.iter().filter(shows).find(starts))
            .or_else(|| seen.iter().find(shows))
            .or_else(|| new.iter().rfind(|row| row.at[1] <= view[1]))
            .or(new.first())
    }

    /// The program gave the rows of `id` again: those that it built are where the person looked
    /// before it is asked which it wants.
    fn rows_given(&mut self, id: ElementId) {
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return;
        };
        let mut seen = std::mem::take(&mut living.seen);
        if seen.is_empty() {
            return;
        }
        if living.showing.is_none() {
            self.keep_in_place(id, &seen, &[]);
        }
        seen.retain_mut(|row| {
            let place = self.row_place(id, &row.key);
            if let Some(Place { at, .. }) = place {
                row.at = at;
            }
            place.is_some()
        });
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            living.seen = seen;
        }
    }

    /// Shows the row `key` of `id`, where its behaviour says that it lies, then again once its size
    /// is known.
    fn show_key(&mut self, id: ElementId, key: Key) {
        let Some(place) = self.row_place(id, &key) else {
            return;
        };
        let living = self.node(id).and_then(|node| node.living.as_ref());
        let known = living.and_then(|living| living.seen.iter().find(|row| row.key == key));
        let place = Place {
            size: known.map_or(place.size, |row| row.place().size),
            ..place
        };
        self.show_place(id, place);
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            living.showing = Some(key);
        }
        self.relay(id);
    }

    /// The person, or the program, scrolled `id` elsewhere: what was to be shown is no more.
    pub(super) fn shows_no_more(&mut self, id: ElementId) {
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            living.showing = None;
        }
    }

    /// Asks the builder of `id` again when it wants other rows than those built.
    pub(super) fn update_wanted(&mut self, id: ElementId) {
        let Some(wanted) = self.rows_wanted(id) else {
            return;
        };
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let builder = if node.built.is_some() {
            Some(id)
        } else {
            node.owner
        };
        let Some(living) = node.living.as_mut() else {
            return;
        };
        if living.rows_built == wanted {
            return;
        }
        if let Some(builder) = builder {
            self.ask_build(builder);
        }
    }

    /// The row that `at` lies in, with its behaviour of rows: the nearest, or the one of `list`.
    fn row_around(&self, at: ElementId, list: Option<ElementId>) -> Option<(ElementId, ElementId)> {
        let mut row = at;
        loop {
            let parent = self.node(row)?.parent?;
            let found = match list {
                Some(list) => parent == list,
                None => self.node(parent)?.element.kind.rows_table().is_some(),
            };
            if found {
                return Some((row, parent));
            }
            row = parent;
        }
    }

    /// The rows of `list`, a behaviour of rows, that a person is busy in: each holds the focus of
    /// its window, or what the pointer holds or drags. One that the person removed
    /// ([`Ui::let_go`]) is not.
    pub(super) fn busy_rows(&self, list: ElementId) -> Vec<ElementId> {
        let is_rows = |node: &Node| node.element.kind.rows_table().is_some();
        if !self.node(list).is_some_and(is_rows) {
            return Vec::new();
        }
        let input = self.interaction.of(self.input_target(list));
        let drag = input.drag.map(|(dragged, ..)| dragged);
        let mut rows = Vec::new();
        // A layer open from the row, too: what it shows would close under the person.
        let mut busy = vec![input.focus, input.captured, drag];
        for root in self.layers() {
            let held = self.node(root).and_then(|node| node.layer.as_ref());
            busy.push(held.and_then(|held| held.declared.and(held.owner)));
        }
        for at in busy.into_iter().flatten() {
            if let Some((row, _)) = self.row_around(at, Some(list))
                && !rows.contains(&row)
                && self.node(row).is_some_and(|node| !node.let_go)
            {
                rows.push(row);
            }
        }
        rows
    }

    /// `list` keeps rows for a person: each frame sees whether they are done.
    pub(super) fn hold(&mut self, list: ElementId) {
        if !self.behaviours.holding.contains(&list) {
            self.behaviours.holding.push(list);
        }
    }

    /// Lets go of the rows kept for a person who is done with them.
    fn settle_held(&mut self, t: TargetId) {
        for list in std::mem::take(&mut self.behaviours.holding) {
            match self.target_of(list) {
                None => continue,
                Some(on) if on != t => {
                    self.behaviours.holding.push(list);
                    continue;
                }
                Some(_) => {}
            }
            let busy = self.busy_rows(list);
            let done: Vec<ElementId> = self
                .children(list)
                .iter()
                .copied()
                .filter(|row| !busy.contains(row))
                .filter(|&row| self.node(row).is_some_and(|node| node.gone))
                .collect();
            for &row in &done {
                let Some((key, by)) = self.node(row).map(|node| (node.key.clone(), node.gone_by))
                else {
                    continue;
                };
                let by = self.acting().least(by);
                self.free_subtree(row);
                self.forget(row);
                if let Some(node) = self.node_mut(list) {
                    node.children.retain(|&child| child != row);
                }
                self.as_origin(by, |ui| {
                    ui.lend(list, By::Other, |behaviour, state, written, core| {
                        if let Some(table) = behaviour.0.kind().rows {
                            (table.dropped)(&*behaviour.0, state, written, &key);
                        }
                        ((), core)
                    });
                });
            }
            if !done.is_empty() {
                self.children_changed(list);
            }
            self.update_wanted(list);
            if !busy.is_empty() {
                self.behaviours.holding.push(list);
            }
        }
    }

    /// The person removed what the row around `id` shows: though they are busy in it, it goes at
    /// the next build that does not give it. Any other row that a build gives no more is kept until
    /// they are done, for who removed it, a sync or a filter, did not ask them.
    pub fn let_go(&mut self, id: ElementId) {
        if let Some((row, _)) = self.row_around(id, None)
            && let Some(node) = self.node_mut(row)
        {
            node.let_go = true;
            let drawn_on = node.drawn_on;
            self.changed_on(drawn_on);
        }
    }

    /// Whether `id` lies in a row that its builder gives no more, kept only for the person who is
    /// busy in it: what is committed there has no entry left to go to.
    pub fn is_gone(&self, id: ElementId) -> bool {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|at| self.node(at)) {
            if node.gone {
                return true;
            }
            at = node.parent;
        }
        false
    }

    /// The child `old` of `parent` is `new` from now on, an entry that a server numbered: it keeps
    /// all that it holds, and is found by its new key alone. Gives whether it is: not where another
    /// child is `new` already.
    pub fn rekey(&mut self, parent: ElementId, old: &Key, new: impl Into<Key>) -> bool {
        let new = new.into();
        let named = |ui: &Self, key: &Key| {
            let children = ui.children(parent).iter().copied();
            children
                .into_iter()
                .find(|&child| ui.node(child).is_some_and(|node| node.key == *key))
        };
        if named(self, &new).is_some() {
            tracing::warn!(%old, %new, "an entry takes a key that another has: it keeps its own");
            return false;
        }
        if let Some(child) = named(self, old)
            && let Some(node) = self.node_mut(child)
        {
            node.key = new.clone();
            self.mark_meaning(child);
        }
        if let Some(living) = self.node_mut(parent).and_then(|node| node.living.as_mut()) {
            for key in &mut living.rows_built {
                if key == old {
                    *key = new.clone();
                }
            }
        }
        self.lend(parent, By::Other, |behaviour, state, written, core| {
            if let Some(table) = behaviour.0.kind().rows {
                (table.renamed)(&*behaviour.0, state, written, old, &new);
            }
            ((), core)
        });
        true
    }

    /// Two children of `parent` have the key `key`: a message says so, once for each key.
    pub(super) fn tell_again(&mut self, parent: ElementId, key: &Key) {
        let told = (parent, key.clone());
        if !self.behaviours.told_again.contains(&told) {
            let path = self.path_text(parent).unwrap_or_default();
            tracing::warn!(%path, %key, "two siblings have one key: the second is shown under its rank");
            self.behaviours.told_again.push(told);
        }
    }

    /// `row` is the active one of `id`, which keeps the focus, as the command chosen in the list
    /// under a field of search: a screen reader reads it as if it had the focus, it is in the state
    /// `selected`, and it is scrolled into view at the next frame.
    pub fn set_active(&mut self, id: ElementId, row: Option<ElementId>) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let before = std::mem::replace(&mut node.active, row);
        if before != row {
            self.mark_meaning(id);
            for (each, selected) in [(before, false), (row, true)] {
                if let Some(each) = each.filter(|&each| self.node(each).is_some()) {
                    self.change_state(each, |state| state.selected = selected);
                }
            }
        }
        if let Some(row) = row {
            self.behaviours.to_show.push(row);
        }
    }

    /// Scrolls into view the active rows set since the last frame, laid out by now.
    pub(super) fn show_active(&mut self, t: TargetId) {
        for row in std::mem::take(&mut self.behaviours.to_show) {
            match self.target_of(row) {
                Some(on) if on == t => self.scroll_into_view(row),
                Some(_) => self.behaviours.to_show.push(row),
                None => {}
            }
        }
    }

    /// Scrolls `list` as little as it can so that `place`, in its content, shows whole.
    fn show_place(&mut self, list: ElementId, place: Place) {
        let Some(mut offset) = self.scrolled(list) else {
            return;
        };
        let room = self.rows_room(list).map(f64::from);
        let size = place.size.map(|side| f64::from(side.unwrap_or(0.0)));
        let along = place.at.into_iter().zip(size);
        for ((at, room), (start, size)) in offset.iter_mut().zip(room).zip(along) {
            if start < *at || size > room {
                *at = start;
            } else if start + size > *at + room {
                *at = start + size - room;
            }
        }
        self.scroll_far(list, offset);
    }

    /// Scrolls the row that holds the focus of `t` back into view if none of what has the focus
    /// shows; gives whether it did. The keys and the input method ask it before they
    /// reach it: nobody types in, nor presses, what they do not see.
    pub(super) fn bring_back(&mut self, t: TargetId) -> bool {
        let focus = self.interaction.of(t).focus;
        let Some((focus, (_, list))) =
            focus.and_then(|focus| Some((focus, self.row_around(focus, None)?)))
        else {
            return false;
        };
        let at = self.node(focus).map(|node| node.rect);
        let (Some(at), Some(node)) = (at, self.node(list)) else {
            return false;
        };
        let scale = self.scale_of(list);
        // The rows placed as they were last laid out, moved by the scroll asked since.
        let moved = Rect::new(
            at.x - (node.scroll[0] - node.laid_scroll[0]) as f32 * scale,
            at.y - (node.scroll[1] - node.laid_scroll[1]) as f32 * scale,
            at.width,
            at.height,
        );
        let view = node.content_box();
        let past = |start: f32, size: f32, view: f32, room: f32| {
            start < view && start + size <= view || start >= view + room
        };
        if !past(moved.x, moved.width, view.x, view.width)
            && !past(moved.y, moved.height, view.y, view.height)
        {
            return false;
        }
        // What no scroll brings back, out of the content or in a list of no height, takes its keys.
        let before = node.scroll;
        self.scroll_into_view(focus);
        self.scrolled(list) != Some(before)
    }
}
