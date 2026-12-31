//! The tree's side of a [behaviour](crate::behaviour): its state, lent to each call; what each call read, by
//! which it is made again; and what a call asked, done once it ended.

use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;

use super::bases::Known;
use super::live::Followed;
use super::{Element, ElementId, Kind, LayoutDirection, Node, Ui};
use crate::Rect;
use crate::action::{ActionKind, Origin};
use crate::behaviour::{
    Act, ActCx, AnyBehaviour, Ask, Behaviour, Core, DrawCx, Drawn, Event, Facts, GivenCx, Handled,
    InputCx, LaidCx, MeaningCx, Meant, MeasureCx, Measured, MountCx, Reads, Refused, Room,
    StateBox, with_bit,
};
use crate::display::Primitive;
use crate::host::TargetId;
use crate::input::Modifiers;
use crate::signals::graph::{At, By, Graph, Id, Rank, Reader, Work};
use crate::signals::{Given, Value};
use crate::style::{Display, Style};
use crate::theme::{Erased, KindRef};

mod check;

/// For how many rooms a measure is kept: a layout asks an element in a few.
const ROOMS: usize = 6;

/// What the interface keeps of its behaviours.
#[derive(Default)]
pub(super) struct Behaviours {
    /// The kinds that the program declared and those of the elements made.
    pub(super) kinds: Vec<Known>,
    /// Those that something changed for since their target's last frame, which looks at what they read.
    touched: Vec<ElementId>,
    /// An observer that nothing uses, for the next call that follows what it reads: most read no signal,
    /// and make none.
    spare: Cell<Option<Id>>,
    /// Whether each frame makes every call again beside itself, and compares.
    check: bool,
    /// For that check, those given another description that they kept nothing of, with the one before.
    unkept: Vec<(ElementId, AnyBehaviour)>,
    /// The tokens read that the themes were not read for, with where, by which element: told of once no call
    /// runs.
    unread: RefCell<Vec<(ElementId, Erased, At)>>,
    /// The state of the widget that this check tries, while one made for it is in its place: a panic leaves it
    /// here, for [`Ui::close`].
    aside: Option<StateBox>,
}

impl Behaviours {
    fn note_unread(&self, id: ElementId, tokens: impl Iterator<Item = (Erased, At)>) {
        for (token, place) in tokens {
            self.unread.borrow_mut().push((id, token, place));
        }
    }
}

/// What a call that may write a widget's state is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Call {
    /// The program gives a description.
    Given,
    /// Somebody uses it, by an input or an act.
    Heard,
    /// Something is taken from it.
    Ends,
}

/// What the tree keeps of an element's behaviour.
pub(crate) struct Living {
    state: StateBox,
    /// Who had it made, and so what it does by itself.
    by: Origin,
    /// Who wrote what its state holds and that it did not tell committed yet ([`Ui::note_writer`]): whose it is, if it tells it as something is [taken from it](Ui::tells_as_it_ends).
    wrote: By,
    /// Whether it told all of that committed: who writes next writes alone.
    settled: bool,
    /// Moves when the program gives another description, or when a call writes the state.
    version: u32,
    /// Whether it waits in [`Behaviours::touched`].
    touched: bool,
    /// Whether what it draws may have changed.
    pub(crate) redraw: bool,
    measured: Vec<(Room, Measured, Read)>,
    /// Whether a room was given up for another, which a layout may still count on.
    forgot_a_room: bool,
    laid: Option<Read>,
    drawn: Option<Read>,
    /// What it drew, from its box's top left corner.
    pub(crate) primitives: Drawn,
    meant: RefCell<Option<(Read, Rc<Meant>)>>,
    /// Whether it began or ceased to mean something since the last frame looked.
    turned: Cell<bool>,
    /// The style whose fonts it last laid a text out in, looked for among the interface's fonts then.
    wrote_in: Option<Arc<Style>>,
}

/// What a call that is made again as what it read changes read.
struct Read {
    reads: Reads,
    /// What follows the signals that it read, and holds what it made; none where it did neither.
    observer: Option<Id>,
    /// Whether one of these signals changed.
    stale: bool,
}

impl Read {
    fn new(reads: Reads, observer: Option<Id>) -> Self {
        Self {
            reads,
            observer,
            stale: false,
        }
    }

    fn holds(&self, now: &Facts) -> bool {
        !self.stale && self.reads.hold(now)
    }
}

