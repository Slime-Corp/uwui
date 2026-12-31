//! A style sheet read from KDL, after the rules that [`super`]'s documentation gives: its rules, each
//! a node whose children are `select` and the groups of a [`Style`], read by the code that
//! `uwui-macros`'s derives generate for each struct and enum of a style, and by the readers here of
//! each type of a leaf ([`Field`]), of shadows and of selectors
//! (`docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md`). Each error is placed
//! at its line and gathered, up to [`DocumentErrors::MOST`], the fields written rightly read still.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::behaviour::is_kinds_name;
use crate::color::Color;
use uwui_kdl::{Entry, Node, Value as Kdl};

pub(crate) use super::values::Refusal;
use super::values::{self, Group, ThemeValue, Values, number, shown, theme_name};
use super::{Ancestor, KindRef, Rule, Selector, StateName, StyleSheet, reads};
use crate::document::{DocumentError, DocumentErrors, Fault, closest, one_of};
use crate::style::{Dimension, Shadow, Style, Track};

/// What a number of a style measures, as the derive marks its field: what a value written there,
/// or named, must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    /// Logical pixels, bare or `(px)`; a theme's `length`.
    Length,
    /// Seconds, written `(ms)` or `(s)`, never negative; a theme's `duration`.
    Duration,
    /// A number without a unit; a theme's `number`.
    Number,
}

/// A document being read: the themes' values that it names, and the errors found, each placed in
/// its text.
pub(crate) struct Reading<'a> {
    pub(crate) values: &'a Values,
    /// The kinds that a selector names.
    kinds: &'a [(&'a str, KindRef)],
    /// The kind that the rule being read selects.
    pub(crate) selected: Selected,
    name: &'a str,
    text: &'a str,
    errors: &'a mut DocumentErrors,
}

/// The kind that a rule selects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Selected {
    /// It names none.
    Any,
    /// It names one that is none, which was told.
    Unknown,
    Kind(KindRef),
}

impl Reading<'_> {
    /// Keeps the error `fault`, placed at its line, up to the errors' cap.
    pub(crate) fn fail(&mut self, (offset, fault): Refusal) {
        self.fail_with(offset, |_| fault);
    }

    /// Keeps the error at the byte `offset` whose fault `fault` writes from the document's text, up
    /// to the errors' cap; past it, `fault` is not called: a message that names the line of another
    /// place reads the text up to it, which a document of many errors would pay for each.
    fn fail_with(&mut self, offset: usize, fault: impl FnOnce(&str) -> Fault) {
        let (name, text) = (self.name, self.text);
        self.errors
            .push_with(|| DocumentError::at(name, text, offset, fault(text)));
    }

    /// Keeps the error that `what`, given before at the byte `first`, is given again at `offset`.
    fn twice(&mut self, offset: usize, what: impl FnOnce() -> String, first: usize) {
        self.fail_with(offset, |text| {
            Fault::new(
                format!(
                    "{} is given twice, first at line {}",
                    what(),
                    line(text, first)
                ),
                "keep one of the two",
            )
        });
    }
}

/// Where a field is written: a property, or a child node.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Item<'d, 't> {
    Property(Entry<'d, 't>),
    Node(Node<'d, 't>),
}

impl Item<'_, '_> {
    /// The byte where it starts.
    pub(crate) fn offset(&self) -> usize {
        match self {
            Self::Property(entry) => entry.span().start,
            Self::Node(node) => node.span().start,
        }
    }
}

/// A type of a style's leaf, as a document writes it: a value, as a property or an argument, or a
/// child node.
pub(crate) trait Field: Sized {
    /// Whether it is written as a child node, rather than a property.
    const NODE: bool = false;

    /// The value that `entry` writes, a property or an argument, of `measure` where it is a
    /// number; a type that is no number, or reads its own numbers, a size, does not read
    /// `measure`.
    fn from_entry(
        entry: &Entry<'_, '_>,
        measure: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        let _ = (measure, reading);
        Err((
            entry.span().start,
            Fault::new("a property here", "write it as a child node"),
        ))
    }

