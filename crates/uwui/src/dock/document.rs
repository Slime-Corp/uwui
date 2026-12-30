//! A dock's layout as a document of KDL, written and read by hand
//! (`docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md`).

use uwui_kdl::{Limits, Node as KdlNode, Value};

use super::{Floating, Layout, Node, Share};
use crate::document::{DocumentError, DocumentErrors, Fault, Format, Version, one_of};

/// The version of the format of a layout's document that this crate writes and reads; a document
/// of a later one is not read ([`DocumentError::later`]).
pub const VERSION: i64 = 1;

/// The format of a layout's document, as its reader names it.
const LAYOUT: Format = Format {
    what: "the layout",
    version: VERSION,
    named: None,
};

/// How strictly [`read`] takes what a document holds that it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reading {
    /// What it does not know, a node, a property or an argument, is left out with a warning: a
    /// layout that a program saved, which a later program of the same version may have written.
    Lenient,
    /// What it does not know is an error: a default written by hand, whose mistakes its author
    /// must see.
    Strict,
}

/// A layout read from its document.
#[derive(Debug)]
#[non_exhaustive]
pub struct Read {
    /// The layout as the document writes it, not yet normalized: a [`Dock`](super::Dock)
    /// normalizes the layout it shows, and [`Layout::fit`] does.
    pub layout: Layout,
    /// The name and version of the default that it was made from, `editor 1`, if it names one.
    pub default: Option<String>,
    /// What it held that the reader does not know, left out, read leniently; none when it held
    /// nothing so.
    pub warnings: Option<DocumentErrors>,
}

/// Why a layout cannot be written as a document.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum WriteError {
    /// Its splits lie within each other deeper than a document is read
    /// ([`Limits::DEFAULT`]), some 31 levels.
    #[error("the layout's splits lie within each other deeper than a document is read")]
    TooDeep,
    /// A panel's key, or the default's name, starts with `$`, which names a theme's value in uwui's
    /// documents.
    #[error("`{0}` starts with `$`, which names a theme's value: no panel nor default is named so")]
    Dollar(String),
}

/// `layout` as a document, made from the default `default` if it names one: `version 1`, then
/// `default "editor 1"`, then its docked panels, `Split` or `Tabs`, then each floating panel, then
/// the panels closed, if any.
///
/// ```kdl
/// version 1
/// default "editor 1"
/// Split side_by_side=#true {
///     children share=0.25 { Tabs chosen=0 { panels hierarchy } }
///     children share=0.75 { Tabs chosen=0 { panels viewport } }
/// }
/// floating panel=history { origin 300 200; size 320 400 }
/// closed history
/// ```
///
/// A share, a place or a size reads back to the same `f32`, but one that is not a number, which
/// reads back as one, its bits not kept.
///
/// # Errors
///
/// When the layout's splits lie within each other deeper than a document is read, or a panel's key
/// or `default` starts with `$`.
pub fn write(layout: &Layout, default: Option<&str>) -> Result<String, WriteError> {
    let mut text = String::new();
    text.push_str("version ");
    uwui_kdl::write_integer(&mut text, VERSION);
    text.push('\n');
    if let Some(default) = default {
        text.push_str("default ");
        write_name(&mut text, default)?;
        text.push('\n');
    }
    write_node(&mut text, &layout.root, 0)?;
    text.push('\n');
    for floating in &layout.floating {
        text.push_str("floating panel=");
        write_name(&mut text, &floating.panel)?;
        text.push_str(" { origin ");
        write_pair(&mut text, floating.origin);
        text.push_str("; size ");
        write_pair(&mut text, floating.size);
        text.push_str(" }\n");
    }
    if !layout.closed.is_empty() {
        text.push_str("closed");
        for panel in &layout.closed {
            text.push(' ');
            write_name(&mut text, panel)?;
        }
        text.push('\n');
    }
    Ok(text)
}

/// The spaces of one level of indentation.
const INDENTATION: &str = "    ";

