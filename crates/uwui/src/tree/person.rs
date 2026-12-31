//! The person's roots and the origin of actions
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
//!
//! A root of the person's alone ([`RootSettings::person`]), the prompt that asks the person whether
//! an agent may drive the program, or the mark that names the agents attached, stands above the
//! program's roots on its target. No agent reaches it: no action of an agent's acts on it or
//! moves the focus into it, and `uwui::agents` neither lists it, nor finds it at a pixel, nor waits
//! on it, nor captures it, nor reads its style. A press reaches none of its elements in the half
//! second after its first frame, nor after its window takes the focus, and a press begun then acts
//! at no release, so that a click or a key meant for what stood there before answers nothing. What
//! takes a right away from an agent, in the mark, acts at the very click that brings the window
//! forward: it waits again only where it has just moved, as a row above it went
//! (`docs/adr/0360-the-person-chooses-look-or-act-a-lowering-kept-with-the-grant-a-detach-for-the-run-the-played-game-follows.md`).

use std::rc::Rc;
use std::time::Duration;

use super::{ElementId, RootSettings, Ui};
use crate::action::{Action, ActionKind, FieldValue, Origin};
use crate::host::TargetId;
use crate::problem::{Cause, Problem};
use crate::rect::Rect;
use crate::signals::graph::By;
use crate::time::Instant;

/// How long a person's root takes no action once its first frame shows it, or its window takes
/// the focus: longer than a click or a key already on its way, short enough not to keep the person
/// waiting. What takes a right away from an agent, in the mark, does not wait for the focus, and
/// waits again where it moved.
pub const PERSON_ROOT_DELAY: Duration = Duration::from_millis(500);

/// A person's root that stands.
#[derive(Debug)]
struct PersonRoot {
    root: ElementId,
    /// The time from which its elements take actions; none until its target's next frame.
    from: Option<Instant>,
    /// Whether its last frame showed its controls disabled, a prompt's that waits.
    shown_waiting: bool,
    /// The controls that wait with it, disabled until then.
    greyed: Vec<ElementId>,
    /// Its elements that take a right away from an agent, which the window's focus does not make
    /// wait.
    takes_away: Vec<TakesAway>,
    /// Whether it shows other things since its last frame, which may move those.
    changed: bool,
}

/// An element of a person's root that takes a right away from an agent.
#[derive(Debug)]
struct TakesAway {
    element: ElementId,
    /// Where the last frame showed it, so that a click meant for what stood there before a change
    /// takes nothing from the agent whose row took its place.
    rect: Rect,
    /// The time from which it takes actions, half a second after the frame that showed it first,
    /// or elsewhere than before a change; none until then.
    from: Option<Instant>,
}

/// The person's roots that stand.
#[derive(Debug, Default)]
pub(super) struct PersonRoots {
    roots: Vec<PersonRoot>,
    /// The person's actions on these roots, which the host takes ([`Ui::take_person_actions`]),
    /// never the program.
    actions: Vec<Action>,
    /// The elements of the program's that ask something of the person alone.
    guards: Vec<Guard>,
}

/// An element that asks something of the person alone ([`Element::guarded`](super::Element::guarded)).
#[derive(Clone, Debug)]
struct Guard {
    element: ElementId,
    /// Where its target's last frame showed it.
    rect: Rect,
    /// The time from which the person's presses act on what it holds; none until a frame shows it
    /// with what it asks now.
    from: Option<Instant>,
    /// What lay over it in its target's last frame: once that goes or uncovers more of it, the next
    /// key or click may still be meant for that.
    covered: Covered,
    /// The time from which a press of the pointer on the element itself acts, once a layer that it
    /// holds uncovered it or was pressed over it. What the layers hold does not wait for it: the
    /// person is at work there.
    uncovered: Option<Instant>,
    /// What does not wait with the rest of it.
    spared: Option<Spared>,
}

/// What led to a layer that closed ([`Ui::led_to`]): the person goes on there, while what lies beside it
/// waits for half a second.
#[derive(Clone, Debug)]
struct Spared {
    led: Vec<ElementId>,
    /// The time from which what it holds takes actions: what the guard said before.
    from: Instant,
}

impl Guard {
    /// Takes no action before `until`, what was spared before included.
    fn wait(&mut self, until: Instant) {
        self.from = self.from.map(|from| until.max(from));
        self.spared = None;
    }
}

/// What lies over a guarded element: a modal root, wherever it stands, and the boxes of it that the
/// other roots above its own hide, together: those of the layers that it holds, and the others.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Covered {
    modal: bool,
    by_others: Rect,
    by_own: Rect,
}

/// An action that waits for the program, and who caused what is done of it: who did it, or an agent that
/// had the field go in which the person had typed.
pub(super) struct Queued {
    pub(super) action: Action,
    pub(super) by: By,
}

