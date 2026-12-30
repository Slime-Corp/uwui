//! The descriptions together, and what each says of the others.

use crate::model::{
    Declared, Description, Expression, Meaning, Meant, Member, Members, Operator, Type,
};

/// Descriptions whose names all lead somewhere.
#[derive(Clone, Debug)]
pub struct Library {
    descriptions: Vec<Description>,
}

/// What a type's name leads to.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Found<'l> {
    /// A number or a letter of X11's own, by its name: `CARD16`.
    Plain(Plain),
    /// A type that a description declares.
    Declared(&'l Description, &'l Declared<Type>),
}

/// The types that X11's encoding defines, which no description declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Plain {
    /// `BOOL`: a byte, 0 or 1.
    Bool,
    /// `CARD8`, `BYTE`, `char` and `void`.
    U8,
    /// `CARD16`.
    U16,
    /// `CARD32`.
    U32,
    /// `CARD64`.
    U64,
    /// `INT8`.
    I8,
    /// `INT16`.
    I16,
    /// `INT32`.
    I32,
    /// `INT64`.
    I64,
    /// `float`.
    F32,
    /// `double`.
    F64,
}

impl Plain {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "BOOL" => Self::Bool,
            "CARD8" | "BYTE" | "char" | "void" => Self::U8,
            "CARD16" => Self::U16,
            "CARD32" => Self::U32,
            "CARD64" => Self::U64,
            "INT8" => Self::I8,
            "INT16" => Self::I16,
            "INT32" => Self::I32,
            "INT64" => Self::I64,
            "float" => Self::F32,
            "double" => Self::F64,
            _ => return None,
        })
    }

    /// How many bytes it takes.
    #[must_use]
    pub fn size(self) -> u32 {
        match self {
            Self::Bool | Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
        }
    }
}

impl Library {
    /// Puts descriptions together.
    ///
    /// # Errors
    ///
    /// In words, the first name that leads nowhere or that two things share, or the first structure that holds
    /// itself.
    pub fn new(descriptions: Vec<Description>) -> Result<Self, String> {
        let library = Self { descriptions };
        for (at, description) in library.descriptions.iter().enumerate() {
            let earlier = &library.descriptions[..at];
            if earlier.iter().any(|other| other.name == description.name) {
                return Err(format!("two descriptions of `{}`", description.name));
            }
        }
        // Before what follows the names of types from one to the next.
        let mut ended = Vec::new();
        for it in &library.descriptions {
            for declared in &it.types {
                library
                    .ends(it, declared, &mut Vec::new(), &mut ended)
                    .map_err(|why| format!("{}: {}: {why}", it.name, declared.name))?;
            }
        }
        for description in &library.descriptions {
            library
                .check(description)
                .map_err(|why| format!("{}: {why}", description.name))?;
        }
        Ok(library)
    }

    /// The description of this name.
    #[must_use]
    pub fn description(&self, name: &str) -> Option<&Description> {
        self.descriptions.iter().find(|it| it.name == name)
    }