/// Writes `node` at `depth` in the document, without the newline after it: its children indented
/// below it, and a stack on one line. A split's children are its own; its depth bounds them, the document's limit of depth too.
fn write_node(text: &mut String, node: &Node, depth: usize) -> Result<(), WriteError> {
    // A stack lies at `depth`, its node of panels one below.
    if depth + 1 > Limits::DEFAULT.depth {
        return Err(WriteError::TooDeep);
    }
    match node {
        Node::Tabs { panels, chosen } => {
            text.push_str("Tabs chosen=");
            uwui_kdl::write_integer(text, i64::from(*chosen));
            text.push_str(" { panels");
            for panel in panels {
                text.push(' ');
                write_name(text, panel)?;
            }
            text.push_str(" }");
        }
        Node::Split {
            side_by_side,
            children,
        } => {
            text.push_str("Split side_by_side=");
            text.push_str(if *side_by_side { "#true" } else { "#false" });
            text.push_str(" {\n");
            for child in children {
                indent(text, depth + 1);
                text.push_str("children share=");
                uwui_kdl::write_f32(text, child.share);
                if let Node::Tabs { .. } = child.node {
                    text.push_str(" { ");
                    write_node(text, &child.node, depth + 2)?;
                    text.push_str(" }\n");
                } else {
                    text.push_str(" {\n");
                    indent(text, depth + 2);
                    write_node(text, &child.node, depth + 2)?;
                    text.push('\n');
                    indent(text, depth + 1);
                    text.push_str("}\n");
                }
            }
            indent(text, depth);
            text.push('}');
        }
    }
    Ok(())
}

/// `depth` levels of indentation.
fn indent(text: &mut String, depth: usize) {
    for _ in 0..depth {
        text.push_str(INDENTATION);
    }
}

/// Writes a panel's key or a default's name, refused if it starts with `$`.
fn write_name(text: &mut String, name: &str) -> Result<(), WriteError> {
    if name.starts_with('$') {
        return Err(WriteError::Dollar(name.to_owned()));
    }
    uwui_kdl::write_string(text, name);
    Ok(())
}

/// Writes two numbers, a place's or a size's, apart by a space.
fn write_pair(text: &mut String, pair: [f32; 2]) {
    uwui_kdl::write_f32(text, pair[0]);
    text.push(' ');
    uwui_kdl::write_f32(text, pair[1]);
}

