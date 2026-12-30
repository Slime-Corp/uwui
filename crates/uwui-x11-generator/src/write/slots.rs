//! What the code makes of each member of a message.

use std::collections::BTreeSet;

use super::{Code, module_name};
use crate::library::{Found, Plain};
use crate::model::{
    Case, Description, Expression, Meaning, Meant, Member, Members, Operator, Padding, Type,
};
use crate::names::{camel, is_name, snake};

/// The names that the code gives to its own values, which no member may take.
const TAKEN: [&str; 3] = ["reader", "start", "to"];

/// A type, as the code writes it.
pub(super) struct Shape {
    /// Its name in Rust.
    pub(super) rust: String,
    /// The number that it is on the wire. None for a structure or a union.
    pub(super) plain: Option<Plain>,
    /// Whether it borrows the message.
    pub(super) borrows: bool,
    /// Whether it holds no list, and is copied as a number is.
    pub(super) copies: bool,
    /// The fewest bytes that it takes.
    pub(super) least: u64,
    /// Whether it always takes as many, wherever it starts.
    pub(super) is_fixed: bool,
}

/// What a message carries, as the code deals with it.
pub(super) enum Slot {
    Skip(u32),
    Align(u32),
    /// A member of the code's own type.
    Value {
        name: String,
        shape: Shape,
    },
    /// A number of the type of an enumeration.
    Meant {
        name: String,
        enumeration: String,
        plain: Plain,
    },
    /// How long a list is, which the list says.
    Count {
        name: String,
        plain: Plain,
        list: String,
        scale: Scale,
    },
    /// Which values are there, which they say.
    Mask {
        name: String,
        plain: Plain,
        values: String,
    },
    /// So many values.
    Array {
        name: String,
        shape: Shape,
        count: u32,
    },
    /// Values whose count another member gives.
    List {
        name: String,
        shape: Shape,
        count: Count,
    },
    /// The values that are there or not.
    Values {
        name: String,
        rust: String,
        each: Vec<Optional>,
    },
}

/// What a member that says how long a list is counts.
#[derive(Clone, Copy)]
pub(super) enum Scale {
    /// The list's values.
    One,
    /// So many for each value, as a length in bytes of numbers of 4 bytes.
    Finer(u32),
    /// One for so many values, as a length in units of 4 bytes.
    Coarser(u32),
}

/// How many values a list has.
pub(super) enum Count {
    /// What the member of this name says, which holds nothing else.
    Of(String, Scale),
    /// What an expression over the other members gives.
    Worked(String),
}

/// A value that is there or not.
pub(super) struct Optional {
    pub(super) bit: u32,
    pub(super) slot: Slot,
}

impl Slot {
    /// The member's name and type in the code. None where it has none.
    pub(super) fn member(&self) -> Option<(&str, String)> {
        Some(match self {
            Self::Skip(_) | Self::Align(_) | Self::Count { .. } | Self::Mask { .. } => return None,
            Self::Value { name, shape } => (name, shape.rust.clone()),
            Self::Meant {
                name, enumeration, ..
            } => (name, enumeration.clone()),
            Self::Array { name, shape, count } => (name, format!("[{}; {count}]", shape.rust)),
            Self::List { name, shape, .. } if shape.is_byte() => (name, "&'b [u8]".to_owned()),
            Self::List { name, shape, .. } => (name, format!("Vec<{}>", shape.rust)),
            Self::Values { name, rust, .. } => (name, rust.clone()),
        })
    }

    pub(super) fn borrows(&self) -> bool {
        match self {
            Self::Value { shape, .. } | Self::Array { shape, .. } => shape.borrows,
            Self::List { shape, .. } => shape.borrows || shape.is_byte(),
            _ => false,
        }
    }

    pub(super) fn copies(&self) -> bool {
        match self {
            Self::Value { shape, .. } | Self::Array { shape, .. } => shape.copies,
            Self::List { .. } => false,
            _ => true,
        }
    }

    /// Whether it always takes as many bytes, wherever it starts.
    pub(super) fn is_fixed(&self) -> bool {
        match self {
            Self::Align(_) | Self::List { .. } | Self::Values { .. } => false,
            Self::Value { shape, .. } | Self::Array { shape, .. } => shape.is_fixed,
            Self::Skip(_) | Self::Meant { .. } | Self::Count { .. } | Self::Mask { .. } => true,
        }
    }

