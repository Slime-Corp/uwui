//! What an element means by its kind alone.

use std::borrow::Cow;

use crate::behaviour::Meant;
use crate::tree::{ElementId, ItemMark, Kind, Node, Ui};

/// The name of `node`'s element ([`Meaning::name`]): its builder's, or else a button's label, a
/// section's or a tab's title, a text's, or what its behaviour says, `meant`, that it is; empty for none.
pub(super) fn name_of<'a>(node: &'a Node, meant: Option<&Meant>) -> Cow<'a, str> {
    let element = &node.element;
    match (&element.name, &element.kind) {
        (Some(name), _) => Cow::Borrowed(name),
        (
            None,
            Kind::Button { label }
            | Kind::Section { title: label, .. }
            | Kind::FloatingPanel { title: label, .. }
            | Kind::Tab {
                title: label,
                count: None,
            }
            | Kind::MenuItem { label, .. }
            | Kind::ToggleButton { label, .. }
            | Kind::Segment { title: label },
        ) => Cow::Borrowed(label),
        (None, Kind::Label(text)) => Cow::Borrowed(text),
        // A tab's count is part of its name: `Console (3)`.
        (
            None,
            Kind::Tab {
                title,
                count: Some(count),
            },
        ) => Cow::Owned(format!("{title} ({count})")),
        (None, Kind::Behaviour(_)) => {
            Cow::Owned(meant.map_or_else(String::new, |meant| meant.name.clone()))
        }
        (None, _) => Cow::Borrowed(""),
    }
}

/// Whether a press on an element of `kind` opens a layer beside it ([`Meaning::popup`]).
pub(super) fn opens_popup(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::MenuItem {
            mark: ItemMark::Submenu,
            ..
        } | Kind::Choice { .. }
            | Kind::ColorWell { .. }
    )
}

/// Whether `node`'s element takes a value from an agent or a screen reader.
pub(super) fn takes_value(node: &Node) -> bool {
    let kind = &node.element.kind;
    node.field.is_some()
        || matches!(
            kind,
            Kind::Slider { .. }
                | Kind::Split { .. }
                | Kind::Splitter { .. }
                | Kind::Choice { .. }
                | Kind::ColorWell { .. }
        )
        || kind
            .behaviour()
            .is_some_and(|behaviour| behaviour.kind().sets_value)
}

impl Ui {
    /// The value of `node`, whose behaviour says `meant`, and the number that it is, for one that is.
    pub(super) fn value_of(
        &self,
        id: ElementId,
        node: &Node,
        meant: Option<&Meant>,
    ) -> (Option<String>, Option<f64>) {
        let (value, number) = self.value_written(id, node, meant);
        // What a program divided by zero is a text alone.
        (value, number.filter(|number| number.is_finite()))
    }

    fn value_written(
        &self,
        id: ElementId,
        node: &Node,
        meant: Option<&Meant>,
    ) -> (Option<String>, Option<f64>) {
        let kind = &node.element.kind;
        // As its own type writes it, which a widening would lengthen.
        let share = |share: f32| {
            let written = self.locale.decimal().spelled(share.to_string());
            (Some(written), Some(crate::text::widened(share)))
        };
        if let Some(field) = &node.field {
            // A secret, its mask alone.
            if field.secret {
                return (Some(field.shown().into_owned()), None);
            }
            let Kind::NumberField { units, .. } = kind else {
                return (Some(field.text.clone()), None);
            };
            // A number with the symbol of its unit, `1.5 m`, which a value given back reads; what the user types
            // meanwhile, `10cm`, as it is.
            let number = field.plain_number();
            let symbol = number.and_then(|_| crate::tree::expression::symbol(*units));
            let value = match symbol {
                Some(symbol) => format!("{} {symbol}", field.text.trim()),
                None => field.text.clone(),
            };
            return (Some(value), number);
        }
        match kind {
            Kind::Progress { share: shown } => {
                shown.map_or((None, None), |shown| share(shown.clamp(0.0, 1.0)))
            }
            Kind::Choice { options, .. } => {
                let chosen = self.chosen(id).and_then(|chosen| options.get(chosen));
                (chosen.map(|option| option.label.clone()), None)
            }
            Kind::ColorWell { .. } => (self.color(id).map(crate::tree::color::hex), None),
            Kind::ColorPart(_) => (self.part_value(id), None),
            Kind::Splitter { share: shown, .. } => share(*shown),
            Kind::Behaviour(_) => {
                meant.map_or((None, None), |meant| (meant.value.clone(), meant.number))
            }
            _ => match self.slider_value(id) {
                Some(value) => (Some(self.locale.number(value)), Some(value)),
                None => self.split_share(id).map_or((None, None), share),
            },
        }
    }
}
