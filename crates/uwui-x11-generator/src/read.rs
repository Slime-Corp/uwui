//! The reading of a description.
//!
//! What it does not know is refused, an element, an attribute or a text where none belongs: an official
//! description says nothing by accident, and what is passed over would be a wrong byte on the wire.

use std::borrow::Cow;

use uwui_xml::{Element, Error};

use crate::model::{
    self, Case, Declared, Description, Event, Expression, Meaning, Meant, Member, Members,
    Operator, Padding, Request, Type,
};

/// Reads a description.
///
/// # Errors
///
/// The first place where the text is not XML, or says what no description says.
pub fn read(text: &str) -> Result<Description, Error> {
    let document = uwui_xml::read(text)?;
    Reader { text }.description(document.root())
}

struct Reader<'t> {
    text: &'t str,
}

type Node<'d, 't> = Element<'d, 't>;

impl<'t> Reader<'t> {
    fn refuse<T>(&self, at: Node, why: impl Into<String>) -> Result<T, Error> {
        Err(Error::at(self.text, at.offset(), why))
    }

    /// Checks that a node has no attribute but `known`, and no text of its own.
    fn check(&self, node: Node, known: &[&str]) -> Result<(), Error> {
        self.check_attributes(node, known)?;
        if !node.text().trim().is_empty() {
            return self.refuse(node, format!("`{}` holds a text", node.name()));
        }
        Ok(())
    }

    fn check_attributes(&self, node: Node, known: &[&str]) -> Result<(), Error> {
        match node.attributes().find(|(name, _)| !known.contains(name)) {
            Some((name, _)) => self.refuse(node, format!("unknown attribute `{name}`")),
            None => Ok(()),
        }
    }

    /// Checks that a node holds no other.
    fn check_alone(&self, node: Node) -> Result<(), Error> {
        match node.elements().next() {
            Some(held) => self.unknown(held),
            None => Ok(()),
        }
    }

    fn unknown<T>(&self, node: Node) -> Result<T, Error> {
        self.refuse(node, format!("`{}` does not belong here", node.name()))
    }

