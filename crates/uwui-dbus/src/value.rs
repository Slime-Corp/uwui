//! The values that a message's body holds: the types of Rust that write and read them.
//!
//! Each value goes through [`Value`], a tree of D-Bus's own types, so that what comes from a bus is read in one
//! place, `wire.rs`, within one bound, whatever the type asked.

use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;

use crate::message::MessageError;
use crate::names;

/// A value as D-Bus types it. A container does not repeat its signature, which the body or the variant around it
/// holds once: a copy in each would take far more memory than the message did (RUSTSEC-2026-0741).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    U8(u8),
    Bool(bool),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F64(f64),
    Text(String),
    Path(ObjectPath),
    /// A signature sent as a value, which no type here reads: kept so that what stands beside it reads.
    Signature(String),
    Descriptor(Descriptor),
    /// An array of bytes, a picture's most often, held as it is.
    Bytes(Vec<u8>),
    Array(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    Structure(Vec<Value>),
    Variant(Box<Variant>),
}

mod sealed {
    /// Kept to this crate, so that a value always matches its signature.
    pub trait Sealed {}
}
use sealed::Sealed;

/// A type of Rust that stands for a type of D-Bus.
///
/// | Rust | D-Bus |
/// |---|---|
/// | `u8`, `bool`, `i16`, `u16`, `i32`, `u32`, `i64`, `u64`, `f64` | `y`, `b`, `n`, `q`, `i`, `u`, `x`, `t`, `d` |
/// | `String`, and `&str` to send | `s` |
/// | [`ObjectPath`] | `o` |
/// | [`Descriptor`], to receive | `h` |
/// | [`Variant`] | `v` |
/// | `Vec<T>` | `aT` |
/// | `HashMap<K, V>`, its key of a basic type | `a{KV}` |
/// | a tuple of 1 to 10 types | `(…)`, a structure |
pub trait Type: Sealed {
    /// Adds the type's signature to `signature`.
    #[doc(hidden)]
    fn sign(signature: &mut String);
}

/// A [`Type`] that a message sent may hold.
pub trait ToBus: Type + Sized {
    #[doc(hidden)]
    fn into_value(self) -> Value;

    /// An array of them: bytes are held together.
    #[doc(hidden)]
    fn array_into_value(items: Vec<Self>) -> Value {
        Value::Array(items.into_iter().map(Self::into_value).collect())
    }
}

/// A [`Type`] that a message received is read as.
pub trait FromBus: Type + Sized {
    /// None when `value` is of another type, which its signature, compared first, rules out.
    #[doc(hidden)]
    fn from_value(value: Value) -> Option<Self>;

    #[doc(hidden)]
    fn array_from_value(value: Value) -> Option<Vec<Self>> {
        match value {
            Value::Array(items) => items.into_iter().map(Self::from_value).collect(),
            _ => None,
        }
    }
}

/// A [`Type`] that may be the key of a dictionary: a basic one.
pub trait Key: Type + Eq + Hash {}

/// The arguments of a message: a tuple of 1 to 10 values, `("name", 4_u32)` for the signature `su`. One argument
/// alone is a tuple too, `("name",)`; so is one structure, `(("name", 4_u32),)`, for `(su)`.
pub trait Arguments: Type {}

/// The signature of `T`.
pub(crate) fn signature_of<T: Type>() -> String {
    let mut signature = String::new();
    T::sign(&mut signature);
    signature
}

/// The signature of a message whose arguments are `T`: a structure's, without its parentheses.
pub(crate) fn signature_of_arguments<T: Arguments>() -> String {
    let mut signature = signature_of::<T>();
    signature.pop();
    signature.remove(0);
    signature
}

macro_rules! basic {
    ($($type:ty, $code:literal, $case:ident;)*) => {$(
        impl Sealed for $type {}
        impl Type for $type {
            fn sign(signature: &mut String) {
                signature.push($code);
            }
        }
        impl ToBus for $type {
            fn into_value(self) -> Value {
                Value::$case(self)
            }
        }
        impl FromBus for $type {
            fn from_value(value: Value) -> Option<Self> {
                match value {
                    Value::$case(value) => Some(value),
                    _ => None,
                }
            }
        }
    )*};
}

basic! {
    bool, 'b', Bool;
    i16, 'n', I16;
    u16, 'q', U16;
    i32, 'i', I32;
    u32, 'u', U32;
    i64, 'x', I64;
    u64, 't', U64;
    f64, 'd', F64;
    String, 's', Text;
    ObjectPath, 'o', Path;
}

macro_rules! keys {
    ($($type:ty),*) => {$(impl Key for $type {})*};
}

keys!(
    u8, bool, i16, u16, i32, u32, i64, u64, String, &str, ObjectPath
);

impl Sealed for u8 {}
impl Type for u8 {
    fn sign(signature: &mut String) {
        signature.push('y');
    }
}
impl ToBus for u8 {
    fn into_value(self) -> Value {
        Value::U8(self)
    }

    fn array_into_value(items: Vec<u8>) -> Value {
        Value::Bytes(items)
    }
}
impl FromBus for u8 {
    fn from_value(value: Value) -> Option<u8> {
        match value {
            Value::U8(value) => Some(value),
            _ => None,
        }
    }