    /// The value that the child node `node` writes; none where it is wrong, its errors kept in
    /// `reading`.
    fn from_node(node: &Node<'_, '_>, measure: Measure, reading: &mut Reading<'_>) -> Option<Self> {
        let _ = measure;
        reading.fail((
            node.span().start,
            Fault::new("a child node here", "write it as a property"),
        ));
        None
    }
}

/// Reads the rules of the style sheet `text`, named `name` in its errors, the themes' values that
/// they name from `values`, the kinds that its selectors name among `kinds`, each error kept in `errors`; none from a sheet of a later version than
/// [`StyleSheet::VERSION`].
pub(crate) fn read(
    name: &str,
    text: &str,
    values: &Values,
    kinds: &[(&str, KindRef)],
    errors: &mut DocumentErrors,
) -> Vec<Rule> {
    let document = match uwui_kdl::read(text) {
        Ok(document) => document,
        Err(error) => {
            errors.push(DocumentError::unreadable(name, error));
            return Vec::new();
        }
    };
    let Some(nodes) = StyleSheet::FORMAT.nodes(&document, name, text, errors) else {
        return Vec::new();
    };
    let mut reading = Reading {
        values,
        kinds,
        selected: Selected::Any,
        name,
        text,
        errors,
    };
    let mut rules = Vec::new();
    // Each rule's name, borrowed from the text where it holds no escape, and where it starts.
    let mut names: HashMap<Cow<'_, str>, usize> = HashMap::new();
    for node in nodes {
        let rule = node.name().text();
        let start = node.span().start;
        if let Some(&first) = names.get(&rule) {
            reading.twice(start, || format!("the rule `{rule}`"), first);
            continue;
        }
        names.insert(rule, start);
        reading.selected = Selected::Any;
        let mut selector = None;
        for child in node
            .children()
            .filter(|child| child.name().text() == "select")
        {
            if let Some(&(_, first)) = selector.as_ref() {
                let what = || "`select`, in one rule,".to_owned();
                reading.twice(child.span().start, what, first);
            } else {
                selector = Some((read_selector(&child, &mut reading), child.span().start));
            }
        }
        let selector = selector.map(|(selector, _)| selector).unwrap_or_default();
        let mut declarations = Vec::new();
        let mut places = Vec::new();
        Style::read_fields(&node, &mut reading, &["select"], &mut |declaration, at| {
            declarations.push(declaration);
            places.push(at);
        });
        if let Some(kind) = selector.kind {
            for (declaration, &at) in declarations.iter().zip(&places) {
                if !reads(kind, declaration) {
                    let path = declaration.path();
                    let message = format!("a `{kind:?}` never reads `{path}`, which its rule sets");
                    let fix = "leave it out, or select a kind that reads it";
                    reading.fail((at, Fault::new(message, fix)));
                }
            }
        }
        rules.push(Rule {
            selector,
            declarations,
        });
    }
    rules
}

/// The line of the byte `offset` of `text`.
fn line(text: &str, offset: usize) -> u32 {
    values::line(text, offset).0
}

/// What is wrong with a type written on `name`, which takes none.
fn no_type(name: &str) -> Fault {
    Fault::new(
        format!("`{name}` takes no type"),
        "leave the parentheses before it out",
    )
}

/// What is wrong with the field `field` written as a property.
fn not_a_property(field: &str) -> Fault {
    Fault::new(
        format!("`{field}` is a child node, not a property"),
        format!("write `{field} …` in the block, between `{{` and `}}`"),
    )
}