impl Living {
    /// What each of its calls read, to change.
    fn reads(&mut self) -> impl Iterator<Item = &mut Read> {
        let measured = self.measured.iter_mut().map(|(_, _, read)| read);
        let meant = self.meant.get_mut().as_mut().map(|(read, _)| read);
        measured
            .chain(&mut self.laid)
            .chain(&mut self.drawn)
            .chain(meant)
    }

    fn wrote(&mut self) {
        self.version = self.version.wrapping_add(1);
    }
}

impl fmt::Debug for Living {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Living({})", self.version)
    }
}

/// How the signals that a call reads by their own `get` are followed.
enum Follows {
    /// The call is made again as they change, by what followed them before.
    Again(Option<Id>),
    /// The call is made once, or by the program's builds: it follows none, and a read is told.
    Never,
    /// The call answers something that was done, and wants them as they are.
    Now,
}

/// What a call left once it ended.
struct Called<R> {
    done: R,
    written: bool,
    asks: Vec<Ask>,
    reads: Reads,
    drawn: Drawn,
    observer: Option<Id>,
}

/// Runs `run`, a call of the element `id` whose kind was written at `made`, which `before` followed the
/// signals of; gives what follows them now.
fn follow<R>(
    graph: &Rc<Graph>,
    spare: &Cell<Option<Id>>,
    before: Option<Id>,
    (id, made, by): (ElementId, At, Origin),
    run: impl FnOnce() -> R,
) -> (R, Option<Id>) {
    let observer = {
        // Not of whoever a frame makes the call again for, whose all that it follows later would be.
        let _acts = graph.acts(by);
        graph.observer(before.or_else(|| spare.take()), Rank::Value, made)
    };
    graph.set_work(observer, Work::Element(id));
    let done = graph.observe_uncounted(observer, Some(id), run);
    if graph.follows_or_owns(observer) {
        return (done, Some(observer));
    }
    if let Some(other) = spare.replace(Some(observer)) {
        graph.leave(other);
    }
    (done, None)
}

impl Kind {
    /// Its behaviour, for an element that has one.
    pub(crate) fn behaviour(&self) -> Option<&AnyBehaviour> {
        match self {
            Self::Behaviour(behaviour) => Some(behaviour),
            _ => None,
        }
    }

    /// Whether what an element of this kind keeps holds for `other`: the same kind, and the same type of
    /// behaviour.
    pub(super) fn keeps_for(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Behaviour(behaviour), Self::Behaviour(other)) => behaviour.same_type(other),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

impl Node {
    /// What it draws, in pixels of the screen, each with the rectangle that it is cut to besides its clip:
    /// its box, then what its kind draws over it.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = (Cow<'_, Primitive>, Option<Rect>)> {
        let (x, y) = (self.rect.x, self.rect.y);
        let own = self.primitives.iter();
        let own = own.map(|(primitive, clip)| (Cow::Borrowed(primitive), *clip));
        // A behaviour draws from its box's corner, so that one that only moves is not asked again.
        let living = self.living.iter().flat_map(|living| &living.primitives);
        own.chain(living.map(move |(primitive, clip)| {
            let moved = primitive.clone().moved([x, y]);
            (Cow::Owned(moved), clip.map(|clip| clip.moved([x, y])))
        }))
    }
}

impl Ui {
    /// The world as a call of `node`'s reads it; none for a node without a behaviour.
    fn facts_of(&self, node: &Node, right_to_left: bool) -> Option<Facts> {
        let kind = node.element.kind.behaviour()?.kind();
        let (rect, content) = (node.rect, node.content_box());
        Some(Facts {
            version: node.living.as_ref().map_or(0, |living| living.version),
            kind,
            style: Arc::clone(&node.style),
            scale: self.laid_out_size(node.drawn_on).scale(),
            right_to_left,
            state: node.state,
            size: [rect.width, rect.height],
            content: Rect::new(
                content.x - rect.x,
                content.y - rect.y,
                content.width,
                content.height,
            ),
            tokens: Some(Rc::clone(&self.tokens)),
            reduced_motion: self.preferences.reduced_motion == Some(true),
        })
    }

    fn reads_right_to_left(&self, id: ElementId) -> bool {
        self.root_settings(id).map(|root| root.direction) == Some(LayoutDirection::RightToLeft)
    }

    fn facts(&self, id: ElementId) -> Option<Facts> {
        self.facts_of(self.node(id)?, self.reads_right_to_left(id))
    }