impl Ui {
    /// Adds a root of the person's alone of `element` on `target`, modal or not, named `key` in
    /// paths, as [`Ui::add_root`] says: the host's prompt, or its mark
    /// (`uwui::agents::consent`).
    #[cfg(feature = "unstable-agents")]
    pub(crate) fn add_person_root(
        &mut self,
        key: &str,
        modal: bool,
        target: TargetId,
        element: super::Element,
    ) -> ElementId {
        let settings = RootSettings {
            modal,
            person: true,
            ..RootSettings::on(target)
        };
        self.add_root_element(super::Key::from(key), settings, element)
    }

    /// Tells that `element`, or else a shortcut, runs the action `name`, which the program does not declare
    /// so.
    pub(super) fn tell_undeclared_action(&mut self, name: &str, element: Option<ElementId>) {
        let persons = element.is_some_and(|id| self.is_persons(id));
        let actions = &self.interaction.actions_declared;
        let tell = || {
            Problem::new(match element {
                Some(_) => actions.runs_nothing(name),
                None => actions.chord_runs_nothing(name),
            })
        };
        self.problems
            .tell(Cause::Action(name.to_owned()), persons, tell);
    }

    /// Queues the action `kind` on `element`, done by the origin of what the interface does now
    /// ([`Action::origin`]): left out for an element of a person's root that an agent reaches, or
    /// that takes no action yet ([`PERSON_ROOT_DELAY`]), and for an action to run that the program
    /// does not declare, or that asks the person and that an agent runs, by whatever way it came
    /// ([`Ui::may_run`]).
    pub(super) fn queue(&mut self, element: Option<ElementId>, kind: ActionKind) {
        let origin = self.acting();
        if let ActionKind::Run(call) = &kind
            && !self.may_run(call, origin)
        {
            if origin.is_agent() {
                tracing::warn!(
                    action = call.name(),
                    "an agent's action left out: the program declares none such, or it is the \
                     person's alone"
                );
            } else {
                let name = call.name().to_owned();
                self.tell_undeclared_action(&name, element);
            }
            return;
        }
        if matches!(kind, ActionKind::Changed(_) | ActionKind::Committed(_)) {
            self.palette_searched_by(element, origin);
        }
        // A choice among segments is the act of the one chosen.
        let chosen = match (element, &kind) {
            (
                Some(bar),
                ActionKind::Changed(FieldValue::Chosen(place))
                | ActionKind::Committed(FieldValue::Chosen(place)),
            ) => self.children(bar).get(*place).copied(),
            _ => None,
        };
        if chosen
            .or(element)
            .is_some_and(|id| !self.takes_action(id, origin))
        {
            return;
        }
        let action = Action {
            element,
            kind,
            origin,
        };
        self.push_action(action);
    }

    /// Has `action`, of who acts now, wait for the program, or for the host on a root of the person's.
    fn push_action(&mut self, action: Action) {
        if action.element.is_some_and(|id| self.is_persons(id)) {
            self.persons.actions.push(action);
        } else {
            let by = self.lives.graph.acts_now();
            self.interaction.actions.push(Queued { action, by });
        }
    }

    /// Queues what `id`, a widget, tells as its press, its focus or itself is taken away: the act of who
    /// `wrote` what it held, whoever takes it; what the program does of it comes of who took it too, as with a
    /// field ([`Ui::commits_as_it_goes`]). A value committed is held to what who wrote it may do there now, and
    /// on a root of the person's, whose host is told no cause, an agent has none told. One that changed is
    /// always told: the program would keep another than the widget shows.
    pub(super) fn tells_as_it_ends(&mut self, id: ElementId, kind: ActionKind, wrote: By) {
        let (before, by) = (self.interaction.actions.len(), self.lives.graph.acts_now());
        let hastened = self.lives.graph.an_agent_acts() && self.is_persons(id);
        self.as_caused_by(wrote, |ui| {
            let origin = ui.acting();
            if matches!(kind, ActionKind::Changed(_)) {
                let element = Some(id);
                ui.push_action(Action {
                    element,
                    kind,
                    origin,
                });
            } else if !hastened {
                ui.queue(Some(id), kind);
            }
        });
        self.come_of(before, by);
    }