/// Reads the fields that `node` writes, its properties and its children, each named among
/// `fields`, `(name, whether it is written as a child node)`, giving `read` each field's place in
/// `fields` and where it is written; the children named in `also` are left to the caller. A node's
/// type, its arguments, a field given twice, written in the wrong form, or of no name among them,
/// are refused.
pub(crate) fn fields<'d, 't>(
    node: &Node<'d, 't>,
    reading: &mut Reading<'_>,
    fields: &[(&str, bool)],
    also: &[&str],
    read: &mut dyn FnMut(usize, Item<'d, 't>, &mut Reading<'_>),
) {
    let at = node.span().start;
    let name = node.name().text();
    if node.annotation().is_some() {
        reading.fail((at, no_type(&name)));
    }
    // Where each field was first given, by its place among `fields`.
    let mut given: Vec<Option<usize>> = vec![None; fields.len()];
    let items = node
        .entries()
        .map(Item::Property)
        .chain(node.children().map(Item::Node));
    for item in items {
        let field = match &item {
            Item::Property(entry) => match entry.name() {
                Some(field) => field.text(),
                None => {
                    reading.fail((
                        entry.span().start,
                        Fault::new(
                            format!("`{name}` holds fields, and this value names none"),
                            "write it as a property, `field=value`, or as a child node",
                        ),
                    ));
                    continue;
                }
            },
            Item::Node(child) => child.name().text(),
        };
        let offset = item.offset();
        if also.contains(&field.as_ref()) {
            // The caller reads these children; written as a property, it would read nothing.
            if let Item::Property(_) = item {
                reading.fail((offset, not_a_property(&field)));
            }
            continue;
        }
        let Some(index) = fields.iter().position(|(known, _)| *known == field) else {
            let known = also
                .iter()
                .chain(fields.iter().map(|(known, _)| known))
                .copied();
            let fault = Fault::new(
                format!("`{name}` holds no `{field}`"),
                one_of(&field, known),
            );
            reading.fail((offset, fault));
            continue;
        };
        if let Some(first) = given[index] {
            reading.twice(offset, || format!("`{field}`, in `{name}`,"), first);
            continue;
        }
        given[index] = Some(offset);
        match (&item, fields[index].1) {
            (Item::Property(_), true) => reading.fail((offset, not_a_property(&field))),
            (Item::Node(_), false) => reading.fail((
                offset,
                Fault::new(
                    format!("`{field}` is a property, not a child node"),
                    format!("write `{field}=…` on the line of `{name}`, before its block"),
                ),
            )),
            _ => read(index, item, reading),
        }
    }
}

/// Reads the leaf of the type `T` that `item` writes, of `measure`, giving `out` its value; keeps
/// its errors in `reading`.
pub(crate) fn leaf<T: Field>(
    item: Item<'_, '_>,
    measure: Measure,
    reading: &mut Reading<'_>,
    out: &mut dyn FnMut(T),
) {
    match item {
        Item::Property(entry) => match T::from_entry(&entry, measure, reading) {
            Ok(value) => out(value),
            Err(fault) => reading.fail(fault),
        },
        Item::Node(node) => {
            if let Some(value) = T::from_node(&node, measure, reading) {
                out(value);
            }
        }
    }
}

/// Reads the array of `N` elements of the type `T` that `item`, a child node, writes as its
/// arguments, each of `measure`; none where it is wrong, its errors kept in `reading`.
pub(crate) fn array<T: Field, const N: usize>(
    item: Item<'_, '_>,
    measure: Measure,
    reading: &mut Reading<'_>,
) -> Option<[T; N]> {
    let Item::Node(node) = item else {
        return None;
    };
    let elements: Vec<T> = arguments(&node, measure, reading)?;
    let count = elements.len();
    elements.try_into().ok().or_else(|| {
        reading.fail((
            node.span().start,
            Fault::new(
                format!("`{}` holds {N} values, not {count}", node.name().text()),
                format!("write {N} values after it"),
            ),
        ));
        None
    })
}

/// The values that `node` writes as its arguments, each of the type `T` and of `measure`; none where
/// it is wrong, its errors kept in `reading`. A node of arguments has no type, property or block.
fn arguments<T: Field>(
    node: &Node<'_, '_>,
    measure: Measure,
    reading: &mut Reading<'_>,
) -> Option<Vec<T>> {
    let name = node.name().text();
    let mut whole = true;
    if node.annotation().is_some() {
        reading.fail((node.span().start, no_type(&name)));
        whole = false;
    }
    if node.children().len() > 0 {
        reading.fail((
            node.span().start,
            Fault::new(
                format!("`{name}` holds its values as arguments, not in a block"),
                format!("write them after its name, `{name} 4 4`"),
            ),
        ));
        whole = false;
    }
    let mut values = Vec::with_capacity(node.entries().len());
    for entry in node.entries() {
        if entry.name().is_some() {
            reading.fail((
                entry.span().start,
                Fault::new(
                    format!("`{name}` holds its values as arguments, not properties"),
                    "write the value alone, without `name=`",
                ),
            ));
            whole = false;
            continue;
        }
        match T::from_entry(&entry, measure, reading) {
            Ok(value) => values.push(value),
            Err(fault) => {
                reading.fail(fault);
                whole = false;
            }
        }
    }
    whole.then_some(values)
}

/// The theme's value named `name`, of `group`, for the entry at `at`.
fn named<'v>(
    reading: &'v Reading<'_>,
    name: &str,
    group: Group,
    at: usize,
) -> Result<&'v ThemeValue, Refusal> {
    match reading.values.get(name) {
        Some(value) if value.group() == group => Ok(value),
        Some(value) => Err((
            at,
            Fault::new(
                format!(
                    "`${name}` is {}, where {} goes",
                    value.group().a(),
                    group.a()
                ),
                format!("name {} of the themes, or write one", group.a()),
            ),
        )),
        None => {
            let read = if reading.errors.is_full() {
                0
            } else {
                usize::MAX
            };
            let known = reading.values.names(group).take(read);
            Err((at, values::given_by_none(name, group, known)))
        }
    }
}