    /// Runs `run`, a call of the behaviour of `id`, or of `given`, the description that takes its place.
    fn call<R>(
        &mut self,
        id: ElementId,
        given: Option<&AnyBehaviour>,
        facts: Facts,
        follows: Follows,
        run: impl for<'c> FnOnce(&AnyBehaviour, &mut dyn Any, &mut bool, Core<'c>) -> (R, Core<'c>),
    ) -> Option<Called<R>> {
        let graph = Rc::clone(&self.lives.graph);
        let modifiers = self.interaction.of(self.input_target(id)).modifiers;
        let origin = self.acting();
        let (giver, held) = (self.giver(id), self.scope_of(id));
        let slot = self.slots.get_mut(id.index as usize)?;
        let node = (slot.generation == id.generation)
            .then_some(slot.node.as_mut())
            .flatten()?;
        let behaviour = given.or(node.element.kind.behaviour())?.clone();
        let living = node.living.as_mut()?;
        let core = Core::new(&mut self.fonts, &mut self.texts, facts, modifiers, origin);
        let mut written = false;
        let run = || run(&behaviour, &mut *living.state, &mut written, core);
        let mut scope = held;
        let mut within =
            |reader, run| graph.within_scope(&mut scope, reader, (giver, Some(id)), run);
        let ((done, core), observer) = match follows {
            Follows::Again(before) => {
                let of = (id, behaviour.kind().made, living.by);
                follow(&graph, &self.behaviours.spare, before, of, run)
            }
            Follows::Never => (within(Reader::Once, run), None),
            Follows::Now => (within(Reader::None, run), None),
        };
        if written {
            living.wrote();
        }
        let style = &node.style;
        let in_other_fonts = core.wrote_text
            && !(living.wrote_in.as_ref()).is_some_and(|before| Arc::ptr_eq(before, style));
        if in_other_fonts {
            living.wrote_in = Some(Arc::clone(style));
        }
        let Core {
            asks,
            mut reads,
            drawn,
            ..
        } = core;
        self.behaviours.note_unread(id, reads.ended());
        if let Some(scope) = scope
            && held != Some(scope)
        {
            self.keep_scope(id, scope);
        }
        if in_other_fonts {
            self.tell_behaviours_font(id);
        }
        self.tell_unread();
        Some(Called {
            done,
            written,
            asks,
            reads,
            drawn,
            observer,
        })
    }

    /// Makes the state of `id`, which the tree just took, where it has a behaviour.
    pub(super) fn mount(&mut self, id: ElementId) {
        let Some(behaviour) = self
            .node(id)
            .and_then(|node| node.element.kind.behaviour().cloned())
        else {
            return;
        };
        self.know_kind(behaviour.kind());
        // A call made before the first frame finds the properties of its kind's own, at rest.
        if !behaviour.kind().properties.is_empty() {
            let base = self.base_place(KindRef::Declared(behaviour.kind()));
            let own = self.bases[usize::from(base)].own.clone();
            let style = Style {
                own,
                ..Style::default()
            };
            self.node_mut(id).expect("just taken").style = Arc::new(style);
        }
        let Some(facts) = self.facts(id) else {
            return;
        };
        let origin = self.acting();
        let (graph, giver) = (Rc::clone(&self.lives.graph), self.giver(id));
        let modifiers = Modifiers::default();
        let core = Core::new(&mut self.fonts, &mut self.texts, facts, modifiers, origin);
        let mut cx = MountCx(core);
        let mut scope = None;
        let state = graph.within_scope(&mut scope, Reader::Once, (giver, Some(id)), || {
            behaviour.0.mount(&mut cx)
        });
        let asks = cx.0.asks;
        // Built in answer to the person too, what it holds at first is the program's.
        let wrote = By::PROGRAM.least(self.lives.graph.acts_now());
        self.node_mut(id).expect("just taken").living = Some(Box::new(Living {
            state,
            by: origin,
            wrote,
            settled: true,
            version: 0,
            touched: false,
            redraw: true,
            measured: Vec::new(),
            forgot_a_room: false,
            laid: None,
            drawn: None,
            primitives: Drawn::new(),
            meant: RefCell::new(None),
            turned: Cell::new(false),
            wrote_in: None,
        }));
        if let Some(scope) = scope {
            self.keep_scope(id, scope);
        }
        self.answer(id, asks, Call::Given);
    }

    /// Notes that something that the calls of `id` read may have changed, its states where its style did not:
    /// its target's next frame looks at what each read.
    pub(super) fn touch(&mut self, id: ElementId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let drawn_on = node.drawn_on;
        let Some(living) = node.living.as_mut() else {
            return;
        };
        living.redraw = true;
        if !std::mem::replace(&mut living.touched, true) {
            self.behaviours.touched.push(id);
        }
        self.changed_on(drawn_on);
    }

