//! The Rust code of the messages chosen, plain: `rustfmt` lays it out.

mod body;
mod every;
mod slots;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::library::Library;
use crate::model::{Declared, Description, Event, Meaning, Members, Request, Type};
use crate::names::{camel, capitals, is_name, snake};
use body::{after, all, around, optional, put_start, read_header, structure, unnamed};
use every::Every;
use slots::{Slot, borrow, is_wide_truth};

/// What the code is to hold of a description.
#[derive(Clone, Copy, Debug)]
pub struct Chosen<'c> {
    /// Its name, which the code's module takes.
    pub description: &'c str,
    /// The types that no message chosen names.
    pub types: &'c [&'c str],
    /// The requests, with their replies.
    pub requests: &'c [&'c str],
    /// The events.
    pub events: &'c [&'c str],
}

/// The code of what is chosen: the path of each file in uwui-x11's folder and what it holds, not laid out.
///
/// # Errors
///
/// In words, what is not in the descriptions, or what this crate does not know how to write.
pub fn write(library: &Library, chosen_all: &[Chosen]) -> Result<Vec<(String, String)>, String> {
    let mut code = Code {
        library,
        items: BTreeMap::new(),
        waiting: Vec::new(),
        written: BTreeSet::new(),
        meanings: BTreeMap::new(),
        every: Every::default(),
    };
    for chosen in chosen_all {
        code.choose(chosen)?;
    }
    while let Some((module, name)) = code.waiting.pop() {
        code.declare(&module, &name)?;
    }
    code.enumerations()?;
    for chosen in chosen_all {
        let of = code.described(chosen.description)?;
        let module = module_name(&of.name)?;
        if of.extension.is_some() {
            code.every.extensions.insert(module.clone());
        }
        let names: Vec<_> = errors(of)?.into_iter().map(|(name, _)| name).collect();
        if !names.is_empty() {
            code.every.errors.insert(module, names);
        }
    }

    let mut files = vec![("mod".to_owned(), code.whole(chosen_all)?)];
    for (at, chosen) in chosen_all.iter().enumerate() {
        // The core protocol is no extension.
        let place = code.extensions(&chosen_all[..at])?.len();
        code.module(chosen, place, &mut files)?;
    }
    let in_source = |(name, code)| (format!("src/protocol/{name}.rs"), code);
    let mut files: Vec<_> = files.into_iter().map(in_source).collect();
    files.push(("tests/common/every.rs".to_owned(), code.every.code()));
    Ok(files)
}

/// Writes in a text, which never fails.
macro_rules! put {
    ($code:expr, $($what:tt)*) => {
        writeln!($code, $($what)*).expect("a text takes everything")
    };
}

use put;

/// The parts that a long module is cut into, each a file.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Events,
    Requests,
    Types,
}

impl Part {
    const ALL: [Self; 3] = [Self::Events, Self::Requests, Self::Types];

    fn name(self) -> &'static str {
        match self {
            Self::Events => "events",
            Self::Requests => "requests",
            Self::Types => "types",
        }
    }
}

struct Code<'l> {
    library: &'l Library,
    /// The code of each item, by its module, then its name in Rust, which no two share.
    items: BTreeMap<(String, String), (Part, String)>,
    /// The types that the code names and that are not written yet: a description and a name in it.
    waiting: Vec<(String, String)>,
    /// Those that are.
    written: BTreeSet<(String, String)>,
    /// The enumerations that the code names, by their description and their name there, and whether a member is
    /// of the enumeration's own type.
    meanings: BTreeMap<(String, String), bool>,
    /// What the tests go through whole.
    every: Every,
}

