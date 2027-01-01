//! What the interface tells of the program that runs on with something wrong: its problems, and those that
//! styling an element finds.

use std::panic::Location;
use std::sync::Arc;

use super::{ElementId, StateName, Style, Ui, kind_name};
use crate::behaviour::PropertySpec;
use crate::document::Fault;
use crate::problem::{Cause, Problem, Silent};
use crate::style::{OWN_STATES, Own, state_bit};
use crate::text::NotFinite;
use crate::theme::{self, Erased, KindRef};

impl Ui {
    /// What is wrong in the program, that no call told it and that it runs on with, in the order found:
    /// a token that no list declared, a text whose style names no font that is there, a shortcut that runs
    /// nothing, a property that a style sets and its element lacks, two kinds of one name, two children of one
    /// key, a child of no slot of a widget that has some, a class that nothing names. Each is logged as it is
    /// found, as a warning, and a test on `uwui-testing` fails on it. One that the look, the fonts, the actions or
    /// the shortcuts given next mend goes. The first 64 are kept.
    pub fn problems(&self) -> impl Iterator<Item = &Problem> {
        self.problems.standing()
    }

    /// Those of [`Ui::problems`] that an agent may be told, and whether others were left out: none found in
    /// a person's root.
    #[cfg(feature = "unstable-agents")]
    pub(crate) fn problems_for_agents(&self) -> (impl Iterator<Item = &Problem>, bool) {
        self.problems.for_agents()
    }

    /// Tells what is wrong in what the code of `id` writes of its style, and in its kind: for each element,
    /// whether or not it shares its style with others, which another line or another kind may have made.
    pub(super) fn tell_of_element(&mut self, id: ElementId, persons: bool) {
        self.tell_vain_states(id, persons);
        self.tell_lacked(id, persons);
        self.tell_unnamed_classes(id, persons);
        let element = &self.node(id).expect("an element styled").element;
        if let KindRef::Declared(kind) = kind_name(&element.kind)
            && self.looks_at_tokens(kind, persons)
        {
            self.tell_undeclared(kind.tokens(), persons);
        }
    }

    /// Tells of each of `named`, tokens with where the code names them, that no list declared, in its kind: it
    /// takes its fallback, the themes unread.
    pub(super) fn tell_undeclared(
        &mut self,
        named: impl Iterator<Item = (Erased, &'static Location<'static>)>,
        persons: bool,
    ) {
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

    /// Tells of each property that the own style of `id` sets and its kind has not: it sets nothing.
    fn tell_lacked(&mut self, id: ElementId, persons: bool) {
        let element = &self.node(id).expect("an element styled").element;
        let kind = kind_name(&element.kind);
        let has = kind.properties().first();
        let lacks = |property: &PropertySpec| has.is_none_or(|has| has.of != property.of);
        let set = element.style.properties();
        let lacked: Vec<_> = set.filter(|(property, _)| lacks(property)).collect();
        for (property, place) in lacked {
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

    /// Tells, in a debug build, of the hover or the press that the own style of `id` writes where its kind
    /// is never hovered nor pressed.
    fn tell_vain_states(&mut self, id: ElementId, persons: bool) {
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

    /// Tells of `wrong`, a number of the text of `id` that is not finite.
    pub(super) fn tell_not_finite(&mut self, id: ElementId, wrong: NotFinite, persons: bool) {
        // Where its own style writes it, if it does: the one that is wrong applied alone.
        let own = &self.node(id).expect("an element styled").element.style;
        let states = OWN_STATES.into_iter().flat_map(|state| own.in_state(state));
        let writes_it = |written: &&Own| {
            let mut style = Style::default();
            own.declaration(written, &self.tokens).apply(&mut style);
            let found = style.text.style.not_finite();
            found.is_some_and(|found| found.method == wrong.method)
        };
        let place = own.base().chain(states).find(writes_it).map(Own::place);
        let tell = || {
            let NotFinite {
                method,
                name,
                value,
                taken,
            } = wrong;
            let fault = Fault::new(
                format!("the {name} of a text is {value}: {taken} takes its place"),
                format!("give `{method}` a finite number"),
            );
            match place {
                Some(place) => Problem::in_code(place, fault),
                None => Problem::new(fault),
            }
        };
        let cause = Cause::NotFinite(wrong.method, place);
        self.problems.tell(cause, persons, tell);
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

    /// Tells that there is no font of `style`, that of an element of `kind` or of one of its parts.
    pub(super) fn tell_lacking(&mut self, kind: KindRef, style: &Style, persons: bool) {
        let stack = &style.text.style.fonts;
        let tell = || Problem::new(self.fonts.draws_nothing(kind, stack));
        self.problems
            .tell(Cause::NoFont(stack.clone()), persons, tell);
    }
}
