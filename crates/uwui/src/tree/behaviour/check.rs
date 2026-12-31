//! A check for tests: what each frame kept of its behaviours is what they would give now.

use std::sync::Arc;

use super::Read;
use crate::host::TargetId;
use crate::style::{Same, Style, StyleDeclaration};
use crate::theme::StateName;
use crate::tree::{ElementId, Ui, kind_name};

impl Ui {
    /// Whether each frame makes again, beside itself, every measure, drawing and meaning of a
    /// [behaviour](crate::behaviour) that it kept, and panics where one differs: a call that reads what
    /// changes without its context nor a signal, a clock, a cell, a static, or that does not give the same
    /// twice. And where one is measured with a property of its kind's own that is not marked `lays_out`
    /// ([`Properties`](crate::behaviour::Properties)), found once it is not at rest, or as code
    /// writes it for a hover or a press. For tests, which `uwui-testing` turns it on in; it costs every call at
    /// every frame.
    pub fn check_behaviours(&mut self, check: bool) {
        self.behaviours.check = check;
    }

    pub(super) fn check_target(&mut self, t: TargetId) {
        let living: Vec<ElementId> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| {
                let node = slot.node.as_ref();
                node.is_some_and(|node| node.living.is_some() && node.drawn_on == t)
            })
            .map(|(index, slot)| ElementId {
                index: index as u32,
                generation: slot.generation,
            })
            .collect();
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
            let (again, read) = self.draw(id, facts.clone(), None)?;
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
        let (again, read) = self.mean(id, None)?;
        self.let_go_of(read);
        (again != *kept).then_some("means something else")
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