/// The value of a theme's `name` of a number's `group`, in an `f32`.
fn named_number(
    reading: &Reading<'_>,
    name: &str,
    group: Group,
    at: usize,
) -> Result<f32, Refusal> {
    match named(reading, name, group, at)? {
        ThemeValue::Length(number) | ThemeValue::Duration(number) | ThemeValue::Number(number) => {
            Ok(*number)
        }
        _ => unreachable!("a value of a number's group is a number"),
    }
}

impl Field for f32 {
    fn from_entry(
        entry: &Entry<'_, '_>,
        measure: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        let group = match measure {
            Measure::Length => Group::Length,
            Measure::Duration => Group::Duration,
            Measure::Number => Group::Number,
        };
        match theme_name(entry)? {
            Some(name) => named_number(reading, &name, group, entry.span().start),
            None => number(entry, group),
        }
    }
}

impl Field for u16 {
    fn from_entry(
        entry: &Entry<'_, '_>,
        _: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        let at = entry.span().start;
        let whole = |number: f64| {
            (number.fract() == 0.0 && (0.0..=f64::from(u16::MAX)).contains(&number))
                .then_some(number as u16)
        };
        if let Some(name) = theme_name(entry)? {
            let number = named_number(reading, &name, Group::Number, at)?;
            return whole(f64::from(number)).ok_or_else(|| {
                (
                    at,
                    Fault::new(
                        format!("`${name}` is {number}, not a whole number from 0 to 65535"),
                        "name a whole number of the themes, or write one",
                    ),
                )
            });
        }
        let written = match entry.value() {
            Kdl::Number(written) if entry.annotation().is_none() => whole(written.to_f64()),
            // What a number refuses, a unit or another value, is told as it tells it.
            _ => number(entry, Group::Number).map(|_| None)?,
        };
        written.ok_or_else(|| {
            (
                at,
                Fault::new(
                    format!("{} is no whole number from 0 to 65535", shown(entry)),
                    "write a whole number from 0 to 65535",
                ),
            )
        })
    }
}

