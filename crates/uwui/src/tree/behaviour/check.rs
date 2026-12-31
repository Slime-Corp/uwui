//! A check for tests: what each frame kept of its behaviours is what they would give now.

use std::rc::Rc;
use std::sync::Arc;

use super::{Behaviours, Follows, Read};
use crate::behaviour::{AnyBehaviour, Ask, Core, Facts, Held, MountCx, Room, with_bit};
use crate::document::Fault;
use crate::drops::Drops;
use crate::host::TargetId;
use crate::input::Modifiers;
use crate::problem::{Cause, Problem, Silent};
use crate::signals::graph::Id;
use crate::style::{Same, Style, StyleDeclaration};
use crate::theme::{KindRef, StateName};
use crate::tree::{ElementId, Node, Ui, kind_name};

impl Behaviours {
    /// Lets go of what a panic left in them.
    pub(in crate::tree) fn let_go(&mut self, drops: &mut Drops) {
        drops.let_go(self.aside.take());
        drops.let_each_go(self.unkept.drain(..));
    }
}

impl Ui {
    /// Whether each frame makes again, beside itself, every measure, drawing and meaning of a
    /// [behaviour](crate::behaviour) that it kept, and panics where one differs: a call that reads what
    /// changes without its context nor a signal, a clock, a cell, a static, or that does not give the same
    /// twice. And where one is measured with a property of its kind's own that is not marked `lays_out`
    /// ([`Properties`](crate::behaviour::Properties)), found once it is not at rest, or as code
    /// writes it for a hover or a press. It tells too, as a [problem](Ui::problems), of one that has no
    /// [`given`](crate::behaviour::Behaviour::given) and shows something else of its first description than of a
    /// later one: states are made beside its own, whose calls change no signal and start nothing. One that shows
    /// something else at each state made, a number of its own, is not told of. For tests, which `uwui-testing`
    /// turns it on in; it costs every call at every frame.
    pub fn check_behaviours(&mut self, check: bool) {
        self.behaviours.check = check;
    }

    /// After `t`'s frame: checks the calls kept, where that is asked.
    pub(in crate::tree) fn behaviours_drawn(&mut self, t: TargetId) {
        if self.behaviours.check {
            self.check_target(t);
        }
    }

    fn check_target(&mut self, t: TargetId) {
        let on = |node: &Node| node.living.is_some() && node.drawn_on == t;
        let living = self.nodes().filter(|(_, node)| on(node));
        let living: Vec<ElementId> = living.map(|(id, _)| id).collect();
        self.tell_unkept(t);
        for id in living {
            let kept = self.kept_what_changed(id).map(|fault| {
                (
                    format!("{fault} once asked again, though nothing that it read changed"),
                    "read what changes by the call's context, or from a signal, and give the same for the same \
                     things read",
                )
            });
            let unmarked = || {
                let fault = "is measured with a property of its own that is not marked `lays_out`: a hover \
                             that sets it would move the box from under the pointer";
                let fix = "mark it, `#[property(lays_out, …)]`";
                self.measures_with_unmarked(id)
                    .then(|| (fault.to_owned(), fix))
            };
            if let Some((fault, fix)) = kept.or_else(unmarked) {
                let path = self.path_text(id).unwrap_or_default();
                let kind = &self.node(id).expect("lives").element.kind;
                let made = kind.behaviour().expect("lives").kind().made;
                panic!("`{path}`, of the kind made at {made}, {fault}\n  fix: {fix}");
            }
        }
    }