    /// The description of this name and those that it imports, itself or through another.
    fn reach<'l>(&'l self, of: &Description) -> Vec<&'l Description> {
        let mut reached: Vec<_> = self.description(&of.name).into_iter().collect();
        let mut at = 0;
        while let Some(&from) = reached.get(at) {
            at += 1;
            for import in from
                .imports
                .iter()
                .filter_map(|name| self.description(name))
            {
                if !reached.iter().any(|it| it.name == import.name) {
                    reached.push(import);
                }
            }
        }
        reached
    }

    /// What a type's name leads to in a description: `CARD16`, `WINDOW`, or `sync:INT64`.
    ///
    /// # Errors
    ///
    /// In words, where it leads nowhere.
    pub fn type_named<'l>(&'l self, name: &str, of: &Description) -> Result<Found<'l>, String> {
        if let Some(plain) = Plain::named(name) {
            return Ok(Found::Plain(plain));
        }
        self.found(name, of, |it| &it.types)
            .map(|(from, declared)| Found::Declared(from, declared))
            .ok_or_else(|| format!("no type `{name}`"))
    }

    /// The enumeration of this name, and the description that declares it.
    ///
    /// # Errors
    ///
    /// In words, where there is none.
    pub fn enumeration_named<'l>(
        &'l self,
        name: &str,
        of: &Description,
    ) -> Result<(&'l Description, &'l Declared<Vec<Meaning>>), String> {
        self.found(name, of, |it| &it.enumerations)
            .ok_or_else(|| format!("no enumeration `{name}`"))
    }

    /// The first that is declared under this name, `description:name` or the name alone, where `of` reaches.
    fn found<'l, T>(
        &'l self,
        name: &str,
        of: &Description,
        declared: impl Fn(&'l Description) -> &'l Vec<Declared<T>>,
    ) -> Option<(&'l Description, &'l Declared<T>)> {
        let (from, name) = match name.split_once(':') {
            Some((from, name)) => (Some(from), name),
            None => (None, name),
        };
        self.reach(of)
            .into_iter()
            .filter(|it| from.is_none_or(|from| it.name == from))
            .find_map(|it| Some((it, declared(it).iter().find(|it| it.name == name)?)))
    }

    fn check(&self, it: &Description) -> Result<(), String> {
        for import in &it.imports {
            if self.description(import).is_none() {
                return Err(format!("no description `{import}`"));
            }
        }
        distinct("type", &it.types)?;
        distinct("enumeration", &it.enumerations)?;
        distinct("request", &it.requests)?;
        distinct("event", &it.events)?;
        distinct("error", &it.errors)?;
        distinct_numbers("request", &it.requests, |it| {
            Some((false, it.number.into()))
        })?;
        distinct_numbers("event", &it.events, |it| Some((it.is_generic, it.number)))?;
        distinct_numbers("error", &it.errors, |it| Some((false, it.number?.into())))?;
        for declared in &it.enumerations {
            let mut names: Vec<_> = declared.what.iter().map(|meaning| &meaning.name).collect();
            names.sort();
            if let Some(twice) = names.windows(2).find(|two| two[0] == two[1]) {
                return Err(format!("{}: `{}` twice", declared.name, twice[0]));
            }
        }
        for declared in &it.types {
            let within = |why| format!("{}: {why}", declared.name);
            match &declared.what {
                Type::Id | Type::AnyEvent => {}
                Type::OneOf(names) => {
                    if names.is_empty() {
                        return Err(within("one of nothing".to_owned()));
                    }
                    for name in names {
                        let found = self.type_named(name, it).map_err(within)?;
                        if !matches!(found, Found::Declared(_, of) if matches!(of.what, Type::Id)) {
                            return Err(within(format!("`{name}` is no id")));
                        }
                    }
                }
                Type::Alias(of) => drop(self.type_named(of, it).map_err(within)?),
                Type::Structure(members) | Type::Union(members) => {
                    let scope = Scope {
                        may_ask: true,
                        ..Scope::default()
                    };
                    self.members(members, &scope, it).map_err(within)?;
                }
            }
        }
        for declared in &it.requests {
            let within = |why| format!("{}: {why}", declared.name);
            self.members(&declared.what.members, &Scope::default(), it)
                .map_err(within)?;
            if let Some(reply) = &declared.what.reply {
                // Every reply says how long it is.
                let mut scope = Scope::default();
                scope.knows("length");
                self.members(reply, &scope, it).map_err(within)?;
            }
        }
        for (at, declared) in it.errors.iter().enumerate() {
            self.members(&declared.what.members, &Scope::default(), it)
                .map_err(|why| format!("{}: {why}", declared.name))?;
            if let Some(like) = &declared.what.like {
                // Before it, or in a description imported: never itself.
                let reached = self.reach(it);
                let imported = reached.iter().skip(1).flat_map(|it| &it.errors);
                if !(it.errors[..at].iter().chain(imported)).any(|it| it.name == *like) {
                    return Err(format!("{}: no error `{like}` before it", declared.name));
                }
            }
        }
        for declared in &it.events {
            // The highest bit of the first byte says that another client sent it.
            if !declared.what.is_generic && declared.what.number > 0x7f {
                return Err(format!("{}: no event has this number", declared.name));
            }
            self.members(&declared.what.members, &Scope::default(), it)
                .map_err(|why| format!("{}: {why}", declared.name))?;
        }
        Ok(())
    }

    /// Checks that a type does not hold itself. `path`: those that hold it; `ended`: those found not to hold
    /// themselves, each looked at once.
    fn ends<'l>(
        &'l self,
        of: &'l Description,
        declared: &'l Declared<Type>,
        path: &mut Vec<*const Declared<Type>>,
        ended: &mut Vec<*const Declared<Type>>,
    ) -> Result<(), String> {
        let place = std::ptr::from_ref(declared);
        if ended.contains(&place) {
            return Ok(());
        }
        if path.contains(&place) {
            return Err(format!("`{}` holds itself", declared.name));
        }
        path.push(place);
        let mut names = Vec::new();
        match &declared.what {
            Type::Id | Type::OneOf(_) | Type::AnyEvent => {}
            Type::Alias(of) => names.push(of),
            Type::Structure(members) | Type::Union(members) => named_types(members, &mut names),
        }
        for name in names {
            if let Found::Declared(of, declared) = self.type_named(name, of)? {
                self.ends(of, declared, path, ended)?;
            }
        }
        path.pop();
        ended.push(place);
        Ok(())
    }

    /// Checks what members say of each other. `around`: what they may name of what holds them.
    fn members<'l>(
        &'l self,
        members: &'l Members,
        around: &Scope<'l>,
        it: &'l Description,
    ) -> Result<(), String> {
        let mut known = around.clone();
        for member in members {
            let name = match member {
                Member::Padding(_) => continue,
                Member::Length(length) => {
                    // It may name members that come after it.
                    let mut all = known.clone();
                    for member in members {
                        self.add(member, &mut all, it)?;
                    }
                    self.expression(length, &all)?;
                    continue;
                }
                Member::Field { name, of, meaning } => {
                    self.held(of, &known, it)?;
                    self.meaning(meaning.as_ref(), it)?;
                    name
                }
                Member::List {
                    name,
                    of,
                    count,
                    meaning,
                } => {
                    self.held(of, &known, it)?;
                    self.meaning(meaning.as_ref(), it)?;
                    if let Some(count) = count {
                        self.expression(count, &known)?;
                    }
                    name
                }
                Member::Descriptor { name, count } => {
                    if let Some(count) = count {
                        self.expression(count, &known)?;
                    }
                    name
                }
                Member::Computed { name, of, value } => {
                    self.held(of, &known, it)?;
                    // It may name the count of a list that comes after it.
                    let mut all = known.clone();
                    all.counts(members);
                    self.expression(value, &all)?;
                    name
                }
                Member::Switch { name, on, cases } => {
                    self.expression(on, &known)?;
                    for case in cases {
                        for (of, meaning) in &case.values {
                            let (_, enumeration) = self.enumeration_named(of, it)?;
                            if !enumeration.what.iter().any(|it| it.name == *meaning) {
                                return Err(format!("no `{meaning}` in `{of}`"));
                            }
                        }
                        self.members(&case.members, &known, it)?;
                    }
                    name
                }
            };
            if known.names[around.names.len()..].contains(name) {
                return Err(format!("two members `{name}`"));
            }
            self.add(member, &mut known, it)?;
        }
        Ok(())
    }

    /// Adds what a member says to what may be named after it.
    fn add<'l>(
        &'l self,
        member: &'l Member,
        to: &mut Scope<'l>,
        it: &'l Description,
    ) -> Result<(), String> {
        if let Some(name) = name_of(member) {
            to.knows(name);
            // Not what the same name says of what is around.
            to.lists.retain(|(list, ..)| *list != name);
            to.structures.retain(|structure| structure != name);
        }
        match member {
            Member::List { name, of, .. } => to.lists.push((name, of, it)),
            Member::Field { name, of, .. } if self.structure(of, it)?.is_some() => {
                to.structures.push(name.clone());
            }
            _ => {}
        }
        Ok(())
    }

    /// Checks the type of a member, and that what it asks of what holds it is known there.
    fn held<'l>(&'l self, of: &str, known: &Scope, it: &'l Description) -> Result<(), String> {
        if let Some((_, members)) = self.structure(of, it)? {
            let mut asked = Vec::new();
            parameters(members, &mut asked);
            if let Some(name) = asked.iter().find(|name| !known.names.contains(name)) {
                return Err(format!("`{of}` asks for `{name}`, which is not before it"));
            }
            if let Some(name) = asked.iter().find(|name| !known.is_number(name)) {
                return Err(format!("`{of}` asks for `{name}`, which is no number"));
            }
        }
        Ok(())
    }

    /// The members of the structure that a type's name leads to, through its other names, and the description
    /// that says them. None for another type.
    fn structure<'l>(
        &'l self,
        of: &str,
        it: &'l Description,
    ) -> Result<Option<(&'l Description, &'l Members)>, String> {
        let mut found = self.type_named(of, it)?;
        // `ends` found that no name leads back to itself.
        while let Found::Declared(it, declared) = found {
            match &declared.what {
                Type::Alias(of) => found = self.type_named(of, it)?,
                Type::Structure(members) => return Ok(Some((it, members))),
                _ => break,
            }
        }
        Ok(None)
    }

    fn meaning(&self, meaning: Option<&Meant>, it: &Description) -> Result<(), String> {
        if let Some(Meant::Always(name) | Meant::Sometimes(name)) = meaning {
            self.enumeration_named(name, it)?;
        }
        Ok(())
    }

    fn expression<'l>(
        &'l self,
        expression: &'l Expression,
        known: &Scope<'l>,
    ) -> Result<(), String> {
        let is_known = |name: &String| {
            let found = known.names.contains(name).then_some(());
            found.ok_or_else(|| format!("no member `{name}` before it is named"))
        };
        match expression {
            Expression::Value(_) => Ok(()),
            // What holds the structure is asked for it: `held`.
            Expression::Parameter(_) if known.may_ask => Ok(()),
            Expression::Parameter(name) => Err(format!("nothing holds what asks for `{name}`")),
            Expression::Field(name) => {
                is_known(name)?;
                if !known.is_number(name) {
                    return Err(format!("`{name}` is no number"));
                }
                Ok(())
            }
            Expression::Sum(name, each) => {
                is_known(name)?;
                let list = known.lists.iter().rfind(|(list, ..)| list == name);
                let Some((_, of, it)) = list else {
                    return Err(format!("a sum over `{name}`, which is no list"));
                };
                let Some(each) = each else { return Ok(()) };
                // Within a sum, a name is of the element's own members.
                let mut own = Scope {
                    in_sum: true,
                    ..Scope::default()
                };
                if let Some((it, members)) = self.structure(of, it)? {
                    for member in members {
                        self.add(member, &mut own, it)?;
                    }
                }
                self.expression(each, &own)
            }
            Expression::Operation(operator, left, right) => {
                if *operator == Operator::Divide && **right == Expression::Value(0) {
                    return Err("a division by zero".to_owned());
                }
                self.expression(left, known)?;
                self.expression(right, known)
            }
            Expression::Complement(of) | Expression::Bits(of) => self.expression(of, known),
            Expression::Element if known.in_sum => Ok(()),
            Expression::Element => Err("an element out of a sum".to_owned()),
        }
    }
}