impl Field for bool {
    fn from_entry(entry: &Entry<'_, '_>, _: Measure, _: &Reading<'_>) -> Result<Self, Refusal> {
        match entry.value() {
            Kdl::Bool(value) if entry.annotation().is_none() => Ok(value),
            _ => Err((
                entry.span().start,
                Fault::new(
                    format!("{} is neither true nor false", shown(entry)),
                    "write `#true` or `#false`",
                ),
            )),
        }
    }
}

impl Field for String {
    fn from_entry(
        entry: &Entry<'_, '_>,
        _: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        let at = entry.span().start;
        if let Some(name) = theme_name(entry)? {
            return match named(reading, &name, Group::Text, at)? {
                ThemeValue::Text(text) => Ok(text.clone()),
                _ => unreachable!("a value of the group `text` is a text"),
            };
        }
        let Kdl::String(string) = entry.value() else {
            return Err((at, values::not_of(entry, Group::Text)));
        };
        if let Some(unit) = entry.annotation() {
            return Err((at, values::no_unit(Group::Text, &unit.text())));
        }
        let text = string.text();
        // `$$` writes a text that starts with `$`.
        Ok(text.trim_prefix('$').to_owned())
    }
}

impl Field for Color {
    fn from_entry(
        entry: &Entry<'_, '_>,
        _: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        let at = entry.span().start;
        if let Some(name) = theme_name(entry)? {
            return match named(reading, &name, Group::Color, at)? {
                ThemeValue::Color(color) => Ok(*color),
                _ => unreachable!("a value of the group `color` is a color"),
            };
        }
        let Kdl::String(string) = entry.value() else {
            return Err((at, values::not_of(entry, Group::Color)));
        };
        if let Some(unit) = entry.annotation() {
            return Err((at, values::no_unit(Group::Color, &unit.text())));
        }
        values::color(&string.text(), reading.values, !reading.errors.is_full())
            .map_err(|fault| (at, fault))
    }
}

/// The length that `entry` names or writes where a size or a track goes, `$name` or a number bare
/// or `(px)`; else the number that it writes in `unit`, `%` or `fr`, which the caller reads.
///
/// # Errors
///
/// Another unit, or what is not a number, where `what`, a size or a track, goes, which `fix` says how
/// to write; a length or a number in `unit` past [`values::LONGEST`] either way, whose layout would hold no finite place.
fn length_or(
    entry: &Entry<'_, '_>,
    reading: &Reading<'_>,
    unit: &str,
    (what, fix): (&str, &str),
) -> Result<Result<f32, f64>, Refusal> {
    let at = entry.span().start;
    if let Some(name) = theme_name(entry)? {
        return named_number(reading, &name, Group::Length, at).map(Ok);
    }
    let Kdl::Number(written) = entry.value() else {
        return Err((
            at,
            Fault::new(format!("{} is no {what}", shown(entry)), fix),
        ));
    };
    match entry.annotation().map(|annotation| annotation.text()) {
        None => number(entry, Group::Length).map(Ok),
        Some(written_unit) if written_unit == "px" => number(entry, Group::Length).map(Ok),
        Some(written_unit) if written_unit == unit => {
            let value = written.to_f64();
            let most = values::LONGEST;
            if value.is_nan() || value.abs() > f64::from(most) {
                return Err((
                    at,
                    Fault::new(
                        format!("more than {most} `({unit})`"),
                        format!("write {most} at most"),
                    ),
                ));
            }
            Ok(Err(value))
        }
        Some(other) => Err((
            at,
            Fault::new(format!("`({other})` is no unit of a {what}"), fix),
        )),
    }
}

/// Whether `entry` writes `Auto`, as a size or a track does.
fn auto(entry: &Entry<'_, '_>) -> bool {
    matches!(entry.value(), Kdl::String(string) if string.text() == "Auto")
        && entry.annotation().is_none()
}

