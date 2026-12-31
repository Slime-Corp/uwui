//! The kind of each element, as a sheet names it; the kinds that a program declares; and the style that each
//! kind starts from.

use super::{Kind, Ui};
use crate::behaviour::{KindError, KindSpec};
use crate::document::Fault;
use crate::problem::{Cause, Problem, Silent};
use crate::style::Same;
use crate::theme::{self, KindName, KindRef};

/// A kind of [behaviour](crate::behaviour) that the interface knows.
pub(super) struct Known {
    kind: &'static KindSpec,
    /// The place of its base in [`Ui::bases`].
    base: u16,
    /// Whether the program declared it, so that sheets may name it; else an element made it known.
    declared: bool,
    /// Whether its tokens that no list declares were told since the last look: of an element of the program's
    /// roots, and of one of a person's, told apart.
    tokens_told: [bool; 2],
}

impl super::behaviour::Behaviours {
    /// The kinds that sheets may name.
    pub(super) fn declared(&self) -> impl Iterator<Item = &'static KindSpec> {
        let declared = self.kinds.iter().filter(|known| known.declared);
        declared.map(|known| known.kind)
    }
}

impl Ui {
    /// Declares `kinds`, a crate's kinds of [behaviours](crate::behaviour), which the style sheets given
    /// from then on ([`Ui::set_style`]) name by [`KindSpec::name`]: a program declares each crate's once,
    /// before it gives its sheets. One declared again is the same.
    ///
    /// # Errors
    ///
    /// [`KindError::DeclaredTwice`] if two kinds have one name, of this list or of one before: none of its
    /// kinds is declared.
    pub fn declare_kinds(&mut self, kinds: &[&'static KindSpec]) -> Result<(), KindError> {
        self.check_kinds(kinds)?;
        for kind in kinds {
            let at = self.know_kind(kind);
            self.behaviours.kinds[at].declared = true;
        }
        Ok(())
    }

    /// Whether `kinds` can be declared beside those that are.
    pub(super) fn check_kinds(&self, kinds: &[&'static KindSpec]) -> Result<(), KindError> {
        for (at, kind) in kinds.iter().enumerate() {
            let mut before = self
                .behaviours
                .declared()
                .chain(kinds[..at].iter().copied());
            if let Some(first) = before.find(|each| each.name == kind.name && !each.is(kind)) {
                return Err(KindError::DeclaredTwice {
                    name: kind.name,
                    first: first.made,
                    second: kind.made,
                });
            }
        }
        Ok(())
    }

    /// The place among the kinds known of `kind`, which is known from then on. Another of its name, that an
    /// element shows or the program declared, is a problem: a sheet reaches the declared one alone.
    pub(super) fn know_kind(&mut self, kind: &'static KindSpec) -> usize {
        let known = &self.behaviours.kinds;
        if let Some(at) = known.iter().position(|known| known.kind.is(kind)) {
            return at;
        }
        if let Some(other) = known.iter().find(|known| known.kind.name == kind.name) {
            let (name, made) = (kind.name, other.kind.made);
            let tell = || {
                let fault = Fault::new(
                    format!(
                        "the kind `{name}` has the name of the one at {made}: a sheet reaches one alone"
                    ),
                    "give each its crate's prefix",
                );
                Problem::in_code(kind.made, fault)
            };
            self.problems
                .tell(Cause::Code(Silent::SameKind, kind.made), false, tell);
        }
        let base = self.make_base(KindRef::Declared(kind));
        self.behaviours.kinds.push(Known {
            kind,
            base,
            declared: false,
            tokens_told: [false; 2],
        });
        self.behaviours.kinds.len() - 1
    }

    /// Makes each kind's base from the roles, those of the kinds whose defaults are the same
    /// shared.
    pub(super) fn make_bases(&mut self) {
        self.bases.clear();
        for kind in KindName::ALL {
            self.base_of[kind.index()] = self.make_base(kind.into());
        }
        for at in 0..self.behaviours.kinds.len() {
            let kind = self.behaviours.kinds[at].kind;
            self.behaviours.kinds[at].base = self.make_base(KindRef::Declared(kind));
            self.behaviours.kinds[at].tokens_told = [false; 2];
        }
    }

    /// Whether the tokens that `kind` names are to be looked at, once for each look, and once more for the
    /// elements of a person's root (`persons`).
    pub(super) fn looks_at_tokens(&mut self, kind: &KindSpec, persons: bool) -> bool {
        let mut known = self.behaviours.kinds.iter_mut();
        let known = known
            .find(|known| known.kind.is(kind))
            .expect("known since its element was made");
        !std::mem::replace(&mut known.tokens_told[usize::from(persons)], true)
    }

    /// The place in `bases` of the base of `kind`, made if no kind before had the same.
    fn make_base(&mut self, kind: KindRef) -> u16 {
        let base = theme::base(kind, &self.tokens);
        let place = match self.bases.iter().position(|made| made.same(&base)) {
            Some(place) => place,
            None => {
                self.bases.push(base);
                self.bases.len() - 1
            }
        };
        // One for each kind of a program's at most, each a `static`.
        u16::try_from(place).expect("fewer kinds than 65 536")
    }

    /// The place in `bases` of the base of `kind`.
    pub(super) fn base_place(&self, kind: KindRef) -> u16 {
        match kind {
            KindRef::Own(kind) => self.base_of[kind.index()],
            KindRef::Declared(kind) => {
                let mut known = self.behaviours.kinds.iter();
                let known = known.find(|known| known.kind.is(kind));
                known.expect("known since its element was made").base
            }
        }
    }
}

/// The kind of an element, as a rule names it.
pub(super) fn kind_name(kind: &Kind) -> KindRef {
    let own = match kind {
        Kind::Behaviour(behaviour) => return KindRef::Declared(behaviour.kind()),
        Kind::Container => KindName::Container,
        Kind::Label(_) => KindName::Label,
        Kind::Image { .. } => KindName::Image,
        Kind::Button { .. } => KindName::Button,
        Kind::Scroll => KindName::Scroll,
        Kind::List { .. } => KindName::List,
        Kind::TextField { .. } => KindName::TextField,
        Kind::NumberField { .. } => KindName::NumberField,
        Kind::Slider { .. } => KindName::Slider,
        Kind::Section { .. } => KindName::Section,
        Kind::TabBar { .. } => KindName::TabBar,
        Kind::Tab { .. } => KindName::Tab,
        Kind::Split { .. } => KindName::Split,
        Kind::Splitter { .. } => KindName::Splitter,
        Kind::Menu => KindName::Menu,
        Kind::MenuBar => KindName::MenuBar,
        Kind::MenuItem { .. } => KindName::MenuItem,
        Kind::Choice { .. } => KindName::Choice,
        Kind::FloatingPanel { .. } => KindName::FloatingPanel,
        Kind::SectionHeader => KindName::SectionHeader,
        Kind::ToggleButton { .. } => KindName::ToggleButton,
        Kind::Segments { .. } => KindName::Segments,
        Kind::Segment { .. } => KindName::Segment,
        Kind::WindowButton { .. } => KindName::WindowButton,
        Kind::Progress { .. } => KindName::Progress,
        Kind::ColorWell { .. } => KindName::ColorWell,
        Kind::ColorPart(_) => KindName::ColorPart,
        Kind::Surface { .. } => KindName::Surface,
    };
    own.into()
}
