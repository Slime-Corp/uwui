//! The kind of each element, as a sheet names it, and the style that each kind starts from.

use super::{Kind, Ui};
use crate::behaviour::KindSpec;
use crate::style::Same;
use crate::theme::{self, KindName, KindRef};

impl Ui {
    /// Makes each kind's base from the roles, those of the kinds whose defaults are the same
    /// shared.
    pub(super) fn make_bases(&mut self) {
        self.bases.clear();
        for kind in KindName::ALL {
            self.base_of[kind.index()] = self.make_base(kind.into());
        }
        for at in 0..self.behaviours.kinds.len() {
            let kind = self.behaviours.kinds[at].0;
            self.behaviours.kinds[at].1 = self.make_base(KindRef::Declared(kind));
        }
    }

    /// The place in `bases` of the base of `kind`, made if no kind before had the same.
    pub(super) fn make_base(&mut self, kind: KindRef) -> u8 {
        let base = theme::base(kind, &self.tokens);
        let place = match self.bases.iter().position(|made| made.same(&base)) {
            Some(place) => place,
            None => {
                self.bases.push(base);
                self.bases.len() - 1
            }
        };
        // Kinds differ by which of five colors take which of the roles.
        u8::try_from(place).expect("fewer sets of defaults than 256")
    }

    /// The place in `bases` of the base of `kind`.
    pub(super) fn base_place(&self, kind: KindRef) -> u8 {
        match kind {
            KindRef::Own(kind) => self.base_of[kind.index()],
            KindRef::Declared(kind) => {
                let known = |(each, _): &&(&KindSpec, u8)| each.is(kind);
                let known = self.behaviours.kinds.iter().find(known);
                known.expect("known since its element was made").1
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
        Kind::CheckBox { .. } => KindName::CheckBox,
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