/// The layout that `text`, a layout's document named `name` in its errors, holds, as [`write()`]
/// writes it, read as `reading` says.
///
/// The document starts with its version, `version 1`: a later one is not read, whatever else its
/// node holds ([`DocumentError::later`]), and what the node of a version that it reads holds beyond its
/// number is unknown, as below. Then, in any order, `default`, once; the docked panels, `Split` or
/// `Tabs`, once; `floating` for each floating panel; and `closed`, once. A split's children are
/// nodes `children`, each with its `share` and one child, a split or a stack; a stack's `panels`
/// are the arguments of its node `panels`, and `chosen` the place of the one shown. A node, a
/// property or an argument that it does not know is left out with a warning, read leniently, and an
/// error, read strictly. Where a field means one value, a value of the wrong kind, a field given
/// twice, an annotation, which has no meaning yet, and a panel or a default named with a `$` at its
/// start, which names a theme's value, are errors, as a missing field is, but `default`,
/// `floating` and `closed`, which a layout may lack. A share, a place and a size that are no finite
/// number are read as they are, which [`Layout::normalize`] mends.
///
/// The reader walks the tree of splits by recursion, bounded by the document's limit of depth.
///
/// # Errors
///
/// One error, which holds the version ([`DocumentError::later`]), for a later version: what a later
/// program wrote is neither misread nor lost. Each error found, up to [`DocumentErrors::MOST`], at
/// its line, for a text that is not KDL or not a layout's document of this version.
pub fn read(name: &str, text: &str, reading: Reading) -> Result<Read, DocumentErrors> {
    let document = uwui_kdl::read(text).map_err(|error| DocumentError::unreadable(name, error))?;
    let mut reader = Reader {
        name,
        text,
        reading,
        errors: DocumentErrors::new(),
        warnings: DocumentErrors::new(),
    };
    let mut nodes = document.nodes();
    match nodes.next() {
        Some(node) if node.name().text() == "version" => match LAYOUT.version(&node) {
            Version::Later(version) => {
                let at = node
                    .arguments()
                    .next()
                    .map_or(0, |entry| entry.span().start);
                let mut errors = DocumentErrors::new();
                errors.push_later(name, text, at, LAYOUT, version);
                return Err(errors);
            }
            Version::Wrong(at) => reader.fail(at, LAYOUT.wrong()),
            Version::Known { more: Some(at) } => reader.unknown(at, LAYOUT.wrong()),
            Version::Known { more: None } => {}
        },
        other => reader.fail(
            other.map_or(0, |node| node.span().start),
            Fault::new(
                "a layout without its version",
                format!("write `version {VERSION}` first"),
            ),
        ),
    }
    let mut default = Once::default();
    let mut root = Once::default();
    let mut closed = Once::default();
    let mut floating = Vec::new();
    for node in nodes {
        let at = node.span().start;
        match &*node.name().text() {
            "version" => reader.fail(at, LAYOUT.out_of_place()),
            "default" => {
                let read = reader.default(node);
                default.set(&mut reader, at, "default", read);
            }
            "Split" | "Tabs" => {
                let read = reader.tree(node);
                root.set(
                    &mut reader,
                    at,
                    "the docked panels, `Split` or `Tabs`,",
                    read,
                );
            }
            "floating" => floating.extend(reader.floating(node)),
            "closed" => {
                let read = reader.closed(node);
                closed.set(&mut reader, at, "closed", read);
            }
            other => reader.unknown(
                at,
                Fault::new(
                    format!("a layout holds no `{other}`"),
                    one_of(
                        other,
                        ["version", "default", "Split", "Tabs", "floating", "closed"],
                    ),
                ),
            ),
        }
    }
    let root = root.value;
    if root.is_none() && reader.errors.is_empty() {
        reader.fail(
            text.len(),
            Fault::new(
                "the layout lacks its docked panels",
                "write a node `Split` or `Tabs`, `Tabs chosen=0 { panels hierarchy }`",
            ),
        );
    }
    let Some(root) = root.filter(|_| reader.errors.is_empty()) else {
        return Err(reader.errors);
    };
    Ok(Read {
        layout: Layout {
            root,
            floating,
            closed: closed.value.unwrap_or_default(),
        },
        default: default.value,
        warnings: (!reader.warnings.is_empty()).then_some(reader.warnings),
    })
}

/// What reads a layout's document: its errors and warnings, gathered.
struct Reader<'a> {
    name: &'a str,
    text: &'a str,
    reading: Reading,
    errors: DocumentErrors,
    warnings: DocumentErrors,
}

/// What is wrong with `written`, which a stack gives as its `chosen`.
fn chosen_wrong(written: &str) -> Fault {
    Fault::new(
        format!("`chosen` is `{written}`, not the place of a panel"),
        "write the place of the panel shown, a whole number from 0",
    )
}

/// A field given once: a second is an error.
struct Once<T> {
    value: Option<T>,
    given: bool,
}

impl<T> Default for Once<T> {
    fn default() -> Self {
        Self {
            value: None,
            given: false,
        }
    }
}

impl<T> Once<T> {
    /// Takes `read`, the field `what` at the byte `at`, an error if it was given before.
    fn set(&mut self, reader: &mut Reader<'_>, at: usize, what: &str, read: Option<T>) {
        if std::mem::replace(&mut self.given, true) {
            reader.fail(
                at,
                Fault::new(format!("{what} is given twice"), "keep one of the two"),
            );
        } else {
            self.value = read;
        }
    }
}

/// The entries of a node, sorted by what the reader knows of them, each value with the byte where
/// its entry starts, which an error about it names.
struct Entries<'d, 't> {
    /// Its arguments, in their order.
    arguments: Vec<(usize, Value<'d, 't>)>,
    /// Its properties that the reader knows, by their places in the names asked for.
    properties: Vec<Option<(usize, Value<'d, 't>)>>,
}

impl<'a> Reader<'a> {
    /// The error `fault` at the byte `at`.
    fn fail(&mut self, at: usize, fault: Fault) {
        let (name, text) = (self.name, self.text);
        self.errors
            .push_with(|| DocumentError::at(name, text, at, fault));
    }