    /// The person asks for less motion, or no longer: what each behaviour read says whether it draws again.
    pub(super) fn behaviours_motion_changed(&mut self) {
        let of = |index| self.living_at(index);
        let living: Vec<ElementId> = (0..self.slots.len()).filter_map(of).collect();
        for id in living {
            self.touch(id);
        }
    }

    /// Tells of the tokens that calls read and that no list declared.
    fn tell_unread(&mut self) {
        for (id, token, place) in std::mem::take(self.behaviours.unread.get_mut()) {
            let persons = self.is_persons(id);
            self.tell_undeclared(std::iter::once((token, place)), persons);
        }
    }

    /// The description or the state of `id` changed, or a signal that it reads, because of who acts now.
    fn behaviour_changed(&mut self, id: ElementId) {
        self.note_agents_change(id);
        self.touch(id);
        self.mark_meaning(id);
    }

    /// Notes that the program gave `id` another description, which its element holds now.
    pub(super) fn description_changed(&mut self, id: ElementId) {
        if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
            living.wrote();
            self.behaviour_changed(id);
        }
    }

    /// Fonts were registered: every call of every behaviour is made again, since a text laid out in one tells of
    /// no font that it lacked.
    pub(super) fn behaviours_fonts_changed(&mut self) {
        let of = |index| self.living_at(index);
        let living: Vec<ElementId> = (0..self.slots.len()).filter_map(of).collect();
        for id in living {
            if let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) {
                living.wrote();
                living.wrote_in = None;
            }
            self.touch(id);
        }
    }

    /// A signal that `observer` follows for a call of `id` changed; gives whether it is one of these.
    pub(super) fn behaviours_signal_changed(&mut self, id: ElementId, observer: Id) -> bool {
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return false;
        };
        let Some(read) = living.reads().find(|read| read.observer == Some(observer)) else {
            return false;
        };
        read.stale = true;
        self.behaviour_changed(id);
        true
    }

    /// Lends the state of `id` to `run`, `what` the call is, which may write it, then does what it asked.
    fn lend<R>(
        &mut self,
        id: ElementId,
        given: Option<&AnyBehaviour>,
        follows: Follows,
        what: Call,
        run: impl for<'c> FnOnce(&AnyBehaviour, &mut dyn Any, &mut bool, Core<'c>) -> (R, Core<'c>),
    ) -> Option<R> {
        let facts = self.facts(id)?;
        let called = self.call(id, given, facts, follows, run)?;
        if called.written {
            self.behaviour_changed(id);
        }
        self.note_writer(id, what, called.written, &called.asks);
        self.answer(id, called.asks, what);
        Some(called.done)
    }

    /// Notes who wrote the state of `id`, if `call` did, and whether it `asks` to tell it committed. The
    /// person's stays theirs where the program writes beside them; an agent's, whoever does. A value that a
    /// guard then keeps from the program counts as told: whoever uses the widget next, seeing it, answers alone.
    fn note_writer(&mut self, id: ElementId, call: Call, written: bool, asks: &[Ask]) {
        let mut by = self.lives.graph.acts_now();
        if call == Call::Given {
            // Built in answer to the person too, a description is the program's.
            by = by.least(By::PROGRAM);
        }
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return;
        };
        // What it writes as something is taken from it is no use of it.
        let written = written || asks.iter().any(|ask| matches!(ask, Ask::Checked(_)));
        if written && call != Call::Ends {
            if living.settled || living.wrote.is_program() {
                living.wrote = by;
            } else if !by.is_program() {
                living.wrote = living.wrote.least(by);
            }
            // What a description gives, the program knows: it begins no value to tell.
            living.settled &= call == Call::Given;
        }
        if (asks.iter()).any(|ask| matches!(ask, Ask::Tell(ActionKind::Committed(_)))) {
            living.settled = true;
        }
    }

    /// Does what `call`, one of `id`, asked, in order.
    fn answer(&mut self, id: ElementId, asks: Vec<Ask>, call: Call) {
        let wrote =
            (self.node(id)).and_then(|node| node.living.as_ref().map(|living| living.wrote));
        for ask in asks {
            match ask {
                Ask::Checked(checked) => self.change_state(id, |state| state.checked = checked),
                Ask::State(bit, holds) => {
                    self.change_state(id, |state| state.own = with_bit(state.own, bit, holds));
                }
                Ask::Tell(kind) => match wrote.filter(|_| call == Call::Ends) {
                    Some(wrote) => self.tells_as_it_ends(id, kind, wrote),
                    None => self.queue(Some(id), kind),
                },
            }
        }
    }

    /// The program gives the behaviour of `id` a description, `given`, the one that it has or another.
    pub(super) fn give_behaviour(&mut self, id: ElementId, given: &AnyBehaviour) {
        let kept_nothing = self.lend(
            id,
            Some(given),
            Follows::Never,
            Call::Given,
            |given, state, written, core| {
                let mut cx = GivenCx(core);
                given.0.given(state, written, &mut cx);
                (cx.0.kept_nothing, cx.0)
            },
        );
        if self.behaviours.check && kept_nothing == Some(true) {
            self.note_unkept(id, given);
        }
    }

    /// Gives `event`, a person's, to the behaviour of `id`. What only tells that something ended always
    /// reaches it; nothing else does while it waits for the person ([`Ui::may_change`]).
    pub(super) fn behaviour_input(&mut self, id: ElementId, event: &Event<'_>) -> Handled {
        let ends = matches!(event, Event::PressLost | Event::FocusLost);
        if !ends && !self.may_change(id) {
            return Handled::No;
        }
        self.tell_box_again(id);
        let call = if ends { Call::Ends } else { Call::Heard };
        let handled = self.lend(
            id,
            None,
            Follows::Now,
            call,
            |behaviour, state, written, core| {
                let mut cx = InputCx(core);
                let handled = behaviour.0.input(state, written, event, &mut cx);
                (handled, cx.0)
            },
        );
        handled.unwrap_or(Handled::No)
    }

    /// Has the behaviour of `id` do `act`, which the caller checked that who asks may ask.
    pub(super) fn behaviour_act(&mut self, id: ElementId, act: &Act<'_>) -> Result<(), Refused> {
        self.tell_box_again(id);
        let done = self.lend(
            id,
            None,
            Follows::Now,
            Call::Heard,
            |behaviour, state, written, core| {
                let mut cx = ActCx(core);
                let done = behaviour.0.act(state, written, act, &mut cx);
                (done, cx.0)
            },
        );
        done.unwrap_or(Err(Refused::Unknown))
    }

    /// Gives `text` to the behaviour of `id`, if its kind takes a value; gives whether it took it.
    pub(super) fn give_behaviours_value(&mut self, id: ElementId, text: &str) -> bool {
        let kind = self.node(id).and_then(|node| node.element.kind.behaviour());
        kind.is_some_and(|behaviour| behaviour.kind().sets_value)
            && self.behaviour_act(id, &Act::SetValue(text)).is_ok()
    }

    /// The element at `index` in the arena, where it has a behaviour.
    pub(crate) fn living_at(&self, index: usize) -> Option<ElementId> {
        let slot = self.slots.get(index)?;
        slot.node.as_ref()?.living.as_ref()?;
        Some(ElementId {
            index: index as u32,
            generation: slot.generation,
        })
    }

    /// Whether `id` has a behaviour.
    pub(super) fn lives(&self, id: ElementId) -> bool {
        self.node(id).is_some_and(|node| node.living.is_some())
    }

    /// `x` and `y`, in pixels of the surface, from the top left corner of `id`'s box.
    pub(super) fn in_box(&self, id: ElementId, [x, y]: [f32; 2]) -> [f32; 2] {
        let rect = self.node(id).map(|node| node.rect).unwrap_or_default();
        [x - rect.x, y - rect.y]
    }

    /// What the behaviour of `id` means, kept until something that it read changes; none for another
    /// element.
    pub(super) fn meant(&self, id: ElementId) -> Option<Rc<Meant>> {
        let node = self.node(id)?;
        let living = node.living.as_ref()?;
        let (mut before, mut meant_something) = (None, None);
        if let Some((read, meant)) = &*living.meant.borrow() {
            // Its root is walked up to for a call that read its direction alone.
            let right_to_left = read
                .reads
                .direction()
                .is_some_and(|_| self.reads_right_to_left(id));
            if read.holds(&self.facts_of(node, right_to_left)?) {
                return Some(Rc::clone(meant));
            }
            before = read.observer;
            meant_something = Some(meant.role.is_some());
        }
        let (meant, read) = self.mean(id, self.facts(id)?, before)?;
        if meant_something.is_some_and(|before| before != meant.role.is_some()) {
            living.turned.set(true);
        }
        let meant = Rc::new(meant);
        *living.meant.borrow_mut() = Some((read, Rc::clone(&meant)));
        Some(meant)
    }

    /// Asks the behaviour of `id` what it means, `before` having followed the signals that it read.
    fn mean(&self, id: ElementId, facts: Facts, before: Option<Id>) -> Option<(Meant, Read)> {
        let node = self.node(id)?;
        let behaviour = node.element.kind.behaviour()?;
        let living = node.living.as_ref()?;
        let mut reads = Reads::new(facts);
        let of = (id, behaviour.kind().made, living.by);
        let spare = &self.behaviours.spare;
        let (meant, observer) = follow(&self.lives.graph, spare, before, of, || {
            let mut meant = Meant::default();
            let mut cx = MeaningCx {
                reads: &mut reads,
                meant: &mut meant,
            };
            behaviour.0.meaning(&*living.state, &mut cx);
            meant
        });
        self.behaviours.note_unread(id, reads.ended());
        Some((meant, Read::new(reads, observer)))
    }

    /// The size of the content of `id`'s behaviour in `room`, kept until something that it read changes.
    pub(crate) fn measure_behaviour(&mut self, id: ElementId, room: Room) -> Measured {
        let (Some(facts), Some(living)) = (
            self.facts(id),
            self.node(id).and_then(|node| node.living.as_ref()),
        ) else {
            return Measured::default();
        };
        let at = living.measured.iter().position(|(each, ..)| *each == room);
        let kept = at.map(|at| &living.measured[at]);
        if let Some((_, measured, read)) = kept
            && read.holds(&facts)
        {
            return *measured;
        }
        let before = kept.and_then(|(_, _, read)| read.observer);
        let Some((measured, read)) = self.measure(id, room, facts, before) else {
            return Measured::default();
        };
        let graph = Rc::clone(&self.lives.graph);
        let node = self.node_mut(id).expect("measured above");
        let living = node.living.as_mut().expect("measured above");
        match at {
            Some(at) => living.measured[at] = (room, measured, read),
            None => {
                if living.measured.len() == ROOMS {
                    let (_, _, given_up) = living.measured.remove(0);
                    if let Some(observer) = given_up.observer {
                        graph.leave(observer);
                    }
                    living.forgot_a_room = true;
                }
                living.measured.push((room, measured, read));
            }
        }
        measured
    }

    fn measure(
        &mut self,
        id: ElementId,
        room: Room,
        facts: Facts,
        before: Option<Id>,
    ) -> Option<(Measured, Read)> {
        let again = Follows::Again(before);
        let called = self.call(id, None, facts, again, |behaviour, state, _, core| {
            let mut cx = MeasureCx(core);
            let measured = behaviour.0.measure(state, room, &mut cx);
            (measured, cx.0)
        })?;
        // A layout takes lengths.
        let length = |side: f32| if side.is_finite() { side.max(0.0) } else { 0.0 };
        let measured = Measured::new(called.done.size.map(length));
        Some((measured, Read::new(called.reads, called.observer)))
    }

    /// Before `t`'s layout: measures again the behaviours touched, where something that a measure read
    /// changed; the layout starts again above those alone whose size did.
    pub(super) fn settle_behaviours(&mut self, t: TargetId) {
        // Of a meaning, asked since the last call.
        self.tell_unread();
        for id in std::mem::take(&mut self.behaviours.touched) {
            match self.target_of(id) {
                Some(on) if on != t => self.behaviours.touched.push(id),
                Some(_) => {
                    let node = self.node_mut(id).expect("on a target");
                    node.living.as_mut().expect("touched").touched = false;
                    // One hidden is laid out once it shows again.
                    if node.style.layout.display != Display::None {
                        self.settle_measure(id);
                        self.settle_meaning(id);
                    }
                }
                None => {}
            }
        }
    }

    /// Marks what `id` means changed for whoever reads it, where something that this call read changed, and
    /// what it lies in where it began or ceased to mean something.
    fn settle_meaning(&mut self, id: ElementId) {
        let kept = |ui: &Self| {
            let living = ui.node(id)?.living.as_ref()?;
            let kept = living.meant.borrow();
            kept.as_ref().map(|(_, meant)| Rc::clone(meant))
        };
        // Nobody asked: nobody holds what changed.
        let Some(before) = kept(self) else {
            return;
        };
        if self.meant(id).is_some_and(|now| now != before) {
            self.mark_meaning(id);
        }
        let living = self.node(id).and_then(|node| node.living.as_ref());
        if living.is_some_and(|living| living.turned.take()) {
            self.mark_meaning_above(id);
        }
    }

    fn settle_measure(&mut self, id: ElementId) {
        let Some(facts) = self.facts(id) else {
            return;
        };
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return;
        };
        let measured = &living.measured;
        if measured.iter().all(|(_, _, read)| read.holds(&facts)) {
            return;
        }
        let rooms: Vec<(Room, Measured)> = measured
            .iter()
            .map(|&(room, measured, _)| (room, measured))
            .collect();
        let mut same = !std::mem::take(&mut living.forgot_a_room);
        for (room, before) in rooms {
            same &= self.measure_behaviour(id, room) == before;
        }
        if !same {
            self.mark_layout(id);
        }
    }

    /// Tells the behaviour of `id` its box, where what that call read changed since: because of the agent
    /// that changed something in the same root, or else for the program itself.
    fn tell_box(&mut self, id: ElementId) {
        let Some(facts) = self.facts(id) else {
            return;
        };
        let Some(living) = self.node(id).and_then(|node| node.living.as_ref()) else {
            return;
        };
        if living.laid.as_ref().is_some_and(|read| read.holds(&facts)) {
            return;
        }
        let before = living.laid.as_ref().and_then(|read| read.observer);
        let by = self.changed_because_of(self.input_target(id), id);
        self.as_caused_by(by, |ui| {
            let again = Follows::Again(before);
            let Some(called) = ui.lay_out(id, facts, again) else {
                return;
            };
            let node = ui.node_mut(id).expect("told above");
            let living = node.living.as_mut().expect("told above");
            let mut read = Read::new(called.reads, called.observer);
            // What it wrote, it knows.
            read.reads.wrote(living.version);
            living.laid = Some(read);
            if called.written {
                ui.behaviour_changed(id);
            }
        });
    }

    fn lay_out(&mut self, id: ElementId, facts: Facts, follows: Follows) -> Option<Called<()>> {
        self.call(
            id,
            None,
            facts,
            follows,
            |behaviour, state, written, core| {
                let mut cx = LaidCx(core);
                behaviour.0.laid_out(state, written, &mut cx);
                ((), cx.0)
            },
        )
    }

    /// The same between two frames, for one that a frame told its box.
    fn tell_box_again(&mut self, id: ElementId) {
        let living = self.node(id).and_then(|node| node.living.as_ref());
        if living.is_some_and(|living| living.laid.is_some()) {
            self.tell_box(id);
        }
    }

    /// Draws the behaviour of `id`, if it has one, again if something that it read changed, its box told first;
    /// gives whether it did. One hidden, by itself or by what holds it, is asked once it shows again.
    pub(crate) fn draw_behaviour(&mut self, id: ElementId) -> bool {
        if !self.lives(id) || !self.shows(id) {
            return false;
        }
        self.tell_box(id);
        let Some(facts) = self.facts(id) else {
            return false;
        };
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return false;
        };
        living.redraw = false;
        if living.drawn.as_ref().is_some_and(|read| read.holds(&facts)) {
            return false;
        }
        let before = living.drawn.as_ref().and_then(|read| read.observer);
        let Some((primitives, read)) = self.draw(id, facts, before) else {
            return false;
        };
        let node = self.node_mut(id).expect("drawn above");
        let living = node.living.as_mut().expect("drawn above");
        (living.primitives, living.drawn) = (primitives, Some(read));
        true
    }

    fn draw(&mut self, id: ElementId, facts: Facts, before: Option<Id>) -> Option<(Drawn, Read)> {
        let again = Follows::Again(before);
        let called = self.call(id, None, facts, again, |behaviour, state, _, core| {
            let mut cx = DrawCx(core);
            behaviour.0.draw(state, &mut cx);
            ((), cx.0)
        })?;
        Some((called.drawn, Read::new(called.reads, called.observer)))
    }

    /// The roots of `t` that hold a behaviour which changed as `t`'s frame told it its box, and waits for the
    /// next.
    pub(super) fn behaviours_waiting(&self, t: TargetId) -> Vec<ElementId> {
        let touched = self.behaviours.touched.iter();
        let on = touched.filter(|&&id| self.target_of(id) == Some(t));
        on.filter_map(|&id| self.root_of(id)).collect()
    }

    /// The behaviour of `node`, which goes, is told so, and `node` given back: what it tells the program names
    /// `id`, which no longer exists, and comes of who had it go. The node is in its place for that call, where
    /// a panic leaves it for [`Ui::close`]: dropped as the panic unwinds, its state could throw a second one.
    pub(super) fn unmount(&mut self, id: ElementId, node: Node) -> Node {
        if node.living.is_none() {
            return node;
        }
        let facts = self.facts_of(&node, false).expect("it lives");
        let origin = self.acting();
        let graph = Rc::clone(&self.lives.graph);
        let place = id.index as usize;
        let there = self.slots[place].node.insert(node);
        let behaviour = there.element.kind.behaviour().expect("it lives").clone();
        let living = there.living.as_mut().expect("asked above");
        let modifiers = Modifiers::default();
        let core = Core::new(&mut self.fonts, &mut self.texts, facts, modifiers, origin);
        let mut cx = ActCx(core);
        // What it makes now lasts no longer than the call.
        graph.within_scope(&mut None, Reader::None, (Id::NONE, None), || {
            behaviour.0.unmount(&mut *living.state, &mut cx);
        });
        let (asks, wrote) = (cx.0.asks, living.wrote);
        for observer in living.reads().filter_map(|read| read.observer) {
            graph.leave(observer);
        }
        let node = self.slots[place].node.take().expect("put there above");
        for ask in asks {
            if let Ask::Tell(kind @ (ActionKind::Changed(_) | ActionKind::Committed(_))) = ask {
                self.tells_as_it_ends(id, kind, wrote);
            }
        }
        node
    }
}

