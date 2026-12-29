//! uwui's reader of XML 1.0, for the files that others write in it, such as the descriptions of
//! Wayland's protocols.
//!
//! [`read`] reads a text into a [`Document`]: a flat tree of [elements](Element), each with its name,
//! its attributes, its elements and its text, and each placed in the text by its offset. Names and
//! values are borrowed from the text, but for a value that holds a reference or an end of line to
//! translate, decoded when it is asked for.
//!
//! The reader checks that the text is well formed, as XML calls it. What an element means is the
//! work of the code that calls it, which places its own errors with [`Error::at`].
//!
//! What it leaves out:
//!
//! - **A document type, `<!DOCTYPE …>`, is refused.** It may define entities, by which a few lines
//!   grow to gigabytes, and name files to open.
//! - **Namespaces are not resolved.** `xlink:href` is a name like another.
//! - **Comments and processing instructions** are checked, then dropped.
//! - **The encoding that a declaration names** changes nothing: the text is decoded already.
//!
//! Content from outside is read within [`Limits`]. The reader never recurses, and its time grows
//! with the text alone, but for the names of one element's attributes, which it sorts.
//!
//! ```
//! let document = uwui_xml::read("<menu title='Open &amp; close'><item/>Text</menu>").expect("read");
//! let menu = document.root();
//! assert_eq!(menu.name(), "menu");
//! assert_eq!(menu.attribute("title").expect("a title"), "Open & close");
//! assert_eq!(menu.elements().count(), 1);
//! assert_eq!(menu.text(), "Text");
//! ```
// A public enumeration may gain cases without breaking a program; one closed by nature says why
// it is not marked (ADR-0282).
#![warn(clippy::exhaustive_enums)]

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

mod chars;
mod read;
mod value;

/// What a document may hold before it is refused, so that content from outside takes bounded time
/// and memory.
///
/// Whatever `size` says, a text beyond 4 GiB is refused: places are kept in 32 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes of text.
    pub size: usize,
    /// The most levels of elements below the root, which is at depth 0.
    pub depth: usize,
    /// The most elements, attributes and pieces of text, together.
    pub items: usize,
}

impl Limits {
    /// The limits of [`read`]: 16 MiB, 64 levels, and 2^20 elements, attributes and pieces of text.
    pub const DEFAULT: Self = Self {
        size: 16 << 20,
        depth: 64,
        items: 1 << 20,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Reads `text` as an XML 1.0 document, within [`Limits::DEFAULT`].
///
/// # Errors
///
/// As [`read_within`].
pub fn read(text: &str) -> Result<Document<'_>, Error> {
    read_within(text, &Limits::DEFAULT)
}

/// Reads `text` as an XML 1.0 document, within `limits`.
///
/// # Errors
///
/// A character that XML does not allow, wherever it is; else the first place where `text` is not
/// well formed, holds a document type, or passes a limit.
pub fn read_within<'t>(text: &'t str, limits: &Limits) -> Result<Document<'t>, Error> {
    read::document(text, limits)
}

/// Why a text is not a document: what is wrong, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1, in characters: a character of several bytes counts once.
    pub column: u32,
    /// The byte where it is wrong, from the text's start.
    pub offset: usize,
    /// What is wrong.
    pub message: String,
}

