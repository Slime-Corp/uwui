//! What a rule selects, read from its `select`.

use super::super::{Ancestor, KindRef, Selector, StateName};
use super::{
    Field, Item, Measure, Reading, Refusal, Selected, arguments, fields, identifier, shown,
};
use crate::behaviour::{is_kinds_name, is_states_name};
use crate::document::{Fault, closest};
use uwui_kdl::{Entry, Node, Value as Kdl};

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
pub(super) fn read_selector(node: &Node<'_, '_>, reading: &mut Reading<'_>) -> Selector {
    const FIELDS: &[(&str, bool)] = &[
        ("kind", false),
        ("classes", true),
        ("key", false),
        ("states", true),
        ("inside", true),
        ("part", false),
    ];
    let mut part = None;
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
                for state in arguments(&node, Measure::Length, reading).unwrap_or_default() {
                    match state {
                        State::Any(state) => selector.states.push(state),
                        State::Own(bit) => selector.own_states |= bit,
                    }
                }
            }
            (5, Item::Property(entry)) => part = Some(entry),
            (_, Item::Node(node)) => selector.inside = Some(read_ancestor(&node, reading)),
            (_, Item::Property(_)) => unreachable!("`fields` gives each field in its form"),
        },
    );
    // Once its kind is known, whichever is written first.
    if let Some(entry) = part {
        match read_part(&entry, reading) {
            Ok(part) => selector.part = part,
            Err(fault) => reading.fail(fault),
        }
    }
    selector
}

/// The part, or the piece of the look's own, that `entry` names of the kind that its rule selects; none of a
/// kind that was refused already.
fn read_part(
    entry: &Entry<'_, '_>,
    reading: &Reading<'_>,
) -> Result<Option<&'static str>, Refusal> {
    let kind = match reading.selected {
        Selected::Kind(kind) => kind,
        Selected::Unknown => return Ok(None),
        Selected::Any => {
            return Err((
                entry.span().start,
                Fault::new(
                    "`part` names a part of a kind, and this rule names no kind",
                    "name the one that has it, `select kind=… part=…`",
                ),
            ));
        }
    };
    let given = reading.parts.iter().rev().find(|parts| match kind {
        KindRef::Declared(kind) => parts.kind().is(kind),
        KindRef::Own(_) => false,
    });
    let own = given.iter().flat_map(|parts| parts.own_names());
    let names = kind.parts().iter().map(|part| part.name).chain(own);
    let parts: Vec<(&str, &'static str)> = names.map(|name| (name, name)).collect();
    if parts.is_empty() {
        return Err((
            entry.span().start,
            Fault::new(
                format!("a `{kind:?}` has no parts"),
                "leave `part` out, or select a kind that has them",
            ),
        ));
    }
    identifier(entry, &parts).map(Some)
}

/// A state that a selector names.
#[derive(Clone, Copy)]
enum State {
    /// One that every kind may be in.
    Any(StateName),
    /// One of its kind's own, by its bit.
    Own(u32),
}

impl Field for State {
    fn from_entry(
        entry: &Entry<'_, '_>,
        _: Measure,
        reading: &Reading<'_>,
    ) -> Result<Self, Refusal> {
        let own = match reading.selected {
            Selected::Kind(KindRef::Declared(kind)) => kind.states,
            _ => &[],
        };
        let any = StateName::IDENTIFIERS.iter();
        let states: Vec<(&str, Self)> = any
            .map(|&(name, state)| (name, Self::Any(state)))
            .chain((0..).zip(own).map(|(at, &name)| (name, Self::Own(1 << at))))
            .collect();
        identifier(entry, &states).or_else(|refusal| {
            let name = match entry.value() {
                Kdl::String(string) if entry.annotation().is_none() => string.text(),
                _ => return Err(refusal),
            };
            if !is_states_name(&name) {
                return Err(refusal);
            }
            match reading.selected {
                // Its kind was refused already, whose state it may be.
                Selected::Unknown => Ok(Self::Own(0)),
                Selected::Kind(_) => Err(refusal),
                Selected::Any => Err((
                    entry.span().start,
                    Fault::new(
                        format!(
                            "`{name}` would be a state that a kind has of its own, and this rule names no kind"
                        ),
                        "name the one that has it, `select kind=…`",
                    ),
                )),
            }
        })
    }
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
