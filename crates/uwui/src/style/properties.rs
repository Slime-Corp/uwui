//! The values that a style holds of the properties that a kind has of its own
//! ([`Properties`](crate::behaviour::Properties)), beside the fields that every kind's has.
//!
//! [`Style`](super::Style)'s derive takes them for a struct of fields as its others: what a rule, or an
//! element's own style, sets is a declaration, applied in the same order. Their number changes from a kind to
//! another, so that the derive counts none of them: a declaration's leaf comes after the last of the style's.

use super::Colors;
use crate::behaviour::{MOST_PROPERTIES, Properties, PropertyReader, PropertySpec};
use crate::color::Color;
use crate::document::Fault;
use crate::style::Same;
use crate::theme::sheet::{self, Field, Item, Measure, Reading, Selected};
use crate::theme::{KindId, Resolved, TokenValues};
use uwui_kdl::{Entry, Node};

/// The value of each of a kind's properties, in the order of its list; none for a kind that has none, and
/// for an element that was never styled.
#[derive(Clone, Debug, Default)]
pub(crate) struct PropertyValues {
    list: &'static [PropertySpec],
    values: Vec<Resolved>,
}

/// One of them, set to a value.
#[derive(Clone, Debug)]
pub(crate) struct PropertyValuesDeclaration {
    pub(crate) property: &'static PropertySpec,
    pub(crate) value: Resolved,
}

impl PropertyValues {
    /// Counted apart ([`MOST_PROPERTIES`]).
    pub(crate) const LEAVES: usize = 0;

    /// Those of `list`, each at what it is where nothing sets it, the tokens' values in `tokens`.
    pub(crate) fn at_rest(list: &'static [PropertySpec], tokens: &TokenValues) -> Self {
        let value = |property: &PropertySpec| {
            let token = property.token.erase();
            token.fallback_value(&|name, kind| tokens.get(name, kind))
        };
        Self {
            list,
            values: list.iter().map(value).collect(),
        }
    }

    /// Whether `property` is one of them.
    pub(crate) fn has(&self, property: &PropertySpec) -> bool {
        self.list
            .first()
            .is_some_and(|first| first.of == property.of)
    }

    /// Them as `P`, the struct that lists them.
    #[track_caller]
    pub(crate) fn read<P: Properties>(&self) -> P {
        assert!(
            P::LIST.first().is_some_and(|first| self.has(first)),
            "a widget reads `{0}`, which its kind does not name\n  fix: name it in its `KindSpec`, \
             `.own::<{0}>()`",
            std::any::type_name::<P>()
        );
        P::read(&mut PropertyReader(self.values.iter()))
    }

    /// Them with those that do not lay out as in `rest`; none where they are so already.
    pub(crate) fn that_lay_out(&self, rest: &Self) -> Option<Self> {
        let mut only = self.clone();
        for ((property, value), rest) in self.list.iter().zip(&mut only.values).zip(&rest.values) {
            if !property.lays_out {
                *value = *rest;
            }
        }
        (!only.same(self)).then_some(only)
    }

    /// Those that are colors, which a transition moves.
    pub(crate) fn colors(&self) -> impl Iterator<Item = Color> {
        self.values.iter().filter_map(|value| match value {
            Resolved::Color(color) => Some(*color),
            _ => None,
        })
    }

    /// Sets those that are colors, in their order, to `colors`.
    pub(crate) fn set_colors(&mut self, colors: impl IntoIterator<Item = Color>) {
        let ours = self.values.iter_mut().filter_map(|value| match value {
            Resolved::Color(color) => Some(color),
            _ => None,
        });
        for (color, to) in ours.zip(colors) {
            *color = to;
        }
    }

    /// See the derive's.
    #[cfg(test)]
    pub(crate) fn declared(&self, base: &Self, out: &mut dyn FnMut(PropertyValuesDeclaration)) {
        for ((property, &value), before) in self.list.iter().zip(&self.values).zip(&base.values) {
            if !value.same(before) {
                out(PropertyValuesDeclaration { property, value });
            }
        }
    }