    /// The person's actions on the person's roots, the prompt's answer and the mark's choices,
    /// in the order they came, taken: the host's alone, which [`Ui::take_actions`] never gives
    /// the program
    /// (`docs/adr/0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md`).
    pub fn take_person_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.persons.actions)
    }

    /// Does `act` as `origin` did it: every action that it queues carries that origin, and an
    /// agent's moves no focus from what is the person's alone, nor chooses in the palette what the
    /// person's next key would run. What it opens, a menu or a dialog, takes no focus, frames later
    /// too: an agent gives it by asking it of an element ([`Ui::set_focus`]).
    ///
    /// A program that runs an action for an agent ([`Action::origin`]) does so within it whatever it
    /// does to its interface: opening the palette, a dialog, giving the focus. `act` is given the
    /// interface alone: a program whose methods hold it passes them the origin, for each to use here,
    /// and keeps it with what it does at a later frame.
    pub fn as_origin<R>(&mut self, origin: Origin, act: impl FnOnce(&mut Self) -> R) -> R {
        let _acts = Rc::clone(&self.lives.graph).acts_within(origin);
        act(self)
    }

    /// The same, whatever runs now: what the interface gives back, or runs, is that one's alone.
    pub(super) fn as_given_by<R>(&mut self, by: Origin, act: impl FnOnce(&mut Self) -> R) -> R {
        let _acts = Rc::clone(&self.lives.graph).acts(by);
        act(self)
    }

    /// The same, for what comes of an action that waited.
    pub(super) fn as_caused_by<R>(&mut self, by: By, act: impl FnOnce(&mut Self) -> R) -> R {
        let _acts = Rc::clone(&self.lives.graph).acts_by(by);
        act(self)
    }

    /// Does `act` because of the agent that `by` tells, or of who acts now where it tells none.
    pub(super) fn because_of<R>(&mut self, by: Option<By>, act: impl FnOnce(&mut Self) -> R) -> R {
        let _acts = by.map(|by| Rc::clone(&self.lives.graph).acts_by(by));
        act(self)
    }

    /// Of the actions that wait, those after the first `before` come of what `by` caused too, but where it
    /// is the program, which answers the person.
    pub(super) fn come_of(&mut self, before: usize, by: By) {
        if !by.is_program() {
            for queued in self.interaction.actions.iter_mut().skip(before) {
                queued.by = queued.by.least(by);
            }
        }
    }

    /// Queues that `id`, a field taken away in which the person had typed, commits `value`: theirs, whatever
    /// has the field go, but what its handler does comes of that too.
    pub(super) fn commits_as_it_goes(&mut self, id: ElementId, value: FieldValue) {
        let (before, by) = (self.interaction.actions.len(), self.lives.graph.acts_now());
        self.as_given_by(Origin::Person, |ui| {
            ui.queue(Some(id), ActionKind::Committed(value));
        });
        self.come_of(before, by);
    }

    /// Runs `build`, where the host's own code adds a root or a layer: in answer to whoever it heard.
    pub(super) fn as_host<R>(&mut self, build: impl FnOnce(&mut Self) -> R) -> R {
        let _acts = Rc::clone(&self.lives.graph).acts_for_host();
        build(self)
    }

    /// Who acts on the interface now: the person, but while what an agent or the program caused runs.
    pub(super) fn acting(&self) -> Origin {
        self.lives.graph.actor()
    }

    /// Queues that `id`, a field, commits `value`: the person's, who alone leaves one half typed, whatever
    /// the program does then of itself.
    pub(super) fn commits(&mut self, id: ElementId, value: FieldValue) {
        let by = match self.acting() {
            Origin::Program => Origin::Person,
            by => by,
        };
        self.as_given_by(by, |ui| {
            ui.queue(Some(id), ActionKind::Committed(value));
        });
    }

    /// Someone types in a field: where it is the person, what they started before answers them no more.
    pub(super) fn typed(&self) {
        if self.acting() == Origin::Person {
            self.lives.graph.person_typed();
        }
    }

    /// Whether an action of `origin` reaches `id`: any element that is not the person's alone; one
    /// of a person's root, or under a guarded element ([`Element::guarded`](super::Element::guarded)),
    /// for the person, once its half second has passed, which the window's focus does not count
    /// again for one of a root that takes a right away.
    pub(super) fn takes_action(&self, id: ElementId, origin: Origin) -> bool {
        let mut guards = self.guards_of(id).peekable();
        if guards.peek().is_some() {
            let acts = |guard: &Guard| {
                let spared = guard.spared.as_ref().filter(|spared| {
                    let mut led = self.led_to(id).into_iter();
                    led.any(|each| spared.led.contains(&each))
                });
                let from = spared.map(|spared| spared.from).or(guard.from);
                from.is_some_and(|from| self.now >= from)
            };
            return !origin.is_agent() && guards.all(acts);
        }
        let Some(root) = self.person_root_of(id) else {
            return !origin.is_agent() || !self.opener_gone(id);
        };
        let takes_away = root.takes_away.iter().find(|each| each.element == id);
        let from = takes_away.map_or(root.from, |each| each.from);
        !origin.is_agent() && from.is_some_and(|from| self.now >= from)
    }

    /// Whether an agent may give `id` the focus: any element but those of a person's root, those
    /// guarded, and those of a layer about to close.
    pub(super) fn agent_reaches(&self, id: ElementId) -> bool {
        !self.acting().is_agent() || !self.kept_from_agents(id)
    }

    /// Whether no agent acts on `id`: it lies in a person's root or is guarded, or in a layer that is
    /// about to close, which may have been guarded.
    pub(crate) fn kept_from_agents(&self, id: ElementId) -> bool {
        self.is_persons(id) || self.is_guarded(id) || self.opener_gone(id)
    }

    /// Whether `id` lies in a layer whose opener is gone, which the next frame closes: nothing says
    /// any more whether a guard held it, so that no agent acts there.
    pub(crate) fn opener_gone(&self, id: ElementId) -> bool {
        let last = self.holding(id).last();
        last.and_then(|(_, node)| node.layer.as_ref())
            .is_some_and(|held| self.node(held.layer.place.anchor()).is_none())
    }

    /// Whether a press of the pointer on `id` may be meant for a layer that the guarded element
    /// holding `id` opened, and that lay there less than half a second ago.
    fn just_uncovered(&self, id: ElementId) -> bool {
        self.guards_of(id).any(|guard| {
            guard.uncovered.is_some_and(|from| self.now < from)
                && self.root_of(guard.element) == self.root_of(id)
        })
    }

    /// Whether the pointer's press, or its wheel, on `id` acts now: neither before its half second
    /// passed, nor just after a layer that it holds uncovered it.
    pub(super) fn takes_pointer_now(&self, id: ElementId) -> bool {
        self.may_change(id) && !self.just_uncovered(id)
    }

    /// Whether what the origin of what the interface does now asks of `id` is allowed
    /// ([`Ui::takes_action`]): a control asks it before it writes what it holds, so that nothing
    /// shows what the program is never told.
    pub(super) fn may_change(&self, id: ElementId) -> bool {
        self.takes_action(id, self.acting())
    }

    /// Whether `id` is guarded, or lies under an element that is, in the layers that stand beside
    /// or over it too ([`Element::guarded`](super::Element::guarded)): no agent acts on it.
    pub fn is_guarded(&self, id: ElementId) -> bool {
        self.guards_of(id).next().is_some()
    }

    /// The guards that `id` waits for: that of the nearest guarded element, its own or one that
    /// [holds it](Ui::holding), and, below it, those that only the action that an element runs asks
    /// for: these make no zone.
    fn guards_of(&self, id: ElementId) -> impl Iterator<Item = &Guard> {
        // Most interfaces guard nothing: no walk to the root then.
        let guards = &self.persons.guards;
        let mut holding = (!guards.is_empty()).then(|| self.holding(id));
        std::iter::from_fn(move || {
            let (guard, zone) = holding.as_mut()?.find_map(|(id, node)| {
                let guard = guards.iter().find(|each| each.element == id)?;
                Some((guard, node.element.guard.is_some()))
            })?;
            if zone {
                holding = None;
            }
            Some(guard)
        })
    }

    /// `id`, then what holds it, up to a root: its parents, and, from a layer's root, what the layer
    /// stands beside or over, which closes it as it goes.
    pub(super) fn holding(&self, id: ElementId) -> impl Iterator<Item = (ElementId, &super::Node)> {
        let mut at = Some(id);
        // Two layers placed over each other close at the next frame: until then, no walk goes round
        // them for ever.
        let mut layers = self.roots.len();
        std::iter::from_fn(move || {
            let id = at?;
            let node = self.node(id)?;
            at = node.parent.or_else(|| {
                let held = node.layer.as_ref()?;
                layers = layers.checked_sub(1)?;
                Some(held.layer.place.anchor())
            });
            Some((id, node))
        })
    }

    /// What `element` asks of the person alone: its own answer ([`Element::guarded`]), the action
    /// that its press runs, if that asks the person, or both, another where either changes. Without agents to keep out, an action guards
    /// nothing: its half second would only slow the person down.
    ///
    /// [`Element::guarded`]: super::Element::guarded
    pub(super) fn asked_by(&self, element: &super::Element) -> Option<u64> {
        let action = || {
            let call = element.runs.as_ref()?;
            (cfg!(feature = "unstable-agents") && !self.agents_run(call))
                .then(|| call.number_of_answer())
        };
        match (element.guard, action()) {
            (Some(own), Some(action)) => {
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut both = DefaultHasher::new();
                (own, action).hash(&mut both);
                Some(both.finish())
            }
            (own, action) => own.or(action),
        }
    }

    /// `id` asks `answer` of the person alone, or nothing: it takes no action until the next frame
    /// of its target, then for half a second.
    pub(super) fn guard_given(&mut self, id: ElementId, answer: Option<u64>) {
        self.note_agents_change(id);
        let at = self
            .persons
            .guards
            .iter()
            .position(|each| each.element == id);
        match (at, answer) {
            (Some(at), Some(_)) => {
                self.persons.guards[at].from = None;
                self.persons.guards[at].spared = None;
                self.drop_press_in(id);
                // Its half second starts at a frame, which nothing else may ask for.
                self.mark_paint(id);
            }
            (Some(at), None) => {
                self.persons.guards.swap_remove(at);
            }
            (None, Some(_)) => {
                self.persons.guards.push(Guard {
                    element: id,
                    rect: Rect::default(),
                    from: None,
                    covered: Covered::default(),
                    uncovered: None,
                    spared: None,
                });
                self.mark_paint(id);
            }
            (None, None) => {}
        }
    }

    /// Lets go of a press of the pointer held on what `guard`, a guarded element, holds: begun for
    /// what it asked before, it acts at no release, nor drops what it dragged.
    fn drop_press_in(&mut self, guard: ElementId) {
        let Some(t) = self.target_of(guard) else {
            return;
        };
        let holds = |&held: &ElementId| self.guards_of(held).any(|each| each.element == guard);
        let input = self.interaction.of(t);
        let held = input.captured.filter(holds);
        if input.drag.is_some_and(|(source, ..)| holds(&source)) {
            self.interaction.of_mut(t).drag = None;
        }
        if let Some(held) = held {
            self.interaction.of_mut(t).captured = None;
            self.change_state(held, |state| state.pressed = false);
        }
        // At once: the next frame no longer knows who had it dropped.
        self.settle_behaviours_press(t);
    }

    /// Whether a key held, whose press repeats, does nothing on `id`: on what asks something of the
    /// person alone, a key pressed for what was there before would act as its half second ends.
    pub(super) fn ignores_repeats(&self, id: ElementId) -> bool {
        self.is_persons(id) || self.is_guarded(id)
    }

    /// A press came at `x` and `y` on `t`: a guarded element that lies there under something else,
    /// a layer or another root, takes no action for half a second, since the second click of a double
    /// click would reach it once what covered it went; under a layer that it holds, no press of the
    /// pointer alone.
    pub(super) fn guards_pressed_over(&mut self, t: TargetId, [x, y]: [f32; 2]) {
        if self.persons.guards.is_empty() {
            return;
        }
        let pressed = self.element_at(t, x, y);
        let again = self.now + PERSON_ROOT_DELAY;
        for at in 0..self.persons.guards.len() {
            let Guard { element, rect, .. } = self.persons.guards[at];
            if !super::interact::inside(rect, x, y) || self.target_of(element) != Some(t) {
                continue;
            }
            let held = pressed.filter(|&id| self.holding(id).any(|(each, _)| each == element));
            let on_it = held.is_some_and(|id| self.root_of(id) == self.root_of(element));
            let guard = &mut self.persons.guards[at];
            if held.is_none() {
                guard.wait(again);
            } else if !on_it {
                guard.uncovered = guard.uncovered.max(Some(again));
            }
        }
    }

    /// `target`'s frame laid its roots out: what it guards takes no action for half a second where
    /// this frame shows it first, elsewhere, with another answer asked, or once what lay over it
    /// went or moved. Gives whether a press held was let go, which the next frame shows.
    pub(super) fn guards_laid_out(&mut self, target: TargetId) -> bool {
        let held = self.interaction.of(target).captured;
        let ready = self.frame_time(target).max(self.now) + PERSON_ROOT_DELAY;
        for at in 0..self.persons.guards.len() {
            let Guard {
                element,
                rect,
                from,
                covered,
                ..
            } = self.persons.guards[at];
            if self.target_of(element) != Some(target) {
                continue;
            }
            let shown = self.rect(element).unwrap_or_default();
            let covers = Covered {
                modal: !self.reached_by_focus(element),
                by_others: self.hidden_by_roots(target, element, shown, false),
                by_own: self.hidden_by_roots(target, element, shown, true),
            };
            let guard = &mut self.persons.guards[at];
            guard.rect = shown;
            guard.covered = covers;
            let uncovered = covered.modal && !covers.modal
                || covered.by_others != Rect::default() && covered.by_others != covers.by_others;
            if from.is_none() || shown != rect || uncovered {
                guard.from = Some(ready);
                guard.spared = None;
                self.drop_press_in(element);
            } else if !holds(covers.by_own, covered.by_own) {
                guard.uncovered = Some(ready);
            }
        }
        held.is_some() && self.interaction.of(target).captured.is_none()
    }

    /// The box of `rect`, where `element` shows on `t`, that the roots above its own hide, but
    /// the layers that the pointer passes through: all that those that `element` holds hide, or, not
    /// `own`, all that the others do, in one box; empty for none.
    fn hidden_by_roots(&self, t: TargetId, element: ElementId, rect: Rect, own: bool) -> Rect {
        let below = self.root_of(element);
        self.roots_on(t)
            .into_iter()
            .skip_while(|&root| Some(root) != below)
            .skip(1)
            .filter(|&root| !self.passed_through(root))
            .filter(|&root| self.holding(root).any(|(each, _)| each == element) == own)
            .filter_map(|root| {
                let over = self.rect(root)?;
                let (left, top) = (over.x.max(rect.x), over.y.max(rect.y));
                let right = (over.x + over.width).min(rect.x + rect.width);
                let bottom = (over.y + over.height).min(rect.y + rect.height);
                (left < right && top < bottom)
                    .then(|| Rect::new(left, top, right - left, bottom - top))
            })
            .reduce(|one, other| {
                let (left, top) = (one.x.min(other.x), one.y.min(other.y));
                let right = (one.x + one.width).max(other.x + other.width);
                let bottom = (one.y + one.height).max(other.y + other.height);
                Rect::new(left, top, right - left, bottom - top)
            })
            .unwrap_or_default()
    }

    /// `target`'s window took the focus, or a layer of its closed by the person's act or gave the
    /// focus back: what it guards takes no action for half a second again, so that the click that
    /// brought the window forward or closed a layer, or a second press of Enter, answers nothing; but
    /// what `led` holds, which led to that layer, and where the person goes on.
    pub(super) fn guards_wait_again(&mut self, target: TargetId, led: &[ElementId]) {
        let again = self.now + PERSON_ROOT_DELAY;
        for at in 0..self.persons.guards.len() {
            if self.target_of(self.persons.guards[at].element) != Some(target) {
                continue;
            }
            let guard = &mut self.persons.guards[at];
            let Some(from) = guard.from else {
                continue;
            };
            // What it said there before this wait, or before the one that spared it.
            let spared = guard.spared.take();
            let before = spared
                .filter(|spared| led.iter().any(|each| spared.led.contains(each)))
                .map_or(from, |spared| spared.from);
            guard.wait(again);
            if !led.is_empty() {
                guard.spared = Some(Spared {
                    led: led.to_vec(),
                    from: before,
                });
            }
        }
    }

    /// The layer `layer` of `target` is about to close: what it covers waits at once, since a click
    /// meant for it may come before the next frame ([`Ui::guards_laid_out`]); nothing under one that the
    /// pointer passes through.
    pub(super) fn guards_wait_under(&mut self, target: TargetId, layer: ElementId) {
        if self.passed_through(layer) {
            return;
        }
        let modal = self
            .node(layer)
            .and_then(|node| node.layer.as_ref())
            .is_some_and(|held| held.layer.modal);
        let over = self.rect(layer).unwrap_or_default();
        let above: Vec<ElementId> = self
            .roots
            .iter()
            .copied()
            .skip_while(|&root| root != layer)
            .collect();
        let again = self.now + PERSON_ROOT_DELAY;
        for at in 0..self.persons.guards.len() {
            let Guard { element, rect, .. } = self.persons.guards[at];
            let covers = over.x < rect.x + rect.width
                && rect.x < over.x + over.width
                && over.y < rect.y + rect.height
                && rect.y < over.y + over.height;
            if !(modal || covers)
                || self.target_of(element) != Some(target)
                || self
                    .root_of(element)
                    .is_some_and(|root| above.contains(&root))
            {
                continue;
            }
            let own = !modal && self.holding(layer).any(|(each, _)| each == element);
            let guard = &mut self.persons.guards[at];
            if own {
                guard.uncovered = guard.uncovered.max(Some(again));
            } else {
                guard.wait(again);
            }
        }
    }

    /// What guards `id`, which took the focus back from a layer that an agent closed, takes no action
    /// for half a second: the person's next key was meant for that layer.
    pub(super) fn guards_wait_for_focus(&mut self, id: ElementId) {
        let again = self.now + PERSON_ROOT_DELAY;
        let holding: Vec<ElementId> = self.guards_of(id).map(|guard| guard.element).collect();
        for guard in &mut self.persons.guards {
            if holding.contains(&guard.element) {
                guard.wait(again);
            }
        }
    }

    /// Whether `id` lies in a root of the person's alone ([`RootSettings::person`]), which no
    /// agent reaches.
    pub fn is_persons(&self, id: ElementId) -> bool {
        self.person_root_of(id).is_some()
    }

    /// The person's root that `id` lies in.
    fn person_root_of(&self, id: ElementId) -> Option<&PersonRoot> {
        // Most interfaces hold no person's root: no walk to the root then.
        if self.persons.roots.is_empty() {
            return None;
        }
        let root = self.root_of(id)?;
        self.persons.roots.iter().find(|each| each.root == root)
    }

    /// Whether a person's root stands on `target`.
    pub(super) fn has_person_roots(&self, target: TargetId) -> bool {
        self.persons
            .roots
            .iter()
            .any(|each| self.root_target(each.root) == target)
    }

    /// Whether a person's modal root stands on `target`, a prompt: while it does, an agent's act
    /// on that target is refused, and its host is to take none of an agent's input there, keys and
    /// pointer included.
    pub fn asks_person(&self, target: TargetId) -> bool {
        self.persons.roots.iter().any(|each| {
            self.node(each.root)
                .and_then(|node| node.root)
                .is_some_and(|settings| settings.modal && settings.target == target)
        })
    }

    /// `root`, just added with `settings`, joins the person's roots if it is one; then the person's
    /// roots stand above every other. Its elements take no action until its first frame.
    pub(super) fn person_root_added(&mut self, root: ElementId, settings: RootSettings) {
        if settings.person {
            self.persons.roots.push(PersonRoot {
                root,
                from: None,
                shown_waiting: false,
                greyed: Vec::new(),
                takes_away: Vec::new(),
                changed: false,
            });
        }
        self.keep_person_roots_on_top();
    }

    /// `target`'s frame begins: its person's roots that it shows for the first time take actions
    /// half a second after the time that it shows at, whatever time the interface last had, which a
    /// host at rest left behind. A modal one, a prompt, shows it: its buttons and segments are
    /// disabled until then, drawn so and read so by screen readers, and [`Ui::next_frame_due`] asks
    /// for the frame at which they take actions
    /// (`docs/adr/0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md`).
    pub(super) fn person_roots_framed(&mut self, target: TargetId) {
        if self.persons.roots.is_empty() {
            return;
        }
        let shown = self.frame_time(target).max(self.now);
        for at in 0..self.persons.roots.len() {
            let root = self.persons.roots[at].root;
            if self.root_target(root) != target {
                continue;
            }
            let entry = &mut self.persons.roots[at];
            let ready = shown + PERSON_ROOT_DELAY;
            let from = *entry.from.get_or_insert(ready);
            let modal = self
                .node(root)
                .and_then(|node| node.root)
                .is_some_and(|settings| settings.modal);
            if modal {
                self.persons.roots[at].shown_waiting = shown < from;
                self.grey_controls(at, shown < from);
            }
        }
    }

    /// `target`'s frame laid its roots out: what takes a right away in its person's roots takes no
    /// action for half a second where this frame shows it first, or elsewhere than before the root
    /// changed. One that the person scrolled waits for nothing.
    pub(super) fn person_roots_laid_out(&mut self, target: TargetId) {
        if self.persons.roots.is_empty() {
            return;
        }
        let ready = self.frame_time(target).max(self.now) + PERSON_ROOT_DELAY;
        for at in 0..self.persons.roots.len() {
            if self.root_target(self.persons.roots[at].root) != target {
                continue;
            }
            let changed = std::mem::take(&mut self.persons.roots[at].changed);
            let mut takes_away = std::mem::take(&mut self.persons.roots[at].takes_away);
            for each in &mut takes_away {
                let rect = self.rect(each.element).unwrap_or_default();
                if each.from.is_none() || (changed && rect != each.rect) {
                    each.from = Some(ready);
                }
                each.rect = rect;
            }
            self.persons.roots[at].takes_away = takes_away;
        }
    }

    /// Has the controls of the prompt at `at` among the roots, its buttons, its segments and the widgets that
    /// take a press, wait or not, as `waits` says: disabled, but for those that are already, which stay so.
    fn grey_controls(&mut self, at: usize, waits: bool) {
        let root = self.persons.roots[at].root;
        let greyed = &mut self.persons.roots[at].greyed;
        let disabled = |mut state: super::ElementState, disabled| {
            state.disabled = disabled;
            state
        };
        if !waits {
            for id in std::mem::take(greyed) {
                if let Some(state) = self.state(id) {
                    self.set_state(id, disabled(state, false));
                }
            }
            return;
        }
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            stack.extend_from_slice(self.children(id));
            let Some(node) = self.node(id) else {
                continue;
            };
            let pressed = match &node.element.kind {
                super::Kind::Button { .. } | super::Kind::Segment { .. } => true,
                kind => kind.behaviour().is_some_and(|own| own.kind().press),
            };
            if pressed && !node.state.disabled {
                let state = disabled(node.state, true);
                self.set_state(id, state);
                self.persons.roots[at].greyed.push(id);
            }
        }
    }

    /// Which of `candidates`, one root's elements that can hold the focus in the tree's order, Tab
    /// reaches first when none holds it: the first button of a prompt, *Refuse*, though the choice
    /// of the agent's level is read before it, so that a key pressed by habit refuses; the first
    /// of them elsewhere.
    pub(super) fn first_focus(&self, candidates: &[ElementId]) -> Option<ElementId> {
        let first = *candidates.first()?;
        let prompt = self.is_persons(first)
            && self
                .root_settings(first)
                .is_some_and(|settings| settings.modal);
        let button = |id: &&ElementId| {
            self.node(**id)
                .is_some_and(|node| matches!(node.element.kind, super::Kind::Button { .. }))
        };
        prompt
            .then(|| candidates.iter().find(button).copied())
            .flatten()
            .or(Some(first))
    }

    /// How long until the next of `target`'s modal person's roots, its prompts, takes actions,
    /// from the interface's time: none when each does already, or when none has shown yet. Zero
    /// until a frame shows it so, where the time passed without one, an event's or the host's.
    pub(super) fn person_remaining(&self, target: TargetId) -> Option<Duration> {
        self.persons
            .roots
            .iter()
            .filter(|each| {
                self.node(each.root)
                    .and_then(|node| node.root)
                    .is_some_and(|settings| settings.modal && settings.target == target)
            })
            .filter_map(|each| {
                let from = each.from?;
                (each.shown_waiting || from > self.now)
                    .then(|| from.saturating_duration_since(self.now))
            })
            .min()
    }

    /// `root` moved to another target, which has not shown it yet: a person's, or what it holds that is
    /// guarded, takes no action until that target's next frame, then for half a second.
    pub(super) fn unshown(&mut self, root: ElementId) {
        for at in 0..self.persons.guards.len() {
            if self.root_of(self.persons.guards[at].element) == Some(root) {
                let guard = &mut self.persons.guards[at];
                (guard.from, guard.spared) = (None, None);
            }
        }
        if let Some(entry) = self.person_root_mut(root) {
            entry.from = None;
            for each in &mut entry.takes_away {
                each.from = None;
            }
        }
    }

    /// `root`, a person's, shows other things than before, of which `takes_away` take a right away
    /// from an agent: what gives one takes no action until the next frame, then for half a second,
    /// so that a click meant for what stood there before gives nothing. What takes one away waits
    /// so only where that frame shows it elsewhere, or first.
    #[cfg(feature = "unstable-agents")]
    pub(crate) fn person_root_changed(&mut self, root: ElementId, takes_away: Vec<ElementId>) {
        if let Some(entry) = self.person_root_mut(root) {
            entry.from = None;
            entry.changed = true;
            let mut before = std::mem::take(&mut entry.takes_away);
            entry.takes_away = takes_away
                .into_iter()
                .map(
                    |element| match before.iter().position(|each| each.element == element) {
                        Some(at) => before.swap_remove(at),
                        None => TakesAway {
                            element,
                            rect: Rect::default(),
                            from: None,
                        },
                    },
                )
                .collect();
        }
    }

    fn person_root_mut(&mut self, root: ElementId) -> Option<&mut PersonRoot> {
        self.persons.roots.iter_mut().find(|each| each.root == root)
    }

    /// `target`'s window took the focus: its person's roots take no action for half a second
    /// again, but for what takes a right away, so that the click that brought the window forward
    /// answers no prompt and gives nothing.
    pub(super) fn person_roots_focused(&mut self, target: TargetId) {
        let again = self.now + PERSON_ROOT_DELAY;
        for at in 0..self.persons.roots.len() {
            if self.root_target(self.persons.roots[at].root) == target
                && let Some(from) = &mut self.persons.roots[at].from
            {
                *from = again.max(*from);
            }
        }
    }

    /// `root` went: it is no longer the person's.
    pub(super) fn person_root_removed(&mut self, root: ElementId) {
        self.persons.roots.retain(|each| each.root != root);
    }

    /// Places the person's roots above the program's, in their order, as a root is added or
    /// raised: the program's roots and layers stand below them, and a mark below a prompt.
    pub(super) fn keep_person_roots_on_top(&mut self) {
        if self.persons.roots.is_empty() {
            return;
        }
        let mut roots = self.roots.clone();
        // A stable sort: each keeps its order among its own.
        roots.sort_by_key(|&root| {
            let persons = self.persons.roots.iter().any(|each| each.root == root);
            let modal = self
                .node(root)
                .and_then(|node| node.root)
                .is_some_and(|settings| settings.modal);
            (persons, persons && modal)
        });
        if roots == self.roots {
            return;
        }
        let before = std::mem::replace(&mut self.roots, roots);
        // The roots that moved take other numbers, which their elements' paths begin with, and
        // their targets draw them in another order.
        let moved: Vec<ElementId> = self
            .roots
            .iter()
            .zip(&before)
            .filter(|(now, was)| now != was)
            .map(|(&now, _)| now)
            .collect();
        for root in moved {
            let target = self.root_target(root);
            self.changed_on(target);
            self.top_changed_on(target);
            self.mark_place_below(root);
        }
    }
}

/// Whether `outer` holds all of `inner`, an empty box in any.
fn holds(outer: Rect, inner: Rect) -> bool {
    inner == Rect::default()
        || outer.x <= inner.x
            && outer.y <= inner.y
            && outer.x + outer.width >= inner.x + inner.width
            && outer.y + outer.height >= inner.y + inner.height
}