impl Field for Dimension {
    fn from_entry(
        entry: &Entry<'_, '_>,
        _: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        if auto(entry) {
            return Ok(Self::Auto);
        }
        let what = (
            "size",
            "write `Auto`, a length, `120`, or a share of its parent's, `(%)50`",
        );
        Ok(match length_or(entry, reading, "%", what)? {
            Ok(pixels) => Self::Pixels(pixels),
            // A share divided in `f64` and rounded once: `(%)0.7` is the `f32` nearest 0.007, as
            // a share written `0.007` is.
            Err(percent) => Self::Share((percent / 100.0) as f32),
        })
    }
}

impl Field for Track {
    fn from_entry(
        entry: &Entry<'_, '_>,
        _: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        if auto(entry) {
            return Ok(Self::Auto);
        }
        let what = (
            "track",
            "write `Auto`, a length, `120`, or a share of the space left, `(fr)1`",
        );
        Ok(match length_or(entry, reading, "fr", what)? {
            Ok(pixels) => Self::Pixels(pixels),
            Err(fraction) => Self::Fraction(fraction as f32),
        })
    }
}

/// An option left out is left as it is; `#null` empties it, `align_self=#null`, `shadow #null`.
impl<T: Field> Field for Option<T> {
    const NODE: bool = T::NODE;

    fn from_entry(
        entry: &Entry<'_, '_>,
        measure: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        if matches!(entry.value(), Kdl::Null) && entry.annotation().is_none() {
            return Ok(None);
        }
        T::from_entry(entry, measure, reading).map(Some)
    }

    fn from_node(node: &Node<'_, '_>, measure: Measure, reading: &mut Reading<'_>) -> Option<Self> {
        let null =
            |entry: &Entry<'_, '_>| entry.name().is_none() && matches!(entry.value(), Kdl::Null);
        if node.entries().any(|entry| null(&entry)) {
            let alone = node.entries().len() == 1
                && node.entries().all(|entry| entry.annotation().is_none())
                && node.children().len() == 0
                && node.annotation().is_none();
            if alone {
                return Some(None);
            }
            reading.fail((
                node.span().start,
                Fault::new(
                    "`#null` empties it, and other values are written with it",
                    format!(
                        "write `{} #null` alone, or leave `#null` out",
                        node.name().text()
                    ),
                ),
            ));
            return None;
        }
        T::from_node(node, measure, reading).map(Some)
    }
}

/// A list of values is a child node whose arguments are its elements, `fonts Geist "Geist Mono"`.
impl<T: Field> Field for Vec<T> {
    const NODE: bool = true;

    fn from_node(node: &Node<'_, '_>, measure: Measure, reading: &mut Reading<'_>) -> Option<Self> {
        arguments(node, measure, reading)
    }
}

/// A shadow is a child node, set whole: what it leaves out takes [`Shadow::default`]'s value,
/// `shadow color=$shadow blur=8 { offset 0 4 }`.
impl Field for Shadow {
    const NODE: bool = true;

    fn from_node(node: &Node<'_, '_>, _: Measure, reading: &mut Reading<'_>) -> Option<Self> {
        const FIELDS: &[(&str, bool)] = &[
            ("color", false),
            ("offset", true),
            ("blur", false),
            ("spread", false),
        ];
        // A field written wrongly is kept in `reading`, which refuses the sheet: the shadow
        // read of the others is not used.
        let mut shadow = Self::default();
        fields(
            node,
            reading,
            FIELDS,
            &[],
            &mut |index, item, reading| match index {
                0 => leaf(item, Measure::Length, reading, &mut |color| {
                    shadow.color = color
                }),
                1 => {
                    if let Some(offset) = array::<f32, 2>(item, Measure::Length, reading) {
                        shadow.offset = offset;
                    }
                }
                2 => leaf(item, Measure::Length, reading, &mut |blur| {
                    shadow.blur = blur
                }),
                _ => leaf(item, Measure::Length, reading, &mut |spread| {
                    shadow.spread = spread
                }),
            },
        );
        Some(shadow)
    }
}