    /// Reads what `node`, the `own` of a rule, sets of the properties of the kind that the rule selects.
    pub(crate) fn read_fields(
        node: &Node<'_, '_>,
        reading: &mut Reading<'_>,
        also: &[&str],
        out: &mut dyn FnMut(PropertyValuesDeclaration, usize),
    ) {
        let at = node.span().start;
        let list = match reading.selected {
            Selected::Kind(kind) => kind.properties(),
            // Told at the name: what its kind has is not known.
            Selected::Unknown => return,
            Selected::Any => {
                reading.fail((
                    at,
                    Fault::new(
                        "`own` sets the properties that a kind has of its own, and this rule names no kind",
                        "name the one that has them, `select kind=…`",
                    ),
                ));
                return;
            }
        };
        if list.is_empty() {
            let Selected::Kind(kind) = reading.selected else {
                return;
            };
            reading.fail((
                at,
                Fault::new(
                    format!("a `{kind:?}` has no property of its own"),
                    "leave `own` out, or select the kind that has them",
                ),
            ));
            return;
        }
        let names: Vec<(&str, bool)> = list.iter().map(|each| (each.name(), false)).collect();
        sheet::fields(node, reading, &names, also, &mut |index, item, reading| {
            let (Item::Property(entry), property) = (item, &list[index]) else {
                return;
            };
            match value(&entry, property.token.erase().kind, reading) {
                Ok(value) => out(
                    PropertyValuesDeclaration { property, value },
                    entry.span().start,
                ),
                Err(refusal) => reading.fail(refusal),
            }
        });
    }
}

/// The value of `kind` that `entry` writes.
fn value(
    entry: &Entry<'_, '_>,
    kind: KindId,
    reading: &Reading<'_>,
) -> Result<Resolved, sheet::Refusal> {
    let number = |measure| f32::from_entry(entry, measure, reading);
    Ok(match kind {
        KindId::Color => Resolved::Color(Color::from_entry(entry, Measure::Length, reading)?),
        KindId::Length => Resolved::Length(number(Measure::Length)?),
        KindId::Number => Resolved::Number(number(Measure::Number)?),
        KindId::Duration => {
            let time = std::time::Duration::try_from_secs_f32(number(Measure::Duration)?);
            Resolved::Duration(time.map_err(|_| {
                (
                    entry.span().start,
                    Fault::new("a duration longer than any time", "write a shorter one"),
                )
            })?)
        }
    })
}

impl PropertyValuesDeclaration {
    /// Sets the property that it names, where `target` has it.
    pub(crate) fn apply(&self, target: &mut PropertyValues) {
        if target.has(self.property) {
            target.values[usize::from(self.property.place)] = self.value;
        }
    }

    pub(crate) fn path(&self) -> String {
        self.property.name().to_owned()
    }

    pub(crate) fn leaf(&self) -> usize {
        usize::from(self.property.place)
    }
}

impl Same for PropertyValuesDeclaration {
    fn same(&self, other: &Self) -> bool {
        (self.property.of, self.property.place) == (other.property.of, other.property.place)
            && self.value.same(&other.value)
    }
}

impl PropertyValues {
    /// Whether `other` holds the values of the same properties.
    fn alike(&self, other: &Self) -> bool {
        self.list.first().map(|first| first.of) == other.list.first().map(|first| first.of)
    }
}

impl PartialEq for PropertyValues {
    fn eq(&self, other: &Self) -> bool {
        self.alike(other) && self.values == other.values
    }
}

impl Same for PropertyValues {
    fn same(&self, other: &Self) -> bool {
        self.alike(other)
            && (self.values.iter().zip(&other.values)).all(|(value, other)| value.same(other))
    }
}

/// None by the derive's list, whose number is the same for every style: a transition moves them apart
/// ([`PropertyValues::colors`]).
impl Colors for PropertyValues {
    const COUNT: usize = 0;

    fn read(&self, _: &mut dyn FnMut(Color)) {}

    fn write(&mut self, _: &mut dyn FnMut() -> Color) {}

    #[cfg(test)]
    fn paths(_: &str, _: &mut dyn FnMut(String)) {}
}

const _: () = assert!(
    MOST_PROPERTIES <= u8::MAX as usize,
    "a place fits in a byte"
);