/// What an expression may name where it stands.
#[derive(Clone, Default)]
struct Scope<'l> {
    names: Vec<String>,
    /// The lists among them, with the type of their elements and the description that says it.
    lists: Vec<(&'l str, &'l str, &'l Description)>,
    /// The structures among them, which are no numbers.
    structures: Vec<String>,
    /// Whether it stands in a structure, which may ask what holds it for a value.
    may_ask: bool,
    in_sum: bool,
}

impl Scope<'_> {
    /// Whether what is known under this name may count something.
    fn is_number(&self, name: &str) -> bool {
        !self.structures.iter().any(|structure| structure == name)
            && !self.lists.iter().any(|(list, ..)| *list == name)
    }

    fn knows(&mut self, name: &str) {
        self.names.push(name.to_owned());
    }

    /// The names that the counts of lists without one go by.
    fn counts(&mut self, members: &Members) {
        self.names.extend(members.iter().filter_map(counted));
    }
}

/// The names that a structure's members ask of what holds it.
fn parameters<'l>(members: &'l Members, asked: &mut Vec<&'l String>) {
    fn of<'l>(expression: &'l Expression, asked: &mut Vec<&'l String>) {
        match expression {
            Expression::Parameter(name) => asked.push(name),
            Expression::Operation(_, left, right) => {
                of(left, asked);
                of(right, asked);
            }
            Expression::Complement(it) | Expression::Bits(it) | Expression::Sum(_, Some(it)) => {
                of(it, asked);
            }
            Expression::Value(_)
            | Expression::Field(_)
            | Expression::Sum(_, None)
            | Expression::Element => {}
        }
    }
    for member in members {
        match member {
            Member::List {
                count: Some(it), ..
            }
            | Member::Descriptor {
                count: Some(it), ..
            }
            | Member::Computed { value: it, .. }
            | Member::Length(it) => of(it, asked),
            Member::Switch { on, cases, .. } => {
                of(on, asked);
                for case in cases {
                    parameters(&case.members, asked);
                }
            }
            Member::Field { .. }
            | Member::Padding(_)
            | Member::List { count: None, .. }
            | Member::Descriptor { count: None, .. } => {}
        }
    }
}