impl Error {
    /// An error at the byte `offset` of `text`, placed as the reader places its own: what the code
    /// that knows what a document means gives at an [element's offset](Element::offset). An offset
    /// past the text is taken at its end; one inside a character, at that character's first byte.
    #[must_use]
    pub fn at(text: &str, offset: usize, message: impl Into<String>) -> Self {
        let offset = text.floor_char_boundary(offset);
        let bytes = text.as_bytes();
        // `\r\n` ends a line once, at its `\n`.
        let ends = (0..offset).filter(|&at| match bytes[at] {
            b'\n' => true,
            b'\r' => bytes.get(at + 1) != Some(&b'\n'),
            _ => false,
        });
        let (lines, line_start) = ends.fold((1, 0), |(lines, _), end| (lines + 1, end + 1));
        let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        Self {
            line: count(lines),
            column: count(text[line_start..offset].chars().count() + 1),
            offset,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for Error {}

/// A place in the text, in bytes: 32 bits are enough, since a longer text is refused.
#[derive(Clone, Copy, Debug)]
struct Span {
    start: u32,
    end: u32,
}

impl Span {
    fn of(self, text: &str) -> &str {
        &text[self.start as usize..self.end as usize]
    }
}

/// A document read: its elements, in a flat tree that borrows the text.
#[derive(Clone, Debug)]
pub struct Document<'t> {
    text: &'t str,
    /// The root, then all that it holds, in the text's order.
    nodes: Vec<Node>,
    /// Every attribute; those of one element lie next to each other, in their order.
    attributes: Vec<Attribute>,
}

#[derive(Clone, Debug)]
enum Node {
    Element {
        name: Span,
        /// In [`Document::attributes`].
        attributes: Range<u32>,
        /// Where the nodes that it holds end, in [`Document::nodes`]. They follow it.
        end: u32,
    },
    /// A piece of text: a comment or an element cuts a text in two.
    Text(Span),
    /// A piece of text in which nothing is to be translated but the ends of lines.
    CharacterData(Span),
}

#[derive(Clone, Copy, Debug)]
struct Attribute {
    name: Span,
    value: Span,
}

impl<'t> Document<'t> {
    /// The element that holds all the others.
    #[must_use]
    pub fn root(&self) -> Element<'_, 't> {
        Element {
            document: self,
            index: 0,
        }
    }
}

/// An element of a document.
#[derive(Clone, Copy, Debug)]
pub struct Element<'d, 't> {
    document: &'d Document<'t>,
    /// Its place in [`Document::nodes`], where an element is.
    index: usize,
}

impl<'d, 't> Element<'d, 't> {
    /// Its name, its attributes, and where the nodes that it holds end.
    fn parts(self) -> (Span, &'d [Attribute], usize) {
        match &self.document.nodes[self.index] {
            Node::Element {
                name,
                attributes,
                end,
            } => (
                *name,
                &self.document.attributes[attributes.start as usize..attributes.end as usize],
                *end as usize,
            ),
            Node::Text(_) | Node::CharacterData(_) => unreachable!("made for an element alone"),
        }
    }

    /// Its name, with its prefix if it has one.
    #[must_use]
    pub fn name(self) -> &'t str {
        self.parts().0.of(self.document.text)
    }

    /// The byte of the text where its name starts.
    #[must_use]
    pub fn offset(self) -> usize {
        self.parts().0.start as usize
    }

    /// The value of its attribute of this name.
    #[must_use]
    pub fn attribute(self, name: &str) -> Option<Cow<'t, str>> {
        let text = self.document.text;
        let mut attributes = self.parts().1.iter();
        // The others' values are not translated: they may be long.
        let attribute = attributes.find(|attribute| attribute.name.of(text) == name)?;
        Some(value::of_attribute(attribute.value.of(text)))
    }

    /// Its attributes, each with its value, in the text's order. No two have one name.
    pub fn attributes(self) -> impl Iterator<Item = (&'t str, Cow<'t, str>)> {
        let text = self.document.text;
        self.parts().1.iter().map(move |attribute| {
            let value = value::of_attribute(attribute.value.of(text));
            (attribute.name.of(text), value)
        })
    }

    /// The elements that it holds directly, in the text's order.
    pub fn elements(self) -> impl Iterator<Item = Element<'d, 't>> {
        self.held().filter_map(move |(index, node)| {
            matches!(node, Node::Element { .. }).then_some(Element {
                document: self.document,
                index,
            })
        })
    }

    /// The text that it holds directly, its pieces joined, spaces kept.
    #[must_use]
    pub fn text(self) -> Cow<'t, str> {
        let text = self.document.text;
        let mut whole = Cow::Borrowed("");
        for (_, node) in self.held() {
            let piece = match node {
                Node::Element { .. } => continue,
                Node::Text(span) => value::of_text(span.of(text)),
                Node::CharacterData(span) => value::of_character_data(span.of(text)),
            };
            if whole.is_empty() {
                whole = piece;
            } else {
                whole.to_mut().push_str(&piece);
            }
        }
        whole
    }

    /// The nodes that it holds directly.
    fn held(self) -> impl Iterator<Item = (usize, &'d Node)> {
        let nodes = &self.document.nodes;
        let end = self.parts().2;
        let mut next = self.index + 1;
        std::iter::from_fn(move || {
            let index = next;
            let node = nodes[..end].get(index)?;
            next = match node {
                Node::Element { end, .. } => *end as usize,
                Node::Text(_) | Node::CharacterData(_) => index + 1,
            };
            Some((index, node))
        })
    }
}