    /// The fewest bytes that it takes.
    pub(super) fn least(&self) -> u64 {
        match self {
            Self::Skip(size) => (*size).into(),
            Self::Align(_) | Self::List { .. } | Self::Values { .. } => 0,
            Self::Value { shape, .. } => shape.least,
            Self::Meant { plain, .. } | Self::Count { plain, .. } | Self::Mask { plain, .. } => {
                plain.size().into()
            }
            Self::Array { shape, count, .. } => shape.least.saturating_mul((*count).into()),
        }
    }
}

impl Shape {
    /// Whether it is a truth that takes 4 bytes.
    pub(super) fn is_wide_truth(&self) -> bool {
        self.plain == Some(Plain::U32) && self.rust == "bool"
    }

    pub(super) fn is_byte(&self) -> bool {
        self.plain == Some(Plain::U8)
    }
}

/// The fewest bytes that they take together; the most that a number says, where it cannot say it.
pub(super) fn least(slots: &[Slot]) -> u64 {
    (slots.iter().map(Slot::least)).fold(0, u64::saturating_add)
}

pub(super) fn borrow(slots: &[Slot]) -> &'static str {
    if slots.iter().any(Slot::borrows) {
        "<'b>"
    } else {
        ""
    }
}

/// Whether a type is the descriptions' own name for a truth of 4 bytes, which they give a number.
pub(super) fn is_wide_truth(name: &str, what: &Type) -> bool {
    name == "BOOL32" && matches!(what, Type::Alias(of) if of == "CARD32")
}