    /// What `id` gives otherwise than what is kept, where what is kept still holds.
    fn kept_what_changed(&mut self, id: ElementId) -> Option<&'static str> {
        let facts = self.facts(id)?;
        let holds = |read: &Read| read.holds(&facts);
        let living = self.node(id)?.living.as_ref()?;
        let drawn = living.drawn.as_ref().is_some_and(holds);
        // A drawing holds texts laid out, compared by what they say of themselves.
        let kept = drawn.then(|| format!("{:?}", living.primitives));
        let rooms: Vec<_> = living
            .measured
            .iter()
            .filter(|(_, _, read)| holds(read))
            .map(|&(room, measured, _)| (room, measured))
            .collect();
        if let Some(kept) = kept {
            // What it paints otherwise, a part shows at once then, where its transition would hide it.
            let (again, read, _) = self.draw(id, facts.clone(), None, true)?;
            self.let_go_of(read);
            if format!("{again:?}") != kept {
                return Some("draws something else");
            }
        }
        for (room, kept) in rooms {
            let (again, read) = self.measure(id, room, facts.clone(), None)?;
            self.let_go_of(read);
            if again != kept {
                return Some("measures otherwise");
            }
        }
        let kept = self.meant(id)?;
        let (again, read) = self.mean(id, facts, None)?;
        self.let_go_of(read);
        (again != *kept).then_some("means something else")
    }

    /// `id`, whose behaviour keeps nothing of a description, was given `given` in the place of the one that it
    /// has: what it shows of both is compared once its frame laid it out.
    pub(super) fn note_unkept(&mut self, id: ElementId, given: &AnyBehaviour) {
        let before = self.node(id).and_then(|node| node.element.kind.behaviour());
        let Some(before) = before.filter(|before| *before != given).cloned() else {
            return;
        };
        let unkept = &mut self.behaviours.unkept;
        // The first since the last frame, which is what it shows.
        if unkept.iter().all(|(each, _)| *each != id) {
            unkept.push((id, before));
        }
    }

    /// Tells of the behaviours on `t` that show their first description though they were given another.
    fn tell_unkept(&mut self, t: TargetId) {
        for (id, before) in std::mem::take(&mut self.behaviours.unkept) {
            match self.target_of(id) {
                Some(on) if on == t => {}
                Some(_) => {
                    self.behaviours.unkept.push((id, before));
                    continue;
                }
                None => continue,
            }
            let Some(now) = self.node(id).and_then(|node| node.element.kind.behaviour()) else {
                continue;
            };
            let now = now.clone();
            // Another kind may have come in its place, or the same description again.
            if !before.same_type(&now) || before == now {
                continue;
            }
            let shown = |ui: &mut Self, first: &AnyBehaviour| ui.shown_from(id, first);
            let (of_the_first, of_this) = (shown(self, &before), shown(self, &now));
            // One that gives something else each time, a number of its own, says nothing of its description.
            if of_the_first == of_this || shown(self, &before) != of_the_first {
                continue;
            }
            let fault = Fault::new(
                format!(
                    "a `{:?}` shows what its first description gave: its state is made of that one, and nothing \
                     takes the next",
                    KindRef::Declared(now.kind())
                ),
                "write `given`, which puts in the state what the description changes, or read it from `self` as \
                 it is drawn; write `given` empty where the first alone counts",
            );
            let (made, persons) = (now.kind().made, self.is_persons(id));
            let cause = Cause::Code(Silent::GivenInVain, made);
            let tell = || Problem::in_code(made, fault);
            self.problems.tell(cause, persons, tell);
        }
    }

    /// What `id` measures, draws and means by its description, from a state that `first` made and that nobody
    /// used: written out, to compare.
    fn shown_from(&mut self, id: ElementId, first: &AnyBehaviour) -> Option<String> {
        let mut facts = self.facts(id)?;
        let graph = Rc::clone(&self.lives.graph);
        // What it makes, writes and starts comes to nothing.
        graph.tried(Id::NONE, || {
            let origin = self.acting();
            let modifiers = Modifiers::default();
            let mut held = Held::new(facts.clone(), modifiers, origin);
            let core = Core {
                fonts: &mut self.fonts,
                texts: &mut self.texts,
                held: &mut held,
            };
            let state = first.0.mount(&mut MountCx(core));
            for ask in held.asks {
                match ask {
                    Ask::Checked(checked) => facts.state.checked = checked,
                    Ask::State(bit, holds) => {
                        facts.state.own = with_bit(facts.state.own, bit, holds);
                    }
                    Ask::Tell(_) => {}
                }
            }
            let living = |ui: &mut Self, state| {
                let living = ui.node_mut(id)?.living.as_mut()?;
                Some(std::mem::replace(&mut living.state, state))
            };
            self.behaviours.aside = Some(living(self, state)?);
            // What the calls make goes with the trial, not with the element.
            let scope = self.put_scope(id, None);
            let shown = self.shown_now(id, &facts);
            if let Some(made) = self.put_scope(id, scope) {
                graph.leave(made);
            }
            let own = self.behaviours.aside.take()?;
            living(self, own)?;
            shown
        })
    }

    /// What `id` measures, draws and means by its state, as `facts` say, once told its box.
    fn shown_now(&mut self, id: ElementId, facts: &Facts) -> Option<String> {
        let (measured, read) = self.measure(id, Room::Most, facts.clone(), None)?;
        self.let_go_of(read);
        self.lay_out(id, facts.clone(), Follows::Now)?;
        let (drawn, read, _) = self.draw(id, facts.clone(), None, true)?;
        self.let_go_of(read);
        let (meant, read) = self.mean(id, facts.clone(), None)?;
        self.let_go_of(read);
        Some(format!("{measured:?} {drawn:?} {meant:?}"))
    }

    /// Whether the size of `id` differs once the properties of its kind's own that do not lay out are at rest,
    /// or once they are what its code writes for a hover and a press.
    fn measures_with_unmarked(&mut self, id: ElementId) -> bool {
        let differs = |ui: &mut Self| {
            let facts = ui.facts(id)?;
            let node = ui.node(id)?;
            let own = &facts.style.own;
            let base = &ui.bases[usize::from(ui.base_place(kind_name(&node.element.kind)))];
            let at_rest = own.that_lay_out(&base.own);
            let written = &node.element.style;
            let (mut pointed, mut others) = (own.clone(), Vec::from_iter(at_rest));
            for state in [StateName::Hovered, StateName::Pressed] {
                for each in written.in_state(state) {
                    // Only what does not lay out compiles there.
                    if let StyleDeclaration::Own(set) = &*written.declaration(each, &ui.tokens) {
                        set.apply(&mut pointed);
                    }
                }
                // The hover alone, then the press over it, which may put back what the hover set.
                if !pointed.same(own) {
                    others.push(pointed.clone());
                }
            }
            let measured = node.living.as_ref()?.measured.iter();
            let rooms: Vec<_> = measured
                .filter(|(_, _, read)| read.holds(&facts))
                .map(|&(room, measured, _)| (room, measured))
                .collect();
            for own in others {
                let mut facts = facts.clone();
                facts.style = Arc::new(Style {
                    own,
                    ..(*facts.style).clone()
                });
                for &(room, kept) in &rooms {
                    let (again, read) = ui.measure(id, room, facts.clone(), None)?;
                    ui.let_go_of(read);
                    if again != kept {
                        return Some(());
                    }
                }
            }
            None
        };
        differs(self).is_some()
    }

    /// What followed the signals of a call made for the check follows them no more.
    fn let_go_of(&self, read: Read) {
        if let Some(observer) = read.observer {
            self.lives.graph.leave(observer);
        }
    }
}
