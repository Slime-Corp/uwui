//! What an element means by its kind alone.

use std::borrow::Cow;

use crate::behaviour::Meant;
use crate::tree::{ItemMark, Kind, Node};

/// The name of `node`'s element ([`Meaning::name`]): its builder's, or else a button's or a check
/// box's label, a section's or a tab's title, a text's, or what its behaviour says, `meant`, that it is;
/// empty for none.
pub(super) fn name_of<'a>(node: &'a Node, meant: Option<&Meant>) -> Cow<'a, str> {
    let element = &node.element;
    match (&element.name, &element.kind) {
        (Some(name), _) => Cow::Borrowed(name),
        (
            None,
            Kind::Button { label }
            | Kind::CheckBox { label, .. }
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
