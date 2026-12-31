//! What the interface tells of the program that runs on with something wrong: its problems, and those that
//! styling an element finds.

use std::sync::Arc;

use super::{ElementId, OwnStyle, StateName, Style, Ui, kind_name, state_bit};
use crate::document::Fault;
use crate::problem::{Cause, Problem, Silent};
use crate::theme::{self, Erased, ErasedFallback, KindRef};

impl Ui {
    /// What is wrong in the program, that no call told it and that it runs on with, in the order found:
    /// a token that no list declared, a text whose style names no font that is there, a shortcut that runs
    /// nothing. Each is logged as it is found, as a warning, and a test on `uwui-testing` fails on it. One
    /// that the look, the fonts, the actions or the shortcuts given next mend goes. The first 64 are kept.
    pub fn problems(&self) -> impl Iterator<Item = &Problem> {
        self.problems.standing()
    }

    /// Those of [`Ui::problems`] that an agent may be told, and whether others were left out: none found in
    /// a person's root.
    #[cfg(feature = "unstable-agents")]
    pub(crate) fn problems_for_agents(&self) -> (impl Iterator<Item = &Problem>, bool) {
        self.problems.for_agents()
    }

    /// Tells of each token that `own`, the own style of the element `id`, or that element's kind names and
    /// that no list declared, in its kind: it takes its fallback, the themes unread. And of each property that
    /// `own` sets and the element's kind has not: it sets nothing.
    pub(super) fn tell_undeclared(&mut self, own: &OwnStyle, id: ElementId, persons: bool) {
        let kind = kind_name(&self.node(id).expect("a live element").element.kind);
        for (property, place) in own.properties() {
            if !kind.properties().iter().any(|has| has.of == property.of) {
                let tell = || {
                    let name = property.name();
                    let fault = Fault::new(
                        format!(
                            "a `{kind:?}` has no property `{name}` of its own, which its style sets"
                        ),
                        "set it on an element of the kind that has it, or leave it out",
                    );
                    Problem::in_code(place, fault)
                };
                let cause = Cause::Code(Silent::NoSuchProperty, place);
                self.problems.tell(cause, persons, tell);
            }
        }
        let of_the_kind = match kind {
            KindRef::Own(_) => None,
            KindRef::Declared(kind) => Some(kind),
        };
        let of_the_kind = of_the_kind.into_iter().flat_map(|kind| {
            let colors = kind
                .leaves
                .iter()
                .filter_map(|leaf| Some(leaf.color?.erased()));
            let own = kind.properties.iter().filter_map(|property| {
                match property.token.erase().fallback {
                    ErasedFallback::Token(token) => Some(token.erase()),
                    _ => None,
                }
            });
            colors.chain(own).map(|token| (token, kind.made))
        });
        let written = own.tokens().map(|(token, place)| (*token, place));
        let named: Vec<(Erased, _)> = of_the_kind.chain(written).collect();
        for (token, place) in named {
            let declared = self
                .declared
                .iter()
                .any(|declared| declared.name == token.name && declared.kind == token.kind);
            if !declared {
                let tell = || Problem::in_code(place, token.undeclared());
                self.problems
                    .tell(Cause::Undeclared(token.name), persons, tell);
            }
        }
    }

    /// Tells, in a debug build, of the hover or the press that the own style of `id` writes where its kind
    /// is never hovered nor pressed.
    pub(super) fn tell_vain_states(&mut self, id: ElementId, persons: bool) {
        let element = &self.node(id).expect("an element styled").element;
        let pointer = state_bit(StateName::Hovered) | state_bit(StateName::Pressed);
        if !cfg!(debug_assertions)
            || element.style.states() & pointer == 0
            || element.kind.takes_pointer()
        {
            return;
        }
        let kind = kind_name(&element.kind);
        let own = element.style.clone();
        for state in [StateName::Hovered, StateName::Pressed] {
            if let Some(written) = own.in_state(state).next() {
                let tell = || Problem::in_code(written.place(), theme::vain_state(kind, state));
                self.problems
                    .tell(Cause::VainState(kind, state), persons, tell);
            }
        }
    }

    /// Tells that there is no font of `style` for the text of `id`, where it writes any.
    pub(super) fn tell_no_font(&mut self, id: ElementId, style: &Style, persons: bool) {
        let element = &self.node(id).expect("an element styled").element;
        let kind = kind_name(&element.kind);
        // Whether a behaviour writes a text is known as it does ([`Ui::tell_behaviours_font`]).
        if element.kind.behaviour().is_none()
            && theme::writes_text(kind)
            && !element.kind.is_textless()
        {
            self.tell_lacking(kind, style, persons);
        }
    }

    /// Tells that there is no font of the style of `id`, whose behaviour just laid a text out in it, where
    /// there is none.
    pub(super) fn tell_behaviours_font(&mut self, id: ElementId) {
        let Some(node) = self.node(id) else {
            return;
        };
        let (kind, style) = (kind_name(&node.element.kind), Arc::clone(&node.style));
        if self.fonts.lack(&style.text.style.fonts) {
            self.tell_lacking(kind, &style, self.is_persons(id));
        }
    }

    fn tell_lacking(&mut self, kind: KindRef, style: &Style, persons: bool) {
        let stack = &style.text.style.fonts;
        let tell = || Problem::new(self.fonts.draws_nothing(kind, stack));
        self.problems
            .tell(Cause::NoFont(stack.clone()), persons, tell);
    }
}
