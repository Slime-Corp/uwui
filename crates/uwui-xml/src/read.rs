//! The reading itself: one pass over the text, with the elements still open in a stack.

use crate::{Attribute, Document, Error, Limits, Node, Span, chars, value};

pub(crate) fn document<'t>(text: &'t str, limits: &Limits) -> Result<Document<'t>, Error> {
    if text.len() > limits.size || u32::try_from(text.len()).is_err() {
        let most = limits.size.min(u32::MAX as usize);
        let message = format!("a text of {} bytes, over the {most} allowed", text.len());
        return Err(Error::at(text, 0, message));
    }
    if let Some((offset, character)) = text
        .char_indices()
        .find(|(_, character)| !chars::is_allowed(*character))
    {
        let message = format!("{character:?}, which XML does not allow");
        return Err(Error::at(text, offset, message));
    }
    let mut reader = Reader {
        text,
        at: 0,
        limits: *limits,
        document: Document {
            text,
            nodes: Vec::new(),
            attributes: Vec::new(),
        },
        open: Vec::new(),
        names: Vec::new(),
    };
    match reader.read() {
        Ok(()) => Ok(reader.document),
        Err(Wrong { offset, message }) => Err(Error::at(text, offset, message)),
    }
}

/// An error whose line is not counted yet.
struct Wrong {
    offset: usize,
    message: String,
}

type Read<T = ()> = Result<T, Wrong>;

struct Reader<'t> {
    text: &'t str,
    /// The byte to read next.
    at: usize,
    limits: Limits,
    document: Document<'t>,
    /// The elements that are not closed yet, in [`Document::nodes`].
    open: Vec<usize>,
    /// The names of one element's attributes. Its memory serves for the next.
    names: Vec<&'t str>,
}