/// Checks that no two of `all` have the same number, for those that have one.
fn distinct_numbers<T>(
    what: &str,
    all: &[Declared<T>],
    number: impl Fn(&T) -> Option<(bool, u16)>,
) -> Result<(), String> {
    let mut numbers = std::collections::BTreeMap::new();
    for it in all {
        if let Some(number) = number(&it.what)
            && let Some(other) = numbers.insert(number, &it.name)
        {
            return Err(format!(
                "`{other}` and `{}`, two {what}s of one number",
                it.name
            ));
        }
    }
    Ok(())
}

fn distinct<T>(what: &str, all: &[Declared<T>]) -> Result<(), String> {
    let mut names: Vec<_> = all.iter().map(|it| &it.name).collect();
    names.sort();
    match names.windows(2).find(|two| two[0] == two[1]) {
        Some(two) => Err(format!("two {what}s `{}`", two[0])),
        None => Ok(()),
    }
}

fn name_of(member: &Member) -> Option<&str> {
    match member {
        Member::Field { name, .. }
        | Member::List { name, .. }
        | Member::Descriptor { name, .. }
        | Member::Computed { name, .. }
        | Member::Switch { name, .. } => Some(name),
        Member::Padding(_) | Member::Length(_) => None,
    }
}

/// The name that the count of a list without one goes by.
fn counted(member: &Member) -> Option<String> {
    match member {
        Member::List {
            name, count: None, ..
        } => Some(format!("{name}_len")),
        _ => None,
    }
}

/// The types that members name.
fn named_types<'l>(members: &'l Members, names: &mut Vec<&'l String>) {
    for member in members {
        match member {
            Member::Field { of, .. } | Member::List { of, .. } | Member::Computed { of, .. } => {
                names.push(of);
            }
            Member::Switch { cases, .. } => {
                for case in cases {
                    named_types(&case.members, names);
                }
            }
            Member::Padding(_) | Member::Descriptor { .. } | Member::Length(_) => {}
        }
    }
}