    fn attribute(&self, node: Node<'_, 't>, name: &str) -> Result<Cow<'t, str>, Error> {
        match node.attribute(name) {
            Some(value) if !value.is_empty() => Ok(value),
            _ => self.refuse(node, format!("`{}` without its `{name}`", node.name())),
        }
    }

    fn named(&self, node: Node<'_, 't>) -> Result<String, Error> {
        self.attribute(node, "name").map(Cow::into_owned)
    }

    fn number<T: std::str::FromStr>(&self, node: Node, text: &str) -> Result<T, Error> {
        // `parse` takes a sign.
        if text.bytes().all(|byte| byte.is_ascii_digit())
            && let Ok(number) = text.parse()
        {
            return Ok(number);
        }
        self.refuse(node, format!("`{text}` is not a number that fits here"))
    }

    /// The text of a node that holds nothing else.
    fn words(&self, node: Node<'_, 't>, known: &[&str]) -> Result<String, Error> {
        self.check_attributes(node, known)?;
        self.check_alone(node)?;
        let text = node.text();
        match text.trim() {
            "" => self.refuse(node, format!("`{}` is empty", node.name())),
            text => Ok(text.to_owned()),
        }
    }

    fn description(&self, root: Node<'_, 't>) -> Result<Description, Error> {
        if root.name() != "xcb" {
            return self.unknown(root);
        }
        self.check(
            root,
            &[
                "header",
                "extension-xname",
                "extension-name",
                "extension-multiword",
                "major-version",
                "minor-version",
            ],
        )?;
        let extension = match root.attribute("extension-name") {
            Some(_) => Some(self.attribute(root, "extension-xname")?.into_owned()),
            None => None,
        };
        if extension.is_none() {
            let alone = [
                "extension-xname",
                "extension-multiword",
                "major-version",
                "minor-version",
            ];
            if let Some(name) = alone.iter().find(|name| root.attribute(name).is_some()) {
                return self.refuse(root, format!("`{name}` without an `extension-name`"));
            }
        }
        let version = |name| self.number(root, &self.attribute(root, name)?);
        let version = match extension {
            Some(_) => Some((version("major-version")?, version("minor-version")?)),
            None => None,
        };
        let mut description = Description {
            name: self.attribute(root, "header")?.into_owned(),
            extension,
            version,
            imports: Vec::new(),
            types: Vec::new(),
            enumerations: Vec::new(),
            requests: Vec::new(),
            events: Vec::new(),
            errors: Vec::new(),
        };
        for node in root.elements() {
            self.declaration(node, &mut description)?;
        }
        Ok(description)
    }

    fn declaration(&self, node: Node<'_, 't>, into: &mut Description) -> Result<(), Error> {
        let mut declare = |name: String, what: Type| into.types.push(Declared { name, what });
        match node.name() {
            "import" => into.imports.push(self.words(node, &[])?),
            "xidtype" => {
                self.check(node, &["name"])?;
                self.check_alone(node)?;
                declare(self.named(node)?, Type::Id);
            }
            "xidunion" => {
                self.check(node, &["name"])?;
                let mut one_of = Vec::new();
                for held in node.elements() {
                    if held.name() != "type" {
                        return self.unknown(held);
                    }
                    one_of.push(self.words(held, &[])?);
                }
                declare(self.named(node)?, Type::OneOf(one_of));
            }
            "typedef" => {
                self.check(node, &["oldname", "newname"])?;
                self.check_alone(node)?;
                let of = self.attribute(node, "oldname")?.into_owned();
                let name = self.attribute(node, "newname")?.into_owned();
                declare(name, Type::Alias(of));
            }
            "struct" => {
                self.check(node, &["name"])?;
                declare(self.named(node)?, Type::Structure(self.members(node)?));
            }
            "union" => {
                self.check(node, &["name"])?;
                declare(self.named(node)?, Type::Union(self.members(node)?));
            }
            "eventstruct" => {
                self.check(node, &["name"])?;
                for held in node.elements() {
                    if held.name() != "allowed" {
                        return self.unknown(held);
                    }
                    self.check(held, &["extension", "xge", "opcode-min", "opcode-max"])?;
                }
                declare(self.named(node)?, Type::AnyEvent);
            }
            "enum" => {
                self.check(node, &["name"])?;
                let what = self.meanings(node)?;
                let name = self.named(node)?;
                into.enumerations.push(Declared { name, what });
            }
            "request" => {
                self.check(node, &["name", "opcode", "combine-adjacent"])?;
                let what = self.request(node)?;
                let name = self.named(node)?;
                into.requests.push(Declared { name, what });
            }
            "event" | "eventcopy" => {
                let what = self.event(node, into)?;
                let name = self.named(node)?;
                into.events.push(Declared { name, what });
            }
            "error" | "errorcopy" => {
                let what = self.error(node)?;
                let name = self.named(node)?;
                into.errors.push(Declared { name, what });
            }
            _ => return self.unknown(node),
        }
        Ok(())
    }

    fn meanings(&self, node: Node<'_, 't>) -> Result<Vec<Meaning>, Error> {
        let mut meanings = Vec::new();
        for item in node.elements() {
            match item.name() {
                "item" => self.check(item, &["name"])?,
                "doc" => continue,
                _ => return self.unknown(item),
            }
            let mut held = item.elements();
            let (Some(value), None) = (held.next(), held.next()) else {
                return self.refuse(item, "a meaning has one number");
            };
            let number: u32 = self.number(value, &self.words(value, &[])?)?;
            let is_bit = match value.name() {
                "value" => false,
                "bit" if number < 32 => true,
                "bit" => return self.refuse(value, "a number has 32 bits"),
                _ => return self.unknown(value),
            };
            meanings.push(Meaning {
                name: self.named(item)?,
                value: number,
                is_bit,
            });
        }
        Ok(meanings)
    }

    fn request(&self, node: Node<'_, 't>) -> Result<Request, Error> {
        let mut request = Request {
            number: self.number(node, &self.attribute(node, "opcode")?)?,
            members: Vec::new(),
            reply: None,
        };
        for held in node.elements() {
            match held.name() {
                "reply" if request.reply.is_some() => {
                    return self.refuse(held, "a request has one reply");
                }
                "reply" => {
                    self.check(held, &[])?;
                    request.reply = Some(self.members(held)?);
                }
                _ => self.member(held, &mut request.members)?,
            }
        }
        Ok(request)
    }

    /// An event, or one that carries what another does.
    fn event(&self, node: Node<'_, 't>, known: &Description) -> Result<Event, Error> {
        if node.name() == "eventcopy" {
            self.check(node, &["name", "number", "ref"])?;
            self.check_alone(node)?;
            let of = self.attribute(node, "ref")?;
            let Some(event) = known.events.iter().find(|event| event.name == of) else {
                return self.refuse(node, format!("no event `{of}` before this one"));
            };
            return Ok(Event {
                number: self.number(node, &self.attribute(node, "number")?)?,
                ..event.what.clone()
            });
        }
        self.check(node, &["name", "number", "no-sequence-number", "xge"])?;
        Ok(Event {
            number: self.number(node, &self.attribute(node, "number")?)?,
            has_sequence: !self.is_true(node, "no-sequence-number")?,
            is_generic: self.is_true(node, "xge")?,
            members: self.members(node)?,
        })
    }

    fn error(&self, node: Node<'_, 't>) -> Result<model::Error, Error> {
        let (like, members) = if node.name() == "errorcopy" {
            self.check(node, &["name", "number", "ref"])?;
            self.check_alone(node)?;
            let like = self.attribute(node, "ref")?.into_owned();
            (Some(like), Vec::new())
        } else {
            self.check(node, &["name", "number"])?;
            (None, self.members(node)?)
        };
        // GLX's own first error, whose shape its others take.
        let number = match &*self.attribute(node, "number")? {
            "-1" => None,
            number => Some(self.number(node, number)?),
        };
        Ok(model::Error {
            number,
            like,
            members,
        })
    }

    fn is_true(&self, node: Node<'_, 't>, name: &str) -> Result<bool, Error> {
        match node.attribute(name).as_deref() {
            None | Some("false") => Ok(false),
            Some("true") => Ok(true),
            Some(_) => self.refuse(node, format!("`{name}` is `true` or `false`")),
        }
    }

    fn members(&self, node: Node<'_, 't>) -> Result<Members, Error> {
        let mut members = Vec::new();
        for held in node.elements() {
            self.member(held, &mut members)?;
        }
        Ok(members)
    }

    fn member(&self, node: Node<'_, 't>, into: &mut Members) -> Result<(), Error> {
        let member = match node.name() {
            "doc" => return Ok(()),
            "field" => {
                self.check(
                    node,
                    &["name", "type", "enum", "mask", "altenum", "altmask"],
                )?;
                self.check_alone(node)?;
                Member::Field {
                    name: self.named(node)?,
                    of: self.attribute(node, "type")?.into_owned(),
                    meaning: self.meant(node)?,
                }
            }
            "pad" => {
                // What `serialize` says is for libxcb, which leaves some padding out of its own structures.
                self.check(node, &["bytes", "align", "serialize"])?;
                self.check_alone(node)?;
                let size = |text: &str| match self.number(node, text)? {
                    0 => self.refuse(node, "a padding of nothing"),
                    size => Ok(size),
                };
                Member::Padding(match (node.attribute("bytes"), node.attribute("align")) {
                    (Some(bytes), None) => Padding::Bytes(size(&bytes)?),
                    (None, Some(to)) => Padding::To(size(&to)?),
                    _ => return self.refuse(node, "a padding has either `bytes` or `align`"),
                })
            }
            "list" => {
                self.check(node, &["name", "type", "enum", "mask"])?;
                if self.attribute(node, "type")? == "fd" {
                    into.push(Member::Descriptor {
                        name: self.named(node)?,
                        count: self.only_expression(node)?,
                    });
                    return Ok(());
                }
                Member::List {
                    name: self.named(node)?,
                    of: self.attribute(node, "type")?.into_owned(),
                    count: self.only_expression(node)?,
                    meaning: self.meant(node)?,
                }
            }
            "fd" => {
                self.check(node, &["name"])?;
                self.check_alone(node)?;
                Member::Descriptor {
                    name: self.named(node)?,
                    count: None,
                }
            }
            "exprfield" => {
                self.check(node, &["name", "type"])?;
                let Some(value) = self.only_expression(node)? else {
                    return self.refuse(node, "an `exprfield` without its value");
                };
                Member::Computed {
                    name: self.named(node)?,
                    of: self.attribute(node, "type")?.into_owned(),
                    value,
                }
            }
            "switch" => self.switch(node)?,
            "required_start_align" => return self.start(node),
            "length" => {
                self.check(node, &[])?;
                let Some(length) = self.only_expression(node)? else {
                    return self.refuse(node, "a `length` without its value");
                };
                Member::Length(length)
            }
            _ => return self.unknown(node),
        };
        into.push(member);
        Ok(())
    }

    /// Where what follows starts, which the descriptions say of what their members place there already: it adds
    /// no byte.
    fn start(&self, node: Node<'_, 't>) -> Result<(), Error> {
        self.check(node, &["align", "offset"])?;
        let align: u32 = self.number(node, &self.attribute(node, "align")?)?;
        let offset: u32 = match node.attribute("offset") {
            Some(offset) => self.number(node, &offset)?,
            None => 0,
        };
        if !align.is_power_of_two() || offset >= align {
            return self.refuse(
                node,
                format!("nothing starts {offset} past a multiple of {align}"),
            );
        }
        self.check_alone(node)
    }

    fn meant(&self, node: Node<'_, 't>) -> Result<Option<Meant>, Error> {
        let mut meant = None;
        for name in ["enum", "mask", "altenum", "altmask"] {
            let Some(of) = node.attribute(name) else {
                continue;
            };
            if meant.is_some() {
                return self.refuse(node, "a number means one thing");
            }
            meant = Some(if name.starts_with("alt") {
                Meant::Sometimes(of.into_owned())
            } else {
                Meant::Always(of.into_owned())
            });
        }
        Ok(meant)
    }

    fn switch(&self, node: Node<'_, 't>) -> Result<Member, Error> {
        self.check(node, &["name"])?;
        let mut on = None;
        let mut cases = Vec::new();
        for held in node.elements() {
            let by_bit = match held.name() {
                "bitcase" => true,
                "case" => false,
                "required_start_align" => {
                    self.start(held)?;
                    continue;
                }
                _ if on.is_none() => {
                    on = Some(self.expression(held)?);
                    continue;
                }
                _ => return self.unknown(held),
            };
            self.check(held, &["name"])?;
            let mut case = Case {
                by_bit,
                values: Vec::new(),
                members: Vec::new(),
            };
            for held in held.elements() {
                if held.name() == "enumref" {
                    let of = self.attribute(held, "ref")?.into_owned();
                    case.values.push((of, self.words(held, &["ref"])?));
                } else {
                    self.member(held, &mut case.members)?;
                }
            }
            if case.values.is_empty() {
                return self.refuse(held, "a case without its value");
            }
            cases.push(case);
        }
        let Some(on) = on else {
            return self.refuse(node, "a `switch` that looks at nothing");
        };
        Ok(Member::Switch {
            name: self.named(node)?,
            on,
            cases,
        })
    }

    /// The expression that a node holds, and nothing else.
    fn only_expression(&self, node: Node<'_, 't>) -> Result<Option<Expression>, Error> {
        let mut held = node.elements();
        let expression = held.next().map(|held| self.expression(held)).transpose()?;
        match held.next() {
            Some(other) => self.unknown(other),
            None => Ok(expression),
        }
    }

    /// An expression. The depth of its recursion is bounded by the reader of XML's.
    fn expression(&self, node: Node<'_, 't>) -> Result<Expression, Error> {
        Ok(match node.name() {
            "value" => Expression::Value(self.number(node, &self.words(node, &[])?)?),
            "fieldref" => Expression::Field(self.words(node, &[])?),
            "paramref" => Expression::Parameter(self.words(node, &["type"])?),
            "op" => {
                self.check(node, &["op"])?;
                let operator = match &*self.attribute(node, "op")? {
                    "+" => Operator::Add,
                    "-" => Operator::Subtract,
                    "*" => Operator::Multiply,
                    "/" => Operator::Divide,
                    "&" => Operator::And,
                    other => return self.refuse(node, format!("unknown operation `{other}`")),
                };
                let mut held = node.elements();
                let (Some(left), Some(right), None) = (held.next(), held.next(), held.next())
                else {
                    return self.refuse(node, "an operation is on two numbers");
                };
                let (left, right) = (self.expression(left)?, self.expression(right)?);
                Expression::Operation(operator, Box::new(left), Box::new(right))
            }
            "unop" => {
                self.check(node, &["op"])?;
                if self.attribute(node, "op")? != "~" {
                    return self.refuse(node, "unknown operation");
                }
                Expression::Complement(Box::new(self.operand(node)?))
            }
            "popcount" => {
                self.check(node, &[])?;
                Expression::Bits(Box::new(self.operand(node)?))
            }
            "sumof" => {
                self.check(node, &["ref"])?;
                let each = self.only_expression(node)?.map(Box::new);
                Expression::Sum(self.attribute(node, "ref")?.into_owned(), each)
            }
            "listelement-ref" => {
                self.check(node, &[])?;
                self.check_alone(node)?;
                Expression::Element
            }
            _ => return self.unknown(node),
        })
    }

    fn operand(&self, node: Node<'_, 't>) -> Result<Expression, Error> {
        match self.only_expression(node)? {
            Some(expression) => Ok(expression),
            None => self.refuse(node, "an operation on nothing"),
        }
    }
}