impl Code<'_> {
    /// What a type's name is in the code of `of`, whose own types it names without a path.
    pub(super) fn shape(&mut self, name: &str, of: &Description) -> Result<Shape, String> {
        if let Found::Declared(_, declared) = self.library.type_named(name, of)?
            && is_wide_truth(&declared.name, &declared.what)
        {
            return Ok(Shape {
                rust: "bool".to_owned(),
                plain: Some(Plain::U32),
                borrows: false,
                copies: true,
                least: 4,
                is_fixed: true,
            });
        }
        let (from, declared) = match self.library.type_named(name, of)? {
            Found::Plain(plain) => {
                return Ok(Shape {
                    rust: plain_name(plain)?.to_owned(),
                    plain: Some(plain),
                    borrows: false,
                    copies: true,
                    least: plain.size().into(),
                    is_fixed: true,
                });
            }
            Found::Declared(from, declared) => (from, declared),
        };
        self.waiting
            .push((from.name.clone(), declared.name.clone()));
        let mut rust = camel(&declared.name);
        if from.name != of.name {
            rust = format!("super::{}::{rust}", module_name(&from.name)?);
        }
        let held = match &declared.what {
            Type::Id | Type::OneOf(_) => Shape {
                rust: String::new(),
                plain: Some(Plain::U32),
                borrows: false,
                copies: true,
                least: 4,
                is_fixed: true,
            },
            Type::Alias(name) => self.shape(name, from)?,
            Type::Structure(members) => {
                let slots = self.slots(members, from, "")?;
                Shape {
                    rust: String::new(),
                    plain: None,
                    borrows: !borrow(&slots).is_empty(),
                    copies: slots.iter().all(Slot::copies),
                    least: least(&slots),
                    is_fixed: slots.iter().all(Slot::is_fixed),
                }
            }
            Type::Union(members) => Shape {
                rust: String::new(),
                plain: None,
                borrows: false,
                copies: true,
                least: self.union_size(members, from)?,
                is_fixed: true,
            },
            Type::AnyEvent => return Err(format!("`{name}`, any event, is not written yet")),
        };
        if held.borrows {
            rust += "<'b>";
        }
        Ok(Shape { rust, ..held })
    }

    /// The members of what `owner` names in the code, its values that may be there or not in a type of theirs.
    pub(super) fn slots(
        &mut self,
        members: &Members,
        of: &Description,
        owner: &str,
    ) -> Result<Vec<Slot>, String> {
        let mut slots = Vec::new();
        for member in members {
            let slot = self.slot(member, members, of, owner)?;
            if let Some((name, _)) = slot.member()
                && (TAKEN.contains(&name) || !is_name(name))
            {
                return Err(format!("a member cannot be called `{name}`"));
            }
            slots.push(slot);
        }
        Ok(slots)
    }

    fn slot(
        &mut self,
        member: &Member,
        members: &Members,
        of: &Description,
        owner: &str,
    ) -> Result<Slot, String> {
        Ok(match member {
            Member::Padding(Padding::Bytes(size)) => Slot::Skip(*size),
            Member::Padding(Padding::To(size)) => Slot::Align(*size),
            Member::Field {
                name,
                of: type_name,
                meaning,
            } => self.field(name, type_name, meaning.as_ref(), members, of)?,
            Member::List {
                name,
                meaning: Some(_),
                ..
            } => {
                return Err(format!("`{name}`, a list of meanings, is not written yet"));
            }
            Member::List {
                name,
                of: type_name,
                count,
                ..
            } => self.list(name, type_name, count.as_ref(), members, of)?,
            Member::Switch { name, on, cases } => {
                let is_told = matches!(on, Expression::Field(on)
                    if matches!(told_by(on, members), Some(Teller::Switch(_))));
                if owner.is_empty() || !is_told {
                    return Err(format!("`{name}`, a switch, is not written yet here"));
                }
                let mut each = Vec::new();
                for case in cases {
                    let value = self.optional(case, of);
                    let value = value.map_err(|why| format!("`{name}`: {why}"))?;
                    if each.iter().any(|other: &Optional| other.bit == value.bit) {
                        return Err(format!("`{name}`: two values of one bit"));
                    }
                    each.push(value);
                }
                Slot::Values {
                    name: snake(name),
                    rust: format!("{owner}Values"),
                    each,
                }
            }
            Member::Descriptor { name, .. } => {
                return Err(format!("`{name}`, a file descriptor, is not written yet"));
            }
            Member::Computed { name, .. } => {
                return Err(format!("`{name}`, a value worked out, is not written yet"));
            }
            Member::Length(_) => return Err("a length of its own is not written yet".to_owned()),
        })
    }

    fn field(
        &mut self,
        said: &str,
        type_name: &str,
        meaning: Option<&Meant>,
        members: &Members,
        of: &Description,
    ) -> Result<Slot, String> {
        let shape = self.shape(type_name, of)?;
        let name = snake(said);
        match (told_by(said, members), shape.plain) {
            (Some(Teller::List(list, scale)), Some(plain)) if meaning.is_none() => {
                return Ok(Slot::Count {
                    name,
                    plain,
                    list: snake(list),
                    scale,
                });
            }
            (Some(Teller::Switch(switch)), Some(plain)) => {
                return Ok(Slot::Mask {
                    name,
                    plain,
                    values: snake(switch),
                });
            }
            _ => {}
        }
        Ok(match (meaning, shape.plain) {
            (Some(Meant::Always(enumeration)), Some(plain)) if shape.rust != "bool" => {
                if !matches!(plain, Plain::U8 | Plain::U16 | Plain::U32) {
                    return Err(format!("`{said}` has a meaning and a sign, or 64 bits"));
                }
                Slot::Meant {
                    name,
                    enumeration: self.meaning(enumeration, of, true)?,
                    plain,
                }
            }
            (Some(Meant::Sometimes(enumeration)), _) => {
                self.meaning(enumeration, of, false)?;
                Slot::Value { name, shape }
            }
            _ => Slot::Value { name, shape },
        })
    }

    fn list(
        &mut self,
        said: &str,
        type_name: &str,
        count: Option<&Expression>,
        members: &Members,
        of: &Description,
    ) -> Result<Slot, String> {
        let shape = self.shape(type_name, of)?;
        if shape.least == 0 {
            return Err(format!("`{said}`, a list of what may take no byte"));
        }
        let name = snake(said);
        Ok(match count {
            None => {
                return Err(format!(
                    "`{said}`, a list without a count, is not written yet"
                ));
            }
            Some(Expression::Value(count)) => Slot::Array {
                name,
                shape,
                count: *count,
            },
            Some(count) => Slot::List {
                name,
                shape,
                count: match only(count) {
                    Some((of, scale))
                        if matches!(told_by(of, members), Some(Teller::List(..)))
                            && is_unmeant(of, members) =>
                    {
                        Count::Of(snake(of), scale)
                    }
                    _ => Count::Worked(worked(count)?),
                },
            },
        })
    }

    /// What one bit of a switch says is there.
    fn optional(&mut self, case: &Case, of: &Description) -> Result<Optional, String> {
        let ([(enumeration, meaning)], [member], true) =
            (&*case.values, &*case.members, case.by_bit)
        else {
            return Err("only one value by bit is written yet".to_owned());
        };
        let (_, enumeration) = self.library.enumeration_named(enumeration, of)?;
        let known = enumeration.what.iter().find(|it| it.name == *meaning);
        let Some(Meaning {
            value: bit,
            is_bit: true,
            ..
        }) = known
        else {
            return Err(format!("`{meaning}` is no bit"));
        };
        let slot = self.slot(member, &case.members, of, "")?;
        if !matches!(slot, Slot::Value { .. } | Slot::Meant { .. }) {
            return Err("only a value is written yet".to_owned());
        }
        Ok(Optional { bit: *bit, slot })
    }

    /// The bytes of a union, all of whose ways to be read must take as many.
    pub(super) fn union_size(
        &mut self,
        members: &Members,
        of: &Description,
    ) -> Result<u64, String> {
        let mut sizes = BTreeSet::new();
        for slot in self.slots(members, of, "")? {
            match slot {
                Slot::Array { shape, count, .. } if shape.plain.is_some() => {
                    sizes.insert(shape.least.saturating_mul(count.into()));
                }
                _ => return Err("only a union of numbers is written yet".to_owned()),
            }
        }
        match (sizes.pop_first(), sizes.pop_first()) {
            (Some(size), None) => Ok(size),
            _ => Err("a union whose sizes differ".to_owned()),
        }
    }
}