impl<'l> Code<'l> {
    fn described(&self, name: &str) -> Result<&'l Description, String> {
        self.library
            .description(name)
            .ok_or_else(|| format!("no description `{name}`"))
    }

    fn choose(&mut self, chosen: &Chosen) -> Result<(), String> {
        let of = self.described(chosen.description)?;
        let within = |name: &str, why: String| format!("{}.{name}: {why}", of.name);
        for name in chosen.types {
            self.waiting.push((of.name.clone(), (*name).to_owned()));
        }
        for name in chosen.requests {
            let request = find(&of.requests, name).map_err(|why| within(name, why))?;
            self.request(of, request).map_err(|why| within(name, why))?;
        }
        for name in chosen.events {
            let event = find(&of.events, name).map_err(|why| within(name, why))?;
            self.event(of, event).map_err(|why| within(name, why))?;
        }
        Ok(())
    }

    fn add(
        &mut self,
        of: &Description,
        part: Part,
        rust: &str,
        code: String,
    ) -> Result<(), String> {
        if !is_name(rust) {
            return Err(format!("`{rust}` is no name in Rust"));
        }
        let place = (module_name(&of.name)?, rust.to_owned());
        match self.items.insert(place, (part, code)) {
            Some(_) => Err(format!("two items `{rust}` in the module of `{}`", of.name)),
            None => Ok(()),
        }
    }

    /// The enumeration that a member names, as a type where the member is of it.
    fn meaning(&mut self, name: &str, of: &Description, is_type: bool) -> Result<String, String> {
        let (from, declared) = self.library.enumeration_named(name, of)?;
        let place = (from.name.clone(), declared.name.clone());
        *self.meanings.entry(place).or_default() |= is_type;
        let rust = camel(&declared.name);
        Ok(if from.name == of.name {
            rust
        } else {
            format!("super::{}::{rust}", module_name(&from.name)?)
        })
    }

    fn request(&mut self, of: &Description, declared: &Declared<Request>) -> Result<(), String> {
        let Request {
            number,
            members,
            reply,
        } = &declared.what;
        let rust = camel(&declared.name);
        let slots = self.slots(members, of, &rust)?;
        let life = borrow(&slots);
        let mut code = String::new();
        let of_what = of.extension.as_deref().unwrap_or("the core protocol");
        put!(
            code,
            "/// `{}`, request {number} of {of_what}.",
            declared.name
        );
        structure(&mut code, &rust, &slots);
        put!(code, "impl wire::Request for {rust}{} {{", unnamed(life));
        let extension = match of.extension {
            Some(_) => "Some(&EXTENSION)",
            None => "None",
        };
        put!(
            code,
            "const EXTENSION: Option<&'static wire::Extension> = {extension};"
        );
        put!(code, "const NUMBER: u8 = {number};");
        put!(
            code,
            "fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {{"
        );
        // Its number, the first byte, is written before it.
        put_start(&mut code, &slots, "to.len() - 1");
        let pieces = if of.extension.is_some() {
            put!(code, "to.extend_from_slice(&[Self::NUMBER, 0, 0]);");
            all(&slots)
        } else {
            around(2, &slots)?
        };
        body::write(&mut code, &pieces);
        put!(code, "Ok(())\n}}\n}}");
        for slot in &slots {
            if let Slot::Values { rust, each, .. } = slot {
                put!(
                    code,
                    "/// What a [`{}`] sets: what is none is left out.",
                    camel(&declared.name)
                );
                optional(&mut code, rust, each);
            }
        }
        self.every.requests.insert(path(of, &rust)?);
        if reply.is_some() {
            self.every.questions.insert(path(of, &rust)?);
        } else {
            self.every.orders.insert(path(of, &rust)?);
            put!(code, "impl wire::Order for {rust}{} {{}}", unnamed(life));
        }
        self.add(of, Part::Requests, &rust, code)?;

        let Some(members) = reply else { return Ok(()) };
        let answer = format!("{rust}Reply");
        let slots = self.slots(members, of, "")?;
        let reply_life = borrow(&slots);
        self.every.read.insert(path(of, &answer)?);
        let mut code = String::new();
        let lasting = if life.is_empty() { "" } else { "<'static>" };
        put!(
            code,
            "impl wire::Question for {rust}{} {{ type Lasting = {rust}{lasting}; type Reply<'b> = {answer}{reply_life}; }}",
            unnamed(life)
        );
        put!(code, "/// The answer to a [`{rust}`].");
        structure(&mut code, &answer, &slots);
        read_header(&mut code, &answer, &slots);
        // Its number, then after the first member those of the request and the reply's length.
        body::read(&mut code, &slots, &after(1, around(6, &slots)?));
        self.add(of, Part::Requests, &answer, code)
    }

    fn event(&mut self, of: &Description, declared: &Declared<Event>) -> Result<(), String> {
        let event = &declared.what;
        if event.is_generic {
            return Err("an event of the longer form is not written yet".to_owned());
        }
        let rust = camel(&declared.name);
        let slots = self.slots(&event.members, of, "")?;
        if !slots.iter().all(Slot::is_fixed) {
            return Err("an event of no fixed size is not written yet".to_owned());
        }
        let size = slots::least(&slots);
        if size > if event.has_sequence { 29 } else { 31 } {
            return Err("an event of more than 32 bytes is not written yet".to_owned());
        }
        // After the first member, the number of the last request that the server had handled.
        let pieces = if event.has_sequence {
            around(2, &slots)?
        } else {
            all(&slots)
        };
        let of_what = of.extension.as_deref().unwrap_or("the core protocol");
        let mut code = String::new();
        put!(
            code,
            "/// `{}`, event {} of {of_what}.",
            declared.name,
            event.number
        );
        structure(&mut code, &rust, &slots);
        if of.extension.is_none() {
            put!(code, "impl {rust} {{");
            put!(
                code,
                "/// The event as a client sends it, for a [`SendEvent`](super::SendEvent)."
            );
            put!(code, "///\n/// # Errors\n///");
            put!(code, "/// Where a value does not fit it.");
            put!(
                code,
                "pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {{"
            );
            put!(code, "let to = &mut Vec::with_capacity(32);");
            put!(code, "to.push({});", event.number);
            put_start(&mut code, &slots, "0");
            body::write(&mut code, &pieces);
            // Only ever longer: what is past 32 bytes is refused below, not cut.
            put!(code, "to.resize(to.len().max(32), 0);");
            put!(
                code,
                "to.as_slice().try_into().map_err(|_| wire::Unwritable::Unfit(\"event\"))\n}}\n}}"
            );
        }
        read_header(&mut code, &rust, &slots);
        body::read(&mut code, &slots, &after(1, pieces));
        self.every.read.insert(path(of, &rust)?);
        self.add(of, Part::Events, &rust, code)
    }

    /// Writes a type that the code names, once.
    fn declare(&mut self, description: &str, name: &str) -> Result<(), String> {
        let of = self.described(description)?;
        let declared = find(&of.types, name)?;
        let rust = camel(name);
        let place = (of.name.clone(), declared.name.clone());
        if !self.written.insert(place) {
            return Ok(());
        }
        let within = |why: String| format!("{description}.{name}: {why}");
        let mut code = String::new();
        match &declared.what {
            Type::Id | Type::OneOf(_) => {
                put!(code, "/// The number of a `{name}` that the server holds.");
                put!(code, "pub type {rust} = u32;");
            }
            what if is_wide_truth(name, what) => return Ok(()),
            Type::Alias(held) => {
                let shape = self.shape(held, of).map_err(within)?;
                let life = if shape.borrows { "<'b>" } else { "" };
                put!(code, "/// A `{name}`.");
                put!(code, "pub type {rust}{life} = {};", shape.rust);
            }
            Type::Structure(members) => {
                let slots = self.slots(members, of, "").map_err(within)?;
                put!(code, "/// The structure `{name}`.");
                structure(&mut code, &rust, &slots);
                read_header(&mut code, &rust, &slots);
                body::read(&mut code, &slots, &all(&slots));
                put!(
                    code,
                    "impl wire::Write for {rust}{} {{",
                    unnamed(borrow(&slots))
                );
                put!(
                    code,
                    "fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {{"
                );
                put_start(&mut code, &slots, "to.len()");
                body::write(&mut code, &all(&slots));
                put!(code, "Ok(())\n}}\n}}");
            }
            Type::Union(members) => self.union(&mut code, name, members, of).map_err(within)?,
            Type::AnyEvent => return Err(within("any event is not written yet".to_owned())),
        }
        if matches!(declared.what, Type::Structure(_) | Type::Union(_)) {
            self.every.read.insert(path(of, &rust)?);
            self.every.written.insert(path(of, &rust)?);
        }
        self.add(of, Part::Types, &rust, code)
    }

    fn union(
        &mut self,
        code: &mut String,
        name: &str,
        members: &Members,
        of: &Description,
    ) -> Result<(), String> {
        let size = self.union_size(members, of)?;
        let rust = camel(name);
        put!(
            code,
            "/// The union `{name}`: the same bytes, read in one way or another."
        );
        put!(code, "#[derive(Clone, Copy, Debug, PartialEq, Eq)]");
        put!(code, "pub struct {rust}(pub [u8; {size}]);");
        put!(code, "impl {rust} {{");
        for slot in self.slots(members, of, "")? {
            let Slot::Array { name, shape, count } = slot else {
                continue;
            };
            let each = shape.least;
            let number = &shape.rust;
            put!(
                code,
                "/// The bytes as {count} numbers of {} bits.",
                each * 8
            );
            put!(
                code,
                "#[must_use]\npub fn {name}(&self) -> [{number}; {count}] {{"
            );
            put!(code, "let (numbers, _) = self.0.as_chunks::<{each}>();");
            put!(
                code,
                "std::array::from_fn(|at| {number}::from_ne_bytes(numbers[at]))\n}}"
            );
            put!(
                code,
                "/// The bytes that hold these numbers of {} bits.",
                each * 8
            );
            put!(
                code,
                "#[must_use]\npub fn from_{name}(numbers: [{number}; {count}]) -> Self {{"
            );
            put!(code, "let mut bytes = [0; {size}];");
            put!(
                code,
                "for (to, number) in bytes.as_chunks_mut::<{each}>().0.iter_mut().zip(numbers) {{"
            );
            put!(code, "*to = number.to_ne_bytes();\n}}\nSelf(bytes)\n}}");
        }
        put!(code, "}}");
        put!(code, "impl wire::Read<'_> for {rust} {{");
        put!(
            code,
            "fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {{
                wire::Read::read(reader).map(Self)
            }}\n}}"
        );
        put!(code, "impl wire::Write for {rust} {{");
        put!(
            code,
            "fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {{
                to.extend_from_slice(&self.0);
                Ok(())
            }}\n}}"
        );
        Ok(())
    }

    /// Writes the enumerations that the code names: a type where a member is of it, else numbers alone.
    fn enumerations(&mut self) -> Result<(), String> {
        for ((description, name), is_type) in std::mem::take(&mut self.meanings) {
            let of = self.described(&description)?;
            let declared = find(&of.enumerations, &name)?;
            let mut constants = Vec::new();
            for Meaning {
                name,
                value,
                is_bit,
            } in &declared.what
            {
                let constant = capitals(name);
                let taken = constants.iter().any(|(known, _)| *known == constant);
                if taken || !is_name(&constant) {
                    return Err(format!("{description}.{}: `{constant}`", declared.name));
                }
                let value = if *is_bit {
                    format!("1 << {value}")
                } else {
                    value.to_string()
                };
                constants.push((constant, value));
            }
            let names = constants.iter().map(|(name, _)| name.clone()).collect();
            let mut code = String::new();
            let rust = if is_type {
                let rust = camel(&name);
                self.every.types.insert(path(of, &rust)?, names);
                put!(
                    code,
                    "/// The meanings of a number, `{name}`. Another number may come."
                );
                put!(
                    code,
                    "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]"
                );
                put!(code, "pub struct {rust}(pub u32);\nimpl {rust} {{");
                for (constant, value) in constants {
                    put!(code, "pub const {constant}: Self = Self({value});");
                }
                put!(code, "}}");
                if declared.what.iter().any(|meaning| meaning.is_bit) {
                    put!(code, "wire::bits!({rust});");
                }
                rust
            } else {
                let rust = snake(&name);
                self.every.modules.insert(path(of, &rust)?, names);
                put!(code, "/// The numbers `{name}`, which stand among others.");
                put!(code, "pub mod {rust} {{");
                for (constant, value) in constants {
                    put!(code, "pub const {constant}: u32 = {value};");
                }
                put!(code, "}}");
                rust
            };
            self.add(of, Part::Types, &rust, code)?;
        }
        Ok(())
    }

    /// The descriptions chosen that are extensions, in order.
    fn extensions(&self, chosen: &[Chosen]) -> Result<Vec<&'l Description>, String> {
        let mut extensions = Vec::new();
        for chosen in chosen {
            let of = self.described(chosen.description)?;
            if of.extension.is_some() {
                extensions.push(of);
            }
        }
        Ok(extensions)
    }

    /// The module that holds the others, and what goes through them all: the extensions and the events.
    fn whole(&self, chosen: &[Chosen]) -> Result<String, String> {
        let mut code = String::new();
        put!(
            code,
            "//! X11's messages, a type each, by the description that says them."
        );
        put!(code, "//!");
        put!(
            code,
            "//! Written by `crates/uwui-x11-generator`: change the generator, never this file."
        );
        put!(code, "use crate::wire;\n");
        for chosen in chosen {
            put!(code, "pub mod {};", module_name(chosen.description)?);
        }
        let extensions = self.extensions(chosen)?;
        put!(
            code,
            "\n/// The extensions that this crate has messages of."
        );
        put!(code, "pub const EXTENSIONS: &[&wire::Extension] = &[");
        for extension in &extensions {
            put!(code, "&{}::EXTENSION,", module_name(&extension.name)?);
        }
        put!(code, "];");

        let mut names = BTreeSet::new();
        let mut cases = String::new();
        // The numbers of the extensions follow one another: only one that is known says whose it is.
        let mut arms = (String::new(), String::new());
        for chosen in chosen {
            let of = self.described(chosen.description)?;
            let module = module_name(&of.name)?;
            for event in chosen.events {
                let number = find(&of.events, event)?.what.number;
                let rust = camel(event);
                let case = match of.extension {
                    Some(_) => camel(&of.name) + &rust,
                    None => rust.clone(),
                };
                if !names.insert(case.clone()) {
                    return Err(format!("two events `{case}`"));
                }
                put!(cases, "/// The event [`{rust}`]({module}::{rust}).");
                put!(cases, "{case}({module}::{rust}),");
                let is_read = format!("Self::{case}(wire::Read::read(reader)?),");
                if of.extension.is_some() {
                    let known = format!("server.event_of(&{module}::EXTENSION, code)");
                    put!(arms.1, "_ if {known} == Some({number}) => {is_read}");
                } else {
                    put!(arms.0, "{number} => {is_read}");
                }
            }
        }
        put!(
            code,
            "/// What a server tells without being asked, or passes on from another client."
        );
        put!(
            code,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n#[non_exhaustive]"
        );
        put!(code, "pub enum Event {{\n{cases}");
        put!(
            code,
            "/// An event that this crate has no type of, by its number.\nOther(u8),\n}}"
        );
        put!(code, "impl Event {{");
        put!(
            code,
            "/// Reads an event from its whole packet, whether the server or another client sent it."
        );
        put!(
            code,
            "///\n/// The highest bit of the packet's first byte says that another client did."
        );
        put!(code, "///\n/// # Errors\n///");
        put!(
            code,
            "/// Where the packet is shorter than 32 bytes, which every event takes."
        );
        put!(
            code,
            "pub fn read(packet: &[u8], server: &wire::Server) -> Result<Self, wire::Malformed> {{"
        );
        put!(
            code,
            "if packet.len() < 32 {{\nreturn Err(wire::Malformed);\n}}"
        );
        put!(code, "let reader = &mut wire::Reader::new(packet);");
        put!(
            code,
            "let code = packet.first().ok_or(wire::Malformed)? & 0x7f;"
        );
        put!(code, "Ok(match code {{\n{}{}", arms.0, arms.1);
        put!(code, "_ => Self::Other(code),\n}})\n}}\n}}");
        Ok(code)
    }

    /// The files of a description's module: one, or for the core protocol, the longest, one for each part.
    fn module(
        &self,
        chosen: &Chosen,
        place: usize,
        files: &mut Vec<(String, String)>,
    ) -> Result<(), String> {
        let of = self.described(chosen.description)?;
        let module = module_name(&of.name)?;
        let mut code = head(of);
        let is_cut = of.extension.is_none();
        if !is_cut {
            put!(code, "use crate::wire;\n");
        }
        if let Some(name) = &of.extension {
            let (major, minor) = of.version.unwrap_or_default();
            put!(code, "/// The extension, as servers know it.");
            put!(
                code,
                "pub const EXTENSION: wire::Extension = wire::Extension {{ name: {name:?}, version: ({major}, {minor}), place: {place} }};"
            );
        }
        if !of.errors.is_empty() {
            put!(
                code,
                "/// The errors, by their numbers from the first of this module."
            );
            put!(code, "pub mod error {{");
            for (name, number) in errors(of)? {
                put!(code, "pub const {name}: u8 = {number};");
            }
            put!(code, "}}");
        }
        let items = |part: Option<Part>| {
            let mut code = String::new();
            for ((of, _), (of_part, item)) in &self.items {
                if *of == module && part.is_none_or(|part| part == *of_part) {
                    put!(code, "{item}");
                }
            }
            code
        };
        if !is_cut {
            code += &items(None);
            files.push((module, code));
            return Ok(());
        }
        for part in Part::ALL {
            let name = part.name();
            put!(code, "mod {name};\npub use {name}::*;");
            let mut held = head(of);
            put!(held, "use crate::wire;");
            if part != Part::Types {
                put!(held, "use super::types::*;");
            }
            files.push((format!("{module}/{name}"), held + "\n" + &items(Some(part))));
        }
        files.push((module + "/mod", code));
        Ok(())
    }
}