/// The values of a behaviour's description, as the program gives them ([`Element::behaviour`]).
pub struct Values<B> {
    description: B,
    follows: Vec<Followed>,
}

impl<B: fmt::Debug> fmt::Debug for Values<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Values")
            .field("description", &self.description)
            .field("follows", &self.follows.len())
            .finish()
    }
}

impl<B: Behaviour> Values<B> {
    /// `put` writes `value` in the description: the value itself, or what a closure gives each time that a
    /// [signal](crate::signals) which it reads changes, or a [`LiveValue`](crate::live::LiveValue), read as
    /// the element is drawn.
    #[must_use]
    pub fn give<T: 'static, M>(mut self, value: impl Given<T, M>, put: fn(&mut B, T)) -> Self {
        let into = move |kind: &mut Kind, value: T| {
            if let Kind::Behaviour(behaviour) = kind
                && let Some(description) = behaviour.description_mut::<B>()
            {
                put(description, value);
            }
        };
        match value.value() {
            Value::Still(value) => put(&mut self.description, value),
            Value::Follows(value) => {
                let give = move |kind: &mut Kind| into(kind, value());
                self.follows.push(Followed::Kind(Rc::new(give)));
            }
            Value::Live(value, of) => self.follows.push(Followed::Live {
                value,
                put: Rc::new(move |kind, given| into(kind, of(given))),
            }),
        }
        self
    }
}

