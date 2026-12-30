//! What the official descriptions say, once read.

/// One description: the core protocol or an extension.
#[derive(Clone, Debug)]
pub struct Description {
    /// The name that the other descriptions give it, such as `xfixes`.
    pub name: String,
    /// The name that a server knows the extension by, such as `XFIXES`. None for the core protocol.
    pub extension: Option<String>,
    /// The version of the extension that it describes.
    pub version: Option<(u32, u32)>,
    /// The descriptions whose types this one names.
    pub imports: Vec<String>,
    /// The types of values, in the file's order.
    pub types: Vec<Declared<Type>>,
    /// The meanings of numbers.
    pub enumerations: Vec<Declared<Vec<Meaning>>>,
    /// What a client asks.
    pub requests: Vec<Declared<Request>>,
    /// What a server tells unasked.
    pub events: Vec<Declared<Event>>,
    /// What a server answers to a request at fault.
    pub errors: Vec<Declared<Error>>,
}

/// What a description declares, by its name there.
#[derive(Clone, Debug)]
pub struct Declared<T> {
    /// Its name, as written there.
    pub name: String,
    /// What it is.
    pub what: T,
}

/// A type of values.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Type {
    /// The number of something that the server holds, a window or an atom.
    Id,
    /// The number of one of several things, each of a type of this name.
    OneOf(Vec<String>),
    /// Another name of a type.
    Alias(String),
    /// Members one after the other.
    Structure(Members),
    /// The same bytes read in one way or another.
    Union(Members),
    /// Any event of those that some extensions have.
    AnyEvent,
}

impl Type {
    /// Whether it is the number of something that the server holds.
    pub(crate) fn is_id(&self) -> bool {
        matches!(self, Self::Id | Self::OneOf(_))
    }
}

/// What one meaning of a number is called, and the number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meaning {
    /// Its name.
    pub name: String,
    /// The number, or the bit's own number where it is a bit.
    pub value: u32,
    /// Whether it is one bit, which others may join.
    pub is_bit: bool,
}

/// A request.
#[derive(Clone, Debug)]
pub struct Request {
    /// Its number within the core protocol or its extension.
    pub number: u8,
    /// What it carries.
    pub members: Members,
    /// What the server answers, if it does.
    pub reply: Option<Members>,
}

/// An event.
#[derive(Clone, Debug)]
pub struct Event {
    /// Its number, from the extension's first.
    pub number: u16,
    /// Whether it carries the number of the last request that the server had handled. One does not.
    pub has_sequence: bool,
    /// Whether it is of the longer form, `XGE`, that the newest extensions use.
    pub is_generic: bool,
    /// What it carries.
    pub members: Members,
}

/// An error.
#[derive(Clone, Debug)]
pub struct Error {
    /// Its number, from the extension's first. None for one that no server sends, whose shape others take.
    pub number: Option<u8>,
    /// The error whose shape it takes.
    pub like: Option<String>,
    /// What it carries, where it does not take another's shape. Every error carries the same.
    pub members: Members,
}

/// What a message, a structure or a case carries, in order.
pub type Members = Vec<Member>;

/// One thing that a message carries.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Member {
    /// A value.
    Field {
        /// Its name.
        name: String,
        /// Its type, as written.
        of: String,
        /// The enumeration that says what it means, if one does.
        meaning: Option<Meant>,
    },
    /// Bytes that say nothing.
    Padding(Padding),
    /// Values of one type, one after the other.
    List {
        /// Its name.
        name: String,
        /// The type of each, as written.
        of: String,
        /// How many. None where it goes on to the message's end.
        count: Option<Expression>,
        /// The enumeration that says what each means, if one does.
        meaning: Option<Meant>,
    },
    /// A file descriptor beside the bytes, or several.
    Descriptor {
        /// Its name.
        name: String,
        /// How many. None for one.
        count: Option<Expression>,
    },
    /// A value that the others give.
    Computed {
        /// Its name.
        name: String,
        /// Its type, as written.
        of: String,
        /// What it is.
        value: Expression,
    },
    /// Members that are there or not by the value of another.
    Switch {
        /// Its name.
        name: String,
        /// What decides.
        on: Expression,
        /// What may be there, in order.
        cases: Vec<Case>,
    },
    /// The length of the whole structure in bytes, whatever its members take.
    Length(Expression),
}

/// Bytes that say nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Padding {
    /// So many.
    Bytes(u32),
    /// Up to a multiple of so many, from the start of what holds them.
    To(u32),
}

/// The enumeration that says what a number means.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Meant {
    /// The number is one of its meanings, or several of its bits.
    Always(String),
    /// The number is something else, but for the values that the enumeration names: an atom, or `Any`.
    Sometimes(String),
}

/// Members that are there for some values of what a switch looks at.
#[derive(Clone, Debug)]
pub struct Case {
    /// Whether one bit is enough, or the whole value must be equal.
    pub by_bit: bool,
    /// The values: an enumeration and the name of a meaning.
    pub values: Vec<(String, String)>,
    /// What is there.
    pub members: Members,
}

/// A number that a message's other values give.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Expression {
    /// This number.
    Value(u32),
    /// The value of the member of this name.
    Field(String),
    /// A value of what holds the structure, which the structure does not say.
    Parameter(String),
    /// Two numbers and what is done with them.
    Operation(Operator, Box<Expression>, Box<Expression>),
    /// Every bit of a number turned.
    Complement(Box<Expression>),
    /// How many of a number's bits are 1.
    Bits(Box<Expression>),
    /// The sum over the list of this name, of its elements or of what each gives.
    Sum(String, Option<Box<Expression>>),
    /// The element at hand, within a sum.
    Element,
}

/// What is done with two numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Operator {
    /// `+`
    Add,
    /// `-`
    Subtract,
    /// `*`
    Multiply,
    /// `/`, the remainder dropped.
    Divide,
    /// `&`
    And,
}