    /// What the reader does not know, at the byte `at`: a warning, read leniently, and an error,
    /// strictly.
    fn unknown(&mut self, at: usize, fault: Fault) {
        let (name, text) = (self.name, self.text);
        let found = || DocumentError::at(name, text, at, fault);
        match self.reading {
            Reading::Lenient => self.warnings.push_with(found),
            Reading::Strict => self.errors.push_with(found),
        }
    }

    /// The error that a node or a value has an annotation, at the byte `at`.
    fn annotated(&mut self, at: usize) {
        self.fail(
            at,
            Fault::new(
                "an annotation has no meaning in a layout",
                "leave it out, with its parentheses",
            ),
        );
    }

    /// The error that `node`, at its start, lacks its field `field`, written `how`.
    fn lacks(&mut self, node: KdlNode<'_, '_>, field: &str, how: &str) {
        let name = node.name().text();
        self.fail(
            node.span().start,
            Fault::new(format!("`{name}` lacks {field}"), format!("write {how}")),
        );
    }

    /// `child`, which `node` does not take, unknown: it takes those named in `known`.
    fn unknown_child(&mut self, node: KdlNode<'_, '_>, child: KdlNode<'_, '_>, known: &[&str]) {
        let (name, child_name) = (node.name().text(), child.name().text());
        let fix = if known.is_empty() {
            format!("leave it out: `{name}` takes no block")
        } else {
            one_of(&child_name, known.iter().copied())
        };
        self.unknown(
            child.span().start,
            Fault::new(format!("`{name}` holds no `{child_name}`"), fix),
        );
    }

    /// `node`'s entries: its arguments, and its properties among `known`, the others unknown; an
    /// annotation on it or on an entry, and a property of `known` given twice, are errors. Its
    /// children are left to the caller.
    fn entries<'d, 't>(&mut self, node: KdlNode<'d, 't>, known: &[&str]) -> Entries<'d, 't> {
        if let Some(annotation) = node.annotation() {
            self.annotated(annotation.span().start);
        }
        let mut entries = Entries {
            arguments: Vec::new(),
            properties: vec![None; known.len()],
        };
        for entry in node.entries() {
            let at = entry.span().start;
            if entry.annotation().is_some() {
                self.annotated(at);
            }
            let Some(name) = entry.name() else {
                entries.arguments.push((at, entry.value()));
                continue;
            };
            let name = name.text();
            match known.iter().position(|each| *each == name) {
                Some(place) if entries.properties[place].is_some() => {
                    self.fail(
                        at,
                        Fault::new(format!("`{name}` is given twice"), "keep one of the two"),
                    );
                }
                Some(place) => entries.properties[place] = Some((at, entry.value())),
                None => self.unknown(
                    at,
                    Fault::new(
                        format!("`{}` has no property `{name}`", node.name().text()),
                        if known.is_empty() {
                            "leave it out".to_owned()
                        } else {
                            one_of(&name, known.iter().copied())
                        },
                    ),
                ),
            }
        }
        entries
    }

    /// The arguments of `node` past the first `count`, unknown.
    fn extra_arguments(&mut self, node: KdlNode<'_, '_>, count: usize) {
        if let Some(extra) = node.arguments().nth(count) {
            self.unknown(
                extra.span().start,
                Fault::new(
                    format!(
                        "`{}` takes {count} argument{}",
                        node.name().text(),
                        if count == 1 { "" } else { "s" }
                    ),
                    "leave this one out",
                ),
            );
        }
    }

    /// Each child of `node`, unknown: for a node that takes none.
    fn no_children(&mut self, node: KdlNode<'_, '_>) {
        for child in node.children() {
            self.unknown_child(node, child, &[]);
        }
    }

    /// The name of the default that `node`, `default "editor 1"`, names.
    fn default(&mut self, node: KdlNode<'_, '_>) -> Option<String> {
        let entries = self.entries(node, &[]);
        self.extra_arguments(node, 1);
        self.no_children(node);
        let Some((at, value)) = entries.arguments.first() else {
            self.lacks(
                node,
                "the name of the default that the layout was made from",
                "it after, `default \"editor 1\"`",
            );
            return None;
        };
        self.name(*at, value)
    }