/// The variant of `variants`, `(name, variant)`, that `entry` names by its identifier.
pub(crate) fn identifier<T: Copy>(
    entry: &Entry<'_, '_>,
    variants: &[(&str, T)],
) -> Result<T, Refusal> {
    let at = entry.span().start;
    let one_of = |written: &str| one_of(written, variants.iter().map(|&(name, _)| name));
    let Kdl::String(string) = entry.value() else {
        return Err((
            at,
            Fault::new(
                format!("{} is not one of the names that go here", shown(entry)),
                one_of(""),
            ),
        ));
    };
    if entry.annotation().is_some() {
        return Err((
            at,
            Fault::new(
                "a name takes no type",
                "leave the parentheses before it out",
            ),
        ));
    }
    let text = string.text();
    variants
        .iter()
        .find(|(name, _)| *name == text)
        .map(|&(_, variant)| variant)
        .ok_or_else(|| {
            (
                at,
                Fault::new(
                    format!("`{text}` is not one of the names that go here"),
                    one_of(&text),
                ),
            )
        })
}

/// The kind of `kinds` that `entry` names. One that a crate would declare is told as such: forgetting to is
/// likelier than a wrong letter.
fn read_kind(entry: &Entry<'_, '_>, kinds: &[(&str, KindRef)]) -> Result<KindRef, Refusal> {
    identifier(entry, kinds).map_err(|refusal| {
        let name = match entry.value() {
            Kdl::String(string) if entry.annotation().is_none() => string.text(),
            _ => return refusal,
        };
        if !is_kinds_name(&name) {
            return refusal;
        }
        let declare = "give the kinds of its crate to `Ui::declare_kinds`, or to the look of the host, before \
                       the sheet";
        let fix = match closest(&name, kinds.iter().map(|&(known, _)| known)) {
            Some(known) => format!("write `{known}`, or {declare}"),
            None => declare.to_owned(),
        };
        let message = format!("no crate declares the kind `{name}`");
        (entry.span().start, Fault::new(message, fix))
    })
}

/// The name of a class or a key that `entry` writes in a selector. A theme's value is named where a
/// value goes, never in a name: a name that starts with `$` is refused, without an escape, so that
/// a name written as a value is written, `classes $panel`, is not taken as a class that selects
/// nothing.
fn selector_text(entry: &Entry<'_, '_>) -> Result<String, Refusal> {
    let at = entry.span().start;
    let Kdl::String(string) = entry.value() else {
        return Err((
            at,
            Fault::new(
                format!("{} is no name", shown(entry)),
                "write a name, in quotes where KDL does not take it bare",
            ),
        ));
    };
    if entry.annotation().is_some() {
        return Err((
            at,
            Fault::new(
                "a name takes no type",
                "leave the parentheses before it out",
            ),
        ));
    }
    let text = string.text();
    if text.starts_with('$') {
        return Err((
            at,
            Fault::new(
                format!("`{text}` starts with `$`, which names a theme's value, never a name"),
                format!("write `{}`", text.trim_start_matches('$')),
            ),
        ));
    }
    Ok(text.into_owned())
}

