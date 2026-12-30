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
pub enum Found<'l> {
    /// A number or a letter of X11's own, by its name: `CARD16`.
    Plain(Plain),
    /// A type that a description declares.
    Declared(&'l Description, &'l Declared<Type>),
}

/// The types that X11's encoding defines, which no description declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        for declared in &it.enumerations {
            let mut names: Vec<_> = declared.what.iter().map(|meaning| &meaning.name).collect();
            names.sort();
            if let Some(twice) = names.windows(2).find(|two| two[0] == two[1]) {
                return Err(format!("{}: `{}` twice", declared.name, twice[0]));
            }
        }
        let mut ended = Vec::new();
        for declared in &it.types {
            let within = |why| format!("{}: {why}", declared.name);
            match &declared.what {
                Type::Id | Type::AnyEvent => {}
                Type::Alias(of) => drop(self.type_named(of, it).map_err(within)?),
                Type::Structure(members) | Type::Union(members) => {
                    self.members(members, &[], it).map_err(within)?;
                }
            }
            self.ends(it, declared, &mut Vec::new(), &mut ended)
                .map_err(within)?;
        }
        for declared in &it.requests {
            let within = |why| format!("{}: {why}", declared.name);
            self.members(&declared.what.members, &[], it)
                .map_err(within)?;
            if let Some(reply) = &declared.what.reply {
                // Every reply says how long it is.
                self.members(reply, &["length"], it).map_err(within)?;
            }
        }
        for declared in &it.errors {
            if let Some(like) = &declared.what.like
                && !(self.reach(it).iter()).any(|it| it.errors.iter().any(|it| it.name == *like))
            {
                return Err(format!("{}: no error `{like}`", declared.name));
            }
        }
        for declared in &it.events {
            self.members(&declared.what.members, &[], it)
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
            Type::Id | Type::AnyEvent => {}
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

    /// Checks what members say of each other. `around`: the names that they may use of what holds them.
    fn members(&self, members: &Members, around: &[&str], it: &Description) -> Result<(), String> {
        let mut known = around.to_vec();
        for member in members {
            let name = match member {
                Member::Padding(_) => continue,
                Member::Length(length) => {
                    // It may name members that come after it.
                    let mut all = known.clone();
                    all.extend(members.iter().filter_map(name_of));
                    self.expression(length, &all, false)?;
                    continue;
                }
                Member::Field { name, of, meaning } => {
                    self.type_named(of, it)?;
                    self.meaning(meaning.as_ref(), it)?;
                    name
                }
                Member::List {
                    name,
                    of,
                    count,
                    meaning,
                } => {
                    self.type_named(of, it)?;
                    self.meaning(meaning.as_ref(), it)?;
                    if let Some(count) = count {
                        self.expression(count, &known, false)?;
                    }
                    name
                }
                Member::Descriptor { name, count } => {
                    if let Some(count) = count {
                        self.expression(count, &known, false)?;
                    }
                    name
                }
                Member::Computed { name, of, value } => {
                    self.type_named(of, it)?;
                    // It may name the count of a list that comes after it.
                    let mut all = known.clone();
                    let counts: Vec<_> = members.iter().filter_map(counted).collect();
                    all.extend(counts.iter().map(String::as_str));
                    self.expression(value, &all, false)?;
                    name
                }
                Member::Switch { name, on, cases } => {
                    self.expression(on, &known, false)?;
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
            if known[around.len()..].contains(&&**name) {
                return Err(format!("two members `{name}`"));
            }
            known.push(name);
        }
        Ok(())
    }

    fn meaning(&self, meaning: Option<&Meant>, it: &Description) -> Result<(), String> {
        if let Some(Meant::Always(name) | Meant::Sometimes(name)) = meaning {
            self.enumeration_named(name, it)?;
        }
        Ok(())
    }

    fn expression(
        &self,
        expression: &Expression,
        known: &[&str],
        in_sum: bool,
    ) -> Result<(), String> {
        match expression {
            Expression::Value(_) | Expression::Parameter(_) => Ok(()),
            // Within a sum, a name is of the element's own members, which its type says.
            Expression::Field(_) if in_sum => Ok(()),
            Expression::Field(name) | Expression::Sum(name, None) => known
                .contains(&&**name)
                .then_some(())
                .ok_or_else(|| format!("no member `{name}` before it is named")),
            Expression::Sum(name, Some(each)) => {
                self.expression(&Expression::Sum(name.clone(), None), known, false)?;
                self.expression(each, known, true)
            }
            Expression::Operation(operator, left, right) => {
                if *operator == Operator::Divide && **right == Expression::Value(0) {
                    return Err("a division by zero".to_owned());
                }
                self.expression(left, known, in_sum)?;
                self.expression(right, known, in_sum)
            }
            Expression::Complement(of) | Expression::Bits(of) => self.expression(of, known, in_sum),
            Expression::Element if in_sum => Ok(()),
            Expression::Element => Err("an element out of a sum".to_owned()),
        }
    }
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