fn plain_name(plain: Plain) -> Result<&'static str, String> {
    Ok(match plain {
        Plain::Bool => "bool",
        Plain::U8 => "u8",
        Plain::U16 => "u16",
        Plain::U32 => "u32",
        Plain::U64 => "u64",
        Plain::I8 => "i8",
        Plain::I16 => "i16",
        Plain::I32 => "i32",
        Plain::I64 => "i64",
        Plain::F32 | Plain::F64 => return Err("a fractional number is not written yet".to_owned()),
    })
}

/// What says a number by itself, so that the code does not ask for it.
enum Teller<'m> {
    List(&'m str, Scale),
    Switch(&'m str),
}

/// The list whose count the member `name` is, or the switch that looks at it, where nothing else names it.
fn told_by<'m>(name: &str, members: &'m Members) -> Option<Teller<'m>> {
    let is_it = |it: &Expression| matches!(it, Expression::Field(it) if it == name);
    let mut mentions = 0;
    let mut teller = None;
    for member in members {
        let expression = match member {
            Member::List {
                name: list,
                count: Some(count),
                ..
            } => {
                if let Some((of, scale)) = only(count)
                    && of == name
                {
                    teller = Some(Teller::List(list, scale));
                }
                count
            }
            Member::Switch {
                name: switch, on, ..
            } => {
                if is_it(on) {
                    teller = Some(Teller::Switch(switch));
                }
                on
            }
            Member::Computed { value, .. } => value,
            Member::Length(length) => length,
            Member::Descriptor {
                count: Some(count), ..
            } => count,
            _ => continue,
        };
        mentions += mentions_of(name, expression);
    }
    teller.filter(|_| mentions == 1)
}

/// The one member that a list's count comes from, and what that member counts.
fn only(count: &Expression) -> Option<(&str, Scale)> {
    Some(match count {
        Expression::Field(name) => (name, Scale::One),
        Expression::Operation(operator, left, right) => match (operator, &**left, &**right) {
            (_, _, Expression::Value(0)) => return None,
            (Operator::Divide, Expression::Field(name), Expression::Value(by)) => {
                (name, Scale::Finer(*by))
            }
            (Operator::Multiply, Expression::Field(name), Expression::Value(by)) => {
                (name, Scale::Coarser(*by))
            }
            _ => return None,
        },
        _ => return None,
    })
}

fn mentions_of(name: &str, expression: &Expression) -> usize {
    match expression {
        Expression::Field(it) => usize::from(it == name),
        Expression::Operation(_, left, right) => mentions_of(name, left) + mentions_of(name, right),
        Expression::Complement(of) | Expression::Bits(of) => mentions_of(name, of),
        Expression::Sum(_, each) => each.as_ref().map_or(0, |each| mentions_of(name, each)),
        Expression::Value(_) | Expression::Parameter(_) | Expression::Element => 0,
    }
}

fn is_unmeant(name: &str, members: &Members) -> bool {
    members
        .iter()
        .any(|member| matches!(member, Member::Field { name: it, meaning: None, .. } if it == name))
}

/// The code that works out a list's count from the values named as the members are.
fn worked(count: &Expression) -> Result<String, String> {
    Ok(match count {
        Expression::Value(value) => format!("Some({value})"),
        Expression::Field(name) => format!("Some(u64::from({}))", snake(name)),
        Expression::Operation(operator, left, right) => {
            let does = match operator {
                Operator::Multiply => "multiply",
                Operator::Divide => "divide",
                _ => return Err("an operation that is not written yet".to_owned()),
            };
            format!(
                "wire::length::{does}({}, {})",
                worked(left)?,
                worked(right)?
            )
        }
        _ => return Err("a count that is not written yet".to_owned()),
    })
}

/// The name of a number that a count, a mask or a meaning is of.
pub(super) fn number_name(plain: Plain) -> &'static str {
    plain_name(plain).unwrap_or("f64")
}