/// The selector that `node`, a rule's `select`, writes: `kind=Button key=tabs`, `classes a b`,
/// `states Hovered`, `inside kind=Menu class=toolbar`. A numbered key is a whole number, `key=3`.
fn read_selector(node: &Node<'_, '_>, reading: &mut Reading<'_>) -> Selector {
    const FIELDS: &[(&str, bool)] = &[
        ("kind", false),
        ("classes", true),
        ("key", false),
        ("states", true),
        ("inside", true),
    ];
    let mut selector = Selector::default();
    fields(
        node,
        reading,
        FIELDS,
        &[],
        &mut |index, item, reading| match (index, item) {
            (0, Item::Property(entry)) => match read_kind(&entry, reading.kinds) {
                Ok(kind) => {
                    selector.kind = Some(kind);
                    reading.selected = Selected::Kind(kind);
                }
                Err(fault) => {
                    reading.selected = Selected::Unknown;
                    reading.fail(fault);
                }
            },
            (1, Item::Node(node)) => {
                let mut classes = Vec::new();
                if let Some(entries) = selector_arguments(&node, reading) {
                    for entry in entries {
                        match selector_text(&entry) {
                            Ok(class) => classes.push(class),
                            Err(fault) => reading.fail(fault),
                        }
                    }
                }
                selector.classes = classes;
            }
            (2, Item::Property(entry)) => match key(&entry) {
                Ok(key) => selector.key = Some(key),
                Err(fault) => reading.fail(fault),
            },
            (3, Item::Node(node)) => {
                if let Some(states) = arguments::<StateName>(&node, Measure::Length, reading) {
                    selector.states = states;
                }
            }
            (_, Item::Node(node)) => selector.inside = Some(read_ancestor(&node, reading)),
            (_, Item::Property(_)) => unreachable!("`fields` gives each field in its form"),
        },
    );
    selector
}

/// The entries of `node`, a list of names in a selector, checked as a list of values is.
fn selector_arguments<'d, 't>(
    node: &Node<'d, 't>,
    reading: &mut Reading<'_>,
) -> Option<Vec<Entry<'d, 't>>> {
    let name = node.name().text();
    if node.annotation().is_some() || node.children().len() > 0 {
        reading.fail((
            node.span().start,
            Fault::new(
                format!("`{name}` holds its names as arguments alone"),
                format!("write them after it, `{name} one two`"),
            ),
        ));
        return None;
    }
    let mut entries = Vec::new();
    for entry in node.entries() {
        if entry.name().is_some() {
            reading.fail((
                entry.span().start,
                Fault::new(
                    format!("`{name}` holds its names as arguments, not properties"),
                    "write the name alone, without `name=`",
                ),
            ));
            return None;
        }
        entries.push(entry);
    }
    Some(entries)
}

/// A selector's key as the cascade names it: a name as it is, a number after `#`; a numbered key
/// is written as a whole number, `key=3`, and a name never starts with `#`.
fn key(entry: &Entry<'_, '_>) -> Result<String, Refusal> {
    let at = entry.span().start;
    if let Kdl::Number(number) = entry.value() {
        return match (number.to_i64(), entry.annotation()) {
            (Some(index), None) if index >= 0 => Ok(format!("#{index}")),
            _ => Err((
                at,
                Fault::new(
                    format!("{} is no numbered key", shown(entry)),
                    "write a whole number from 0, `key=3`",
                ),
            )),
        };
    }
    let key = selector_text(entry)?;
    if key.starts_with('#') {
        return Err((
            at,
            Fault::new(
                format!("`{key}` starts with `#`, which no key's name does"),
                "write a numbered key as a number, `key=3`",
            ),
        ));
    }
    Ok(key)
}

/// The ancestor that `node`, a selector's `inside`, asks for: `inside kind=Menu class=toolbar`.
fn read_ancestor(node: &Node<'_, '_>, reading: &mut Reading<'_>) -> Ancestor {
    const FIELDS: &[(&str, bool)] = &[("kind", false), ("class", false)];
    let mut ancestor = Ancestor::default();
    fields(node, reading, FIELDS, &[], &mut |index, item, reading| {
        let Item::Property(entry) = item else {
            return;
        };
        let read = if index == 0 {
            read_kind(&entry, reading.kinds).map(|kind| ancestor.kind = Some(kind))
        } else {
            selector_text(&entry).map(|class| ancestor.class = Some(class))
        };
        if let Err(fault) = read {
            reading.fail(fault);
        }
    });
    ancestor
}