/// How each file of a description starts.
fn head(of: &Description) -> String {
    let mut code = String::new();
    let what = match &of.extension {
        Some(name) => format!("X11's extension {name}"),
        None => "X11's core protocol".to_owned(),
    };
    put!(code, "//! {what}, as far as uwui-x11 uses it.");
    put!(code, "//!");
    put!(
        code,
        "//! Written by `crates/uwui-x11-generator` from xcb-proto's `{}.xml`: change the generator, never this\n\
         //! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.",
        of.name
    );
    put!(
        code,
        "#![allow(missing_docs, reason = \"the protocol's specification says what each member means\")]"
    );
    code
}

fn find<'l, T>(all: &'l [Declared<T>], name: &str) -> Result<&'l Declared<T>, String> {
    all.iter()
        .find(|it| it.name == name)
        .ok_or_else(|| format!("no `{name}`"))
}

/// The errors of a description that a server sends, by their names in Rust, with their numbers.
fn errors(of: &Description) -> Result<Vec<(String, u8)>, String> {
    let mut errors: Vec<(String, u8)> = Vec::new();
    for error in &of.errors {
        let Some(number) = error.what.number else {
            continue;
        };
        let name = capitals(&error.name);
        if !is_name(&name) || errors.iter().any(|(known, _)| *known == name) {
            return Err(format!("{}: `{name}` cannot name an error", of.name));
        }
        errors.push((name, number));
    }
    Ok(errors)
}

/// Where a type is among uwui-x11's messages.
fn path(of: &Description, rust: &str) -> Result<String, String> {
    Ok(format!("{}::{rust}", module_name(&of.name)?))
}

fn module_name(description: &str) -> Result<String, String> {
    let name = snake(description);
    if is_name(&name) && name != "mod" {
        Ok(name)
    } else {
        Err(format!("a module cannot be called `{name}`"))
    }
}