impl<'t> Reader<'t> {
    fn rest(&self) -> &'t str {
        &self.text[self.at..]
    }

    fn wrong<T>(&self, message: impl Into<String>) -> Read<T> {
        self.wrong_at(self.at, message)
    }

    fn wrong_at<T>(&self, offset: usize, message: impl Into<String>) -> Read<T> {
        Err(Wrong {
            offset,
            message: message.into(),
        })
    }

    /// Passes `expected`, if the text goes on with it.
    fn passes(&mut self, expected: &str) -> bool {
        let found = self.rest().starts_with(expected);
        if found {
            self.at += expected.len();
        }
        found
    }

    /// Passes the spaces. Whether there was one.
    fn passes_spaces(&mut self) -> bool {
        let rest = self.rest();
        let spaces = rest.len() - rest.trim_start_matches(chars::is_space).len();
        self.at += spaces;
        spaces > 0
    }

    /// Passes what comes before `end`, then `end`.
    fn up_to(&mut self, end: &str, what: &str) -> Read<Span> {
        let Some(length) = self.rest().find(end) else {
            return self.wrong(format!("{what} without its end, `{end}`"));
        };
        let span = self.span(self.at, self.at + length);
        self.at += length + end.len();
        Ok(span)
    }

    fn span(&self, start: usize, end: usize) -> Span {
        let place = |at| u32::try_from(at).expect("the text's length was checked");
        Span {
            start: place(start),
            end: place(end),
        }
    }

    fn read(&mut self) -> Read {
        self.passes("\u{feff}");
        if self.rest().starts_with("<?xml")
            && self.rest()[5..].starts_with(|next| !chars::continues_name(next))
        {
            self.declaration()?;
        }
        loop {
            if self.open.is_empty() {
                self.passes_spaces();
                if self.rest().is_empty() {
                    break;
                }
            }
            self.node()?;
        }
        if self.document.nodes.is_empty() {
            return self.wrong("no element");
        }
        Ok(())
    }

    /// Reads what comes next, whatever it is.
    fn node(&mut self) -> Read {
        let start = self.at;
        if self.passes("<!--") {
            let comment = self.up_to("--", "a comment")?;
            if !self.passes(">") {
                return self.wrong_at(comment.end as usize, "`--` within a comment");
            }
            Ok(())
        } else if self.passes("<?") {
            self.instruction()
        } else if self.passes("</") {
            self.closing(start)
        } else if self.rest().starts_with("<!DOCTYPE") {
            self.wrong("a document type, which is not read")
        } else if self.open.is_empty() {
            if !self.passes("<") {
                self.wrong("text outside the root element")
            } else if self.document.nodes.is_empty() {
                self.opening()
            } else {
                self.wrong_at(start, "a second root element")
            }
        } else if self.passes("<![CDATA[") {
            let text = self.up_to("]]>", "character data")?;
            self.push(Node::CharacterData(text), start)
        } else if self.passes("<") {
            self.opening()
        } else if let Some(&innermost) = self.open.last().filter(|_| self.rest().is_empty()) {
            let element = crate::Element {
                document: &self.document,
                index: innermost,
            };
            self.wrong_at(
                element.offset(),
                format!("`{}` is never closed", element.name()),
            )
        } else {
            self.characters()
        }
    }

    /// `<?xml version="1.0" encoding="UTF-8" standalone="no"?>`, up to its name read already.
    fn declaration(&mut self) -> Read {
        self.at += "<?xml".len();
        let mut expected: &[&str] = &["version", "encoding", "standalone"];
        loop {
            let spaced = self.passes_spaces();
            if self.passes("?>") {
                break;
            }
            let start = self.at;
            let Attribute { name, value } = self.attribute()?;
            let (name, value) = (name.of(self.text), value.of(self.text));
            let Some(place) = expected.iter().position(|expected| *expected == name) else {
                return self.wrong_at(start, format!("`{name}` out of place in the declaration"));
            };
            // The version comes first, and is needed.
            if !spaced || (expected.len() == 3 && place != 0) {
                return self.wrong_at(start, "a declaration of a wrong form");
            }
            expected = &expected[place + 1..];
            let right = match name {
                "version" => value.strip_prefix("1.").is_some_and(|minor| {
                    !minor.is_empty() && minor.bytes().all(|digit| digit.is_ascii_digit())
                }),
                "encoding" => {
                    value.starts_with(|first: char| first.is_ascii_alphabetic())
                        && value
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
                }
                _ => matches!(value, "yes" | "no"),
            };
            if !right {
                return self.wrong_at(start, format!("`{value}` is no {name} of XML 1.0"));
            }
        }
        if expected.len() == 3 {
            return self.wrong("a declaration without its version");
        }
        Ok(())
    }

    /// A processing instruction, after its `<?`.
    fn instruction(&mut self) -> Read {
        let start = self.at;
        let target = self.name("a processing instruction")?.of(self.text);
        if target.eq_ignore_ascii_case("xml") {
            return self.wrong_at(start, "a declaration that is not at the text's start");
        }
        if !self.rest().starts_with("?>") && !self.passes_spaces() {
            return self.wrong("a processing instruction of a wrong form");
        }
        self.up_to("?>", "a processing instruction").map(drop)
    }

    fn name(&mut self, of: &str) -> Read<Span> {
        let rest = self.rest();
        if !rest.starts_with(chars::starts_name) {
            return self.wrong(format!("{of} without a name"));
        }
        let length = rest
            .find(|character| !chars::continues_name(character))
            .unwrap_or(rest.len());
        let span = self.span(self.at, self.at + length);
        self.at += length;
        Ok(span)
    }

    /// A name, `=`, and a value between quotes.
    fn attribute(&mut self) -> Read<Attribute> {
        let name = self.name("an attribute")?;
        self.passes_spaces();
        if !self.passes("=") {
            return self.wrong(format!("`{}` without a value", name.of(self.text)));
        }
        self.passes_spaces();
        let quote = if self.passes("\"") {
            "\""
        } else if self.passes("'") {
            "'"
        } else {
            return self.wrong("a value without quotes");
        };
        let value = self.up_to(quote, "a value")?;
        self.check_references(value)?;
        if let Some(place) = value.of(self.text).find('<') {
            let message = "`<` within a value: it is written `&lt;`";
            return self.wrong_at(value.start as usize + place, message);
        }
        Ok(Attribute { name, value })
    }

    fn check_references(&self, span: Span) -> Read {
        let text = span.of(self.text);
        for (place, _) in text.match_indices('&') {
            if let Err(message) = value::reference(&text[place..]) {
                return self.wrong_at(span.start as usize + place, message);
            }
        }
        Ok(())
    }

    /// An element's first tag, after its `<`.
    fn opening(&mut self) -> Read {
        let start = self.at;
        if self.open.len() > self.limits.depth {
            let most = self.limits.depth;
            return self.wrong(format!("elements nested over the {most} levels allowed"));
        }
        let name = self.name("an element")?;
        let first = self.document.attributes.len();
        let closed = loop {
            let spaced = self.passes_spaces();
            if self.passes("/>") {
                break true;
            }
            if self.passes(">") {
                break false;
            }
            if self.rest().is_empty() {
                return self.wrong_at(start, format!("`{}` is cut short", name.of(self.text)));
            }
            if !spaced {
                return self.wrong("a tag of a wrong form");
            }
            let at = self.at;
            let attribute = self.attribute()?;
            self.has_room(at)?;
            self.document.attributes.push(attribute);
        };
        self.check_names(first)?;

        let place = |count: usize| u32::try_from(count).expect("fewer than the text's bytes");
        let index = self.document.nodes.len();
        let node = Node::Element {
            name,
            attributes: place(first)..place(self.document.attributes.len()),
            end: place(index + 1),
        };
        self.push(node, start)?;
        if !closed {
            self.open.push(index);
        }
        Ok(())
    }

    /// Checks that no two attributes from `first` on have one name. They are sorted: comparing each
    /// with each would take hours for an element made for it.
    fn check_names(&mut self, first: usize) -> Read {
        let attributes = &self.document.attributes[first..];
        self.names.clear();
        self.names
            .extend(attributes.iter().map(|its| its.name.of(self.text)));
        self.names.sort_unstable();
        let Some(twice) = self.names.windows(2).find(|pair| pair[0] == pair[1]) else {
            return Ok(());
        };
        let second = attributes
            .iter()
            .filter(|its| its.name.of(self.text) == twice[0])
            .nth(1)
            .expect("two have this name");
        self.wrong_at(
            second.name.start as usize,
            format!("`{}` is given twice", twice[0]),
        )
    }

    /// An element's last tag, after its `</`, which is at `start`.
    fn closing(&mut self, start: usize) -> Read {
        let name = self.name("a closing tag")?.of(self.text);
        self.passes_spaces();
        if !self.passes(">") {
            return self.wrong("a closing tag of a wrong form");
        }
        let Some(index) = self.open.pop() else {
            return self.wrong_at(start, format!("`{name}` is closed, and was not open"));
        };
        let length = self.document.nodes.len();
        if let Node::Element {
            name: opened, end, ..
        } = &mut self.document.nodes[index]
        {
            let opened = opened.of(self.text);
            if opened != name {
                let message = format!("`{name}` is closed, and `{opened}` is open");
                return self.wrong_at(start, message);
            }
            *end = u32::try_from(length).expect("fewer than the text's bytes");
        }
        Ok(())
    }

    /// A piece of text, up to the next tag.
    fn characters(&mut self) -> Read {
        let start = self.at;
        let rest = self.rest();
        let end = start + rest.find('<').unwrap_or(rest.len());
        let span = self.span(start, end);
        if let Some(place) = span.of(self.text).find("]]>") {
            return self.wrong_at(start + place, "`]]>` within a text");
        }
        self.check_references(span)?;
        self.at = end;
        self.push(Node::Text(span), start)
    }

    fn push(&mut self, node: Node, start: usize) -> Read {
        self.has_room(start)?;
        self.document.nodes.push(node);
        Ok(())
    }

    /// Checks that one more item may be kept, which starts at `start`.
    fn has_room(&self, start: usize) -> Read {
        if self.document.nodes.len() + self.document.attributes.len() >= self.limits.items {
            let most = self.limits.items;
            let message = format!("more than {most} elements, attributes and pieces of text");
            return self.wrong_at(start, message);
        }
        Ok(())
    }
}