    fn array_from_value(value: Value) -> Option<Vec<u8>> {
        match value {
            Value::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }
}

impl Sealed for &str {}
impl Type for &str {
    fn sign(signature: &mut String) {
        signature.push('s');
    }
}
impl ToBus for &str {
    fn into_value(self) -> Value {
        Value::Text(self.to_owned())
    }
}

impl<T: Type> Sealed for Vec<T> {}
impl<T: Type> Type for Vec<T> {
    fn sign(signature: &mut String) {
        signature.push('a');
        T::sign(signature);
    }
}
impl<T: ToBus> ToBus for Vec<T> {
    fn into_value(self) -> Value {
        T::array_into_value(self)
    }
}
impl<T: FromBus> FromBus for Vec<T> {
    fn from_value(value: Value) -> Option<Self> {
        T::array_from_value(value)
    }
}

impl<K: Key, V: Type> Sealed for HashMap<K, V> {}
impl<K: Key, V: Type> Type for HashMap<K, V> {
    fn sign(signature: &mut String) {
        signature.push_str("a{");
        K::sign(signature);
        V::sign(signature);
        signature.push('}');
    }
}
impl<K: Key + ToBus, V: ToBus> ToBus for HashMap<K, V> {
    fn into_value(self) -> Value {
        Value::Dict(
            self.into_iter()
                .map(|(key, value)| (key.into_value(), value.into_value()))
                .collect(),
        )
    }
}
impl<K: Key + FromBus, V: FromBus> FromBus for HashMap<K, V> {
    /// A key that comes twice keeps its last value.
    fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Dict(entries) => entries
                .into_iter()
                .map(|(key, value)| Some((K::from_value(key)?, V::from_value(value)?)))
                .collect(),
            _ => None,
        }
    }
}

macro_rules! tuples {
    ($(($($type:ident)+))*) => {$(
        impl<$($type: Type),+> Sealed for ($($type,)+) {}
        impl<$($type: Type),+> Arguments for ($($type,)+) {}
        impl<$($type: Type),+> Type for ($($type,)+) {
            fn sign(signature: &mut String) {
                signature.push('(');
                $($type::sign(signature);)+
                signature.push(')');
            }
        }
        impl<$($type: ToBus),+> ToBus for ($($type,)+) {
            #[allow(non_snake_case, reason = "each field takes its type's name")]
            fn into_value(self) -> Value {
                let ($($type,)+) = self;
                Value::Structure(vec![$($type.into_value()),+])
            }
        }
        impl<$($type: FromBus),+> FromBus for ($($type,)+) {
            fn from_value(value: Value) -> Option<Self> {
                let Value::Structure(fields) = value else {
                    return None;
                };
                let mut fields = fields.into_iter();
                let read = ($($type::from_value(fields.next()?)?,)+);
                fields.next().is_none().then_some(read)
            }
        }
    )*};
}

tuples! {
    (A)
    (A B)
    (A B C)
    (A B C D)
    (A B C D E)
    (A B C D E F)
    (A B C D E F G)
    (A B C D E F G H)
    (A B C D E F G H I)
    (A B C D E F G H I J)
}

/// An object's path, `/org/freedesktop/DBus`, always a valid one.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectPath(String);

impl ObjectPath {
    /// The path that `path` writes.
    ///
    /// # Errors
    ///
    /// When it breaks the specification's rules: a `/` before each element, of `[A-Za-z0-9_]`, and none at the end.
    pub fn new(path: impl Into<String>) -> Result<ObjectPath, MessageError> {
        let path = path.into();
        match names::check_object_path(&path) {
            Ok(()) => Ok(ObjectPath(path)),
            Err(why) => Err(MessageError::invalid("path", &path, "object path", why)),
        }
    }

    /// Its text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ObjectPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A file descriptor that came with a message, as its body names it: its place among those that
/// [`Message::into_descriptors`](crate::Message::into_descriptors) gives. This client sends none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Descriptor(pub(crate) usize);

impl Descriptor {
    /// Its place among the message's descriptors, which is always there in the message that it was read from.
    pub fn index(self) -> usize {
        self.0
    }
}

impl Sealed for Descriptor {}
impl Type for Descriptor {
    fn sign(signature: &mut String) {
        signature.push('h');
    }
}
impl FromBus for Descriptor {
    fn from_value(value: Value) -> Option<Descriptor> {
        match value {
            Value::Descriptor(descriptor) => Some(descriptor),
            _ => None,
        }
    }
}

/// A value that says its own type, D-Bus's `v`: a property's, most often.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub(crate) signature: Box<str>,
    pub(crate) value: Value,
}

impl Variant {
    /// `value` and its type.
    pub fn new<T: ToBus>(value: T) -> Variant {
        Variant {
            signature: signature_of::<T>().into(),
            value: value.into_value(),
        }
    }

    /// The signature of its value, `s` for a string.
    pub fn signature(&self) -> &str {
        &self.signature
    }

    /// A copy of its value, when it is of the type `T`.
    pub fn get<T: FromBus>(&self) -> Option<T> {
        self.is_of::<T>()
            .then(|| T::from_value(self.value.clone()))?
    }

    /// Its value, when it is of the type `T`, without a copy: for a long text or a picture.
    pub fn into_inner<T: FromBus>(self) -> Option<T> {
        self.is_of::<T>().then(|| T::from_value(self.value))?
    }

    fn is_of<T: FromBus>(&self) -> bool {
        *self.signature == *signature_of::<T>()
    }
}

impl Sealed for Variant {}
impl Type for Variant {
    fn sign(signature: &mut String) {
        signature.push('v');
    }
}
impl ToBus for Variant {
    fn into_value(self) -> Value {
        Value::Variant(Box::new(self))
    }
}
impl FromBus for Variant {
    fn from_value(value: Value) -> Option<Variant> {
        match value {
            Value::Variant(variant) => Some(*variant),
            _ => None,
        }
    }
}