    /// `value`, a panel's key or a default's name, at the byte `at`: a string that does not start
    /// with `$`.
    fn name(&mut self, at: usize, value: &Value<'_, '_>) -> Option<String> {
        let Value::String(string) = value else {
            self.fail(
                at,
                Fault::new(
                    format!("`{value}` is not a name"),
                    format!("write it in quotes, `\"{value}\"`, if it is one"),
                ),
            );
            return None;
        };
        let name = string.text();
        if name.starts_with('$') {
            self.fail(
                string.span().start,
                Fault::new(
                    format!("`{name}` starts with `$`, which names a theme's value, never a panel"),
                    "write the name without its `$`",
                ),
            );
            return None;
        }
        Some(name.into_owned())
    }

    /// The names that `node`'s arguments give, each a panel's key; none, with an error, where one
    /// is not a name.
    fn names(&mut self, node: KdlNode<'_, '_>) -> Option<Vec<String>> {
        let entries = self.entries(node, &[]);
        self.no_children(node);
        let names: Vec<Option<String>> = entries
            .arguments
            .iter()
            .map(|(at, value)| self.name(*at, value))
            .collect();
        names.into_iter().collect()
    }

    /// The panels closed that `node`, `closed history console`, names.
    fn closed(&mut self, node: KdlNode<'_, '_>) -> Option<Vec<String>> {
        self.names(node)
    }

    /// The part of the docked panels that `node`, `Split` or `Tabs`, writes.
    fn tree(&mut self, node: KdlNode<'_, '_>) -> Option<Node> {
        if node.name().text() == "Tabs" {
            self.tabs(node)
        } else {
            self.split(node)
        }
    }

    /// The stack that `node`, `Tabs chosen=0 { panels hierarchy console }`, writes.
    fn tabs(&mut self, node: KdlNode<'_, '_>) -> Option<Node> {
        let entries = self.entries(node, &["chosen"]);
        self.extra_arguments(node, 0);
        let chosen = match &entries.properties[0] {
            Some((_, Value::Number(number))) => {
                let chosen = number
                    .to_i64()
                    .and_then(|chosen| u32::try_from(chosen).ok());
                if chosen.is_none() {
                    self.fail(number.span().start, chosen_wrong(number.text()));
                }
                chosen
            }
            Some((given, other)) => {
                self.fail(*given, chosen_wrong(&other.to_string()));
                None
            }
            None => {
                self.lacks(
                    node,
                    "`chosen`, the place of the panel shown",
                    "`chosen=0` after its name",
                );
                None
            }
        };
        let mut panels = Once::default();
        for child in node.children() {
            let child_at = child.span().start;
            if child.name().text() == "panels" {
                let read = self.names(child);
                panels.set(self, child_at, "`panels`", read);
            } else {
                self.unknown_child(node, child, &["panels"]);
            }
        }
        if !panels.given {
            self.lacks(
                node,
                "`panels`, its panels' keys",
                "them in its block, `{ panels hierarchy console }`",
            );
        }
        Some(Node::Tabs {
            panels: panels.value?,
            chosen: chosen?,
        })
    }

    /// The split that `node`, `Split side_by_side=#true { children share=0.5 { … } … }`, writes.
    fn split(&mut self, node: KdlNode<'_, '_>) -> Option<Node> {
        let entries = self.entries(node, &["side_by_side"]);
        self.extra_arguments(node, 0);
        let side_by_side = match &entries.properties[0] {
            Some((_, Value::Bool(side_by_side))) => Some(*side_by_side),
            Some((given, other)) => {
                self.fail(
                    *given,
                    Fault::new(
                        format!("`side_by_side` is `{other}`, neither true nor false"),
                        "write `#true` for children side by side, `#false` for one above another",
                    ),
                );
                None
            }
            None => {
                self.lacks(
                    node,
                    "`side_by_side`, whether its children lie side by side",
                    "`side_by_side=#true`, or `#false`, after its name",
                );
                None
            }
        };
        let mut children = Vec::new();
        let mut whole = true;
        for child in node.children() {
            if child.name().text() == "children" {
                let read = self.share(child);
                whole &= read.is_some();
                children.extend(read);
            } else {
                self.unknown_child(node, child, &["children"]);
            }
        }
        Some(Node::Split {
            side_by_side: side_by_side?,
            children: whole.then_some(children)?,
        })
    }