impl Element {
    /// An element whose widget is `description`, a [behaviour](crate::behaviour) of any crate's; `give`
    /// gives it the values that may follow [signals](crate::signals), those that the function which makes
    /// the widget takes as [`Given`].
    ///
    /// ```
    /// use uwui::behaviour::{Behaviour, DrawCx, KindSpec, MeaningCx, MountCx, World};
    /// use uwui::signals::Given;
    /// use uwui::text::TextBounds;
    /// use uwui::behaviour::LayOut;
    /// use uwui::theme::CANVAS_TEXT;
    /// use uwui::tree::{Element, Role};
    /// # use uwui::behaviour::StyleLeaf;
    ///
    /// #[derive(Clone, Debug, Default, PartialEq)]
    /// struct Title {
    ///     text: String,
    /// }
    ///
    /// static TITLE: KindSpec =
    ///     KindSpec::new("songs.title").reads(&[StyleLeaf::color("text", CANVAS_TEXT)]);
    ///
    /// /// A title of `text`, a text or a closure that gives one.
    /// #[track_caller]
    /// fn title<M>(text: impl Given<String, M>) -> Element {
    ///     Element::behaviour(Title::default(), |values| {
    ///         values.give(text, |title, text| title.text = text)
    ///     })
    /// }
    ///
    /// impl Behaviour for Title {
    ///     type State = ();
    ///     const KIND: &'static KindSpec = &TITLE;
    ///
    ///     fn mount(&self, _: &mut MountCx<'_>) {}
    ///
    ///     fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
    ///         let layout = cx.lay_out_own(&self.text, TextBounds::default());
    ///         let color = cx.text_look().color;
    ///         cx.text([0.0, 0.0], layout, color);
    ///     }
    ///
    ///     fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
    ///         cx.role(Role::Label);
    ///         cx.name(&self.text);
    ///     }
    /// }
    ///
    /// let still = title("Songs");
    /// # let _ = still;
    /// ```
    #[track_caller]
    pub fn behaviour<B: Behaviour>(
        description: B,
        give: impl FnOnce(Values<B>) -> Values<B>,
    ) -> Self {
        let made = Location::caller();
        let values = give(Values {
            description,
            follows: Vec::new(),
        });
        let mut element = Self::of(Kind::Behaviour(AnyBehaviour::new(values.description)));
        for value in values.follows {
            element.follow_at(made, value);
        }
        element
    }
}