    /// The child of a split that `node`, `children share=0.5 { Tabs … }`, writes.
    fn share(&mut self, node: KdlNode<'_, '_>) -> Option<Share> {
        let entries = self.entries(node, &["share"]);
        self.extra_arguments(node, 0);
        let share = match &entries.properties[0] {
            Some((_, Value::Number(number))) => Some(number.to_f32()),
            Some((given, other)) => {
                self.fail(
                    *given,
                    Fault::new(
                        format!("`share` is `{other}`, not a number"),
                        "write a share of the split's length, `0.5`",
                    ),
                );
                None
            }
            None => {
                self.lacks(
                    node,
                    "`share`, its share of the split's length",
                    "`share=0.5` after its name",
                );
                None
            }
        };
        let mut part = Once::default();
        for child in node.children() {
            let child_at = child.span().start;
            match &*child.name().text() {
                "Split" | "Tabs" => {
                    let read = self.tree(child);
                    part.set(self, child_at, "the part, `Split` or `Tabs`,", read);
                }
                _ => self.unknown_child(node, child, &["Split", "Tabs"]),
            }
        }
        if !part.given {
            self.lacks(
                node,
                "its part of the layout",
                "a node `Split` or `Tabs` in its block",
            );
        }
        Some(Share {
            share: share?,
            node: part.value?,
        })
    }

    /// The floating panel that `node`, `floating panel=history { origin 300 200; size 320 400 }`,
    /// writes.
    fn floating(&mut self, node: KdlNode<'_, '_>) -> Option<Floating> {
        let entries = self.entries(node, &["panel"]);
        self.extra_arguments(node, 0);
        let panel = match &entries.properties[0] {
            Some((given, value)) => self.name(*given, value),
            None => {
                self.lacks(
                    node,
                    "`panel`, its panel's key",
                    "`panel=history` after its name",
                );
                None
            }
        };
        let (mut origin, mut size) = (Once::default(), Once::default());
        for child in node.children() {
            let child_at = child.span().start;
            match &*child.name().text() {
                "origin" => {
                    let read = self.pair(child);
                    origin.set(self, child_at, "`origin`", read);
                }
                "size" => {
                    let read = self.pair(child);
                    size.set(self, child_at, "`size`", read);
                }
                _ => self.unknown_child(node, child, &["origin", "size"]),
            }
        }
        for (given, what) in [(origin.given, "origin"), (size.given, "size")] {
            if !given {
                let how = format!("`{what} 300 200` in its block");
                self.lacks(node, &format!("`{what}`"), &how);
            }
        }
        Some(Floating {
            panel: panel?,
            origin: origin.value?,
            size: size.value?,
        })
    }

    /// The two numbers that `node`, `origin 300 200`, gives.
    fn pair(&mut self, node: KdlNode<'_, '_>) -> Option<[f32; 2]> {
        let entries = self.entries(node, &[]);
        self.extra_arguments(node, 2);
        self.no_children(node);
        let number = |value: Option<&(usize, Value<'_, '_>)>| match value {
            Some((_, Value::Number(number))) => Some(number.to_f32()),
            _ => None,
        };
        let pair = number(entries.arguments.first()).zip(number(entries.arguments.get(1)));
        if pair.is_none() {
            // At the first argument that is no number, or at the node that lacks one.
            let at = entries
                .arguments
                .iter()
                .find(|(_, value)| !matches!(value, Value::Number(_)))
                .map_or(node.span().start, |(at, _)| *at);
            self.fail(
                at,
                Fault::new(
                    format!("`{}` is not two numbers", node.name().text()),
                    format!("write `{} 300 200`", node.name().text()),
                ),
            );
        }
        pair.map(|(x, y)| [x, y])
    }
}
