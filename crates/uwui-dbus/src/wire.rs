//! D-Bus's encoding, which zbus's `wire` module does until uwui writes its own: the one module that names zbus or
//! serde, neither of which shows in the crate's interface.
//!
//! What comes from a bus is read here into this crate's own [`Value`]s, not into zbus's `Variant`s, so that how
//! much memory a message takes is bounded here: by [`MAX_VALUES`], and by the message's own size.

use std::cell::Cell;
use std::fmt;
use std::os::fd::{AsFd, AsRawFd, OwnedFd};

use serde::de::{
    Deserialize, DeserializeSeed, Deserializer, Error as _, IgnoredAny, MapAccess, SeqAccess,
    Visitor,
};
use serde::ser::{
    Error as _, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeTuple, Serializer,
};
use zbus::wire::serialized::{Context, Data};
use zbus::wire::{DynamicType, Endian, Signature, to_bytes_for_signature};

use crate::message::MessageError;
use crate::names::MAX_NAME;
use crate::value::{Descriptor, ObjectPath, Value, Variant};

/// The most values that a body may hold, containers included, and each type that a variant's signature names. A value
/// takes 32 bytes once read, where a message may write it in one or two: without a bound, a message of 4 MiB would take
/// a hundred. The longest lists of real programs, the children of a node of an interface's tree, hold a few thousand; a
/// picture's bytes count for one.
pub(crate) const MAX_VALUES: usize = 1 << 18;

/// The order of a number's bytes in a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    Little,
    Big,
}

impl Order {
    /// The order that a message's first byte names.
    pub(crate) fn of(byte: u8) -> Option<Order> {
        match byte {
            b'l' => Some(Order::Little),
            b'B' => Some(Order::Big),
            _ => None,
        }
    }

    fn context(self) -> Context {
        let endian = match self {
            Order::Little => Endian::Little,
            Order::Big => Endian::Big,
        };
        Context::new(endian, 0)
    }
}

/// The parsed form of the signature of a message's arguments: a structure of them, but for one alone, which is
/// itself; that of a single structure is a structure that holds it.
fn arguments(signature: &str) -> Result<Signature, MessageError> {
    if signature.len() > MAX_NAME {
        return Err(MessageError::malformed("a signature longer than 255 bytes"));
    }
    Signature::from_message_body_bytes(signature.as_bytes()).map_err(MessageError::malformed)
}

/// Whether `signature` is a message's, none included.
pub(crate) fn check_signature(signature: &str) -> Result<(), MessageError> {
    arguments(signature).map(|_| ())
}

/// `values`, the arguments that `signature` types, one at least, in little-endian bytes.
pub(crate) fn encode_arguments(
    signature: &str,
    values: Vec<Value>,
) -> Result<Vec<u8>, MessageError> {
    let parsed = arguments(signature)?;
    let value = match (&parsed, values) {
        (Signature::Structure(_), values) => Value::Structure(values),
        (_, mut values) => values
            .pop()
            .ok_or_else(|| MessageError::malformed("no value for its signature"))?,
    };
    let written = Written {
        signature: &parsed,
        value: &value,
    };
    let encoded = to_bytes_for_signature(Order::Little.context(), parsed.clone(), &written)
        .map_err(MessageError::malformed)?;
    Ok(encoded.bytes().to_vec())
}

/// The arguments that `bytes` hold, typed by `signature`, which is not empty. A descriptor is read as its place among
/// `descriptors`, and refused when it is none of them.
pub(crate) fn decode_arguments(
    signature: &str,
    bytes: &[u8],
    order: Order,
    descriptors: &[OwnedFd],
) -> Result<Vec<Value>, MessageError> {
    let parsed = arguments(signature)?;
    let left = Cell::new(MAX_VALUES);
    let reading = Reading {
        signature: &parsed,
        left: &left,
        descriptors,
    };
    let borrowed = descriptors.iter().map(AsFd::as_fd);
    let data = Data::new_borrowed_fds(bytes, order.context(), borrowed);
    let (value, read) = data
        .deserialize_with_seed(reading)
        .map_err(MessageError::malformed)?;
    // One byte too many when the last string lacks the zero that ends it, which zbus skips without a look.
    if read != bytes.len() {
        return Err(MessageError::malformed(
            "arguments that do not end where the message does",
        ));
    }
    Ok(match (parsed, value) {
        (Signature::Structure(_), Value::Structure(values)) => values,
        (_, value) => vec![value],
    })
}

/// A value to write, and its signature, which says how.
struct Written<'a> {
    signature: &'a Signature,
    value: &'a Value,
}

impl Serialize for Written<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let with = |signature, value| Written { signature, value };
        match (self.value, self.signature) {
            (Value::U8(value), _) => serializer.serialize_u8(*value),
            (Value::Bool(value), _) => serializer.serialize_bool(*value),
            (Value::I16(value), _) => serializer.serialize_i16(*value),
            (Value::U16(value), _) => serializer.serialize_u16(*value),
            (Value::I32(value), _) => serializer.serialize_i32(*value),
            (Value::U32(value), _) => serializer.serialize_u32(*value),
            (Value::I64(value), _) => serializer.serialize_i64(*value),
            (Value::U64(value), _) => serializer.serialize_u64(*value),
            (Value::F64(value), _) => serializer.serialize_f64(*value),
            // A bus disconnects whoever sends one, and zbus writes it.
            (Value::Text(text), _) if text.contains('\0') => {
                Err(S::Error::custom("a string that holds a zero"))
            }
            (Value::Text(text) | Value::Signature(text), _) => serializer.serialize_str(text),
            (Value::Path(path), _) => serializer.serialize_str(path.as_str()),
            (Value::Descriptor(_), _) => Err(S::Error::custom("a file descriptor is never sent")),
            (Value::Bytes(bytes), _) => serializer.serialize_bytes(bytes),
            (Value::Array(items), Signature::Array(item)) => {
                let mut array = serializer.serialize_seq(Some(items.len()))?;
                for value in items {
                    array.serialize_element(&with(item.signature(), value))?;
                }
                array.end()
            }
            (Value::Dict(entries), Signature::Dict { key, value }) => {
                let mut dict = serializer.serialize_map(Some(entries.len()))?;
                for (one, other) in entries {
                    dict.serialize_entry(
                        &with(key.signature(), one),
                        &with(value.signature(), other),
                    )?;
                }
                dict.end()
            }
            (Value::Structure(values), Signature::Structure(fields)) => {
                let mut structure = serializer.serialize_tuple(values.len())?;
                for (signature, value) in fields.iter().zip(values) {
                    structure.serialize_element(&with(signature, value))?;
                }
                structure.end()
            }
            (Value::Variant(variant), _) => {
                if variant.signature.len() > MAX_NAME {
                    return Err(S::Error::custom("a signature longer than 255 bytes"));
                }
                let signature = Signature::from_bytes(variant.signature.as_bytes())
                    .map_err(S::Error::custom)?;
                serialize_variant(
                    serializer,
                    &variant.signature,
                    &with(&signature, &variant.value),
                )
            }
            (Value::Array(_) | Value::Dict(_) | Value::Structure(_), _) => Err(S::Error::custom(
                "a value that is not of its signature's type",
            )),
        }
    }
}

/// A variant as zbus takes one: its value's signature, then its value.
fn serialize_variant<S: Serializer>(
    serializer: S,
    signature: &str,
    value: &impl Serialize,
) -> Result<S::Ok, S::Error> {
    let mut variant = serializer.serialize_struct("Variant", 2)?;
    variant.serialize_field("signature", signature)?;
    variant.serialize_field("value", value)?;
    variant.end()
}

/// Reads a value of `signature`.
#[derive(Clone, Copy)]
struct Reading<'a> {
    signature: &'a Signature,
    /// How many values the body may hold still.
    left: &'a Cell<usize>,
    descriptors: &'a [OwnedFd],
}

impl<'a> Reading<'a> {
    /// The same reading, of a value of `signature` within this one.
    fn of<'b>(self, signature: &'b Signature) -> Reading<'b>
    where
        'a: 'b,
    {
        Reading { signature, ..self }
    }

    /// Counts `values` more, unless they are more than the body may still hold.
    fn count(self, values: usize) -> Result<(), String> {
        let left = self.left.get().checked_sub(values);
        self.left
            .set(left.ok_or_else(|| format!("more than the {MAX_VALUES} values that are read"))?);
        Ok(())
    }
}

impl DynamicType for Reading<'_> {
    fn signature(&self) -> Signature {
        self.signature.clone()
    }
}

impl<'de> DeserializeSeed<'de> for Reading<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        self.count(1).map_err(D::Error::custom)?;
        match self.signature {
            Signature::U8 => u8::deserialize(deserializer).map(Value::U8),
            Signature::Bool => bool::deserialize(deserializer).map(Value::Bool),
            Signature::I16 => i16::deserialize(deserializer).map(Value::I16),
            Signature::U16 => u16::deserialize(deserializer).map(Value::U16),
            Signature::I32 => i32::deserialize(deserializer).map(Value::I32),
            Signature::U32 => u32::deserialize(deserializer).map(Value::U32),
            Signature::I64 => i64::deserialize(deserializer).map(Value::I64),
            Signature::U64 => u64::deserialize(deserializer).map(Value::U64),
            Signature::F64 => f64::deserialize(deserializer).map(Value::F64),
            Signature::Str => String::deserialize(deserializer).map(Value::Text),
            Signature::Signature => String::deserialize(deserializer).map(Value::Signature),
            Signature::ObjectPath => ObjectPath::new(String::deserialize(deserializer)?)
                .map(Value::Path)
                .map_err(D::Error::custom),
            // zbus gives the descriptor itself, by its number in this process.
            Signature::Fd => {
                let number = i32::deserialize(deserializer)?;
                self.descriptors
                    .iter()
                    .position(|descriptor| descriptor.as_raw_fd() == number)
                    .map(|index| Value::Descriptor(Descriptor(index)))
                    .ok_or_else(|| D::Error::custom("a file descriptor that did not come"))
            }
            Signature::Array(item) if *item.signature() == Signature::U8 => {
                <&[u8]>::deserialize(deserializer).map(|bytes| Value::Bytes(bytes.to_vec()))
            }
            Signature::Array(_) | Signature::Structure(_) | Signature::Variant => {
                deserializer.deserialize_seq(self)
            }
            Signature::Dict { .. } => deserializer.deserialize_map(self),
            _ => Err(D::Error::custom("a type that D-Bus has not")),
        }
    }
}

impl<'de> Visitor<'de> for Reading<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a value of signature {:?}", self.signature.to_string())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let cut = || A::Error::custom("a container that ends before its last value");
        match self.signature {
            Signature::Array(item) => {
                let mut items = Vec::new();
                while let Some(value) = from.next_element_seed(self.of(item.signature()))? {
                    items.push(value);
                }
                // A list grows by doubling, and has room for four at least: a hostile message holds many of one.
                items.shrink_to_fit();
                Ok(Value::Array(items))
            }
            Signature::Structure(fields) => {
                let mut values = Vec::with_capacity(fields.len());
                for field in fields.iter() {
                    values.push(from.next_element_seed(self.of(field))?.ok_or_else(cut)?);
                }
                Ok(Value::Structure(values))
            }
            Signature::Variant => {
                let text: &str = from.next_element()?.ok_or_else(cut)?;
                // Parsing it costs by its length, for each variant again: 4 MiB of long ones would take a tenth of a
                // second.
                self.count(text.len()).map_err(A::Error::custom)?;
                let signature = Signature::from_bytes(text.as_bytes()).map_err(A::Error::custom)?;
                single(text, &signature).map_err(A::Error::custom)?;
                let value = from
                    .next_element_seed(self.of(&signature))?
                    .ok_or_else(cut)?;
                Ok(Value::Variant(Box::new(Variant {
                    signature: text.into(),
                    value,
                })))
            }
            _ => Err(A::Error::custom("a sequence where its signature has none")),
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let Signature::Dict { key, value } = self.signature else {
            return Err(A::Error::custom(
                "a dictionary where its signature has none",
            ));
        };
        let mut entries = Vec::new();
        while let Some(entry) =
            from.next_entry_seed(self.of(key.signature()), self.of(value.signature()))?
        {
            entries.push(entry);
        }
        entries.shrink_to_fit();
        Ok(Value::Dict(entries))
    }
}

/// Refuses `text`, a variant's signature parsed as `signature`, when it names none or several types: zbus reads `su`
/// as the structure `(su)`.
fn single(text: &str, signature: &Signature) -> Result<(), &'static str> {
    match signature {
        Signature::Unit => Err("a variant without a type"),
        Signature::Structure(_)
            if !text.starts_with('(') || signature.string_len() != text.len() =>
        {
            Err("a variant of several types")
        }
        _ => Ok(()),
    }
}

/// The value of one field of a message's header.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Field<'a> {
    Path(&'a str),
    Text(&'a str),
    Signature(&'a str),
    Number(u32),
    /// Of a type that no field known here has.
    Other,
}

/// The codes of a header's fields.
pub(crate) const PATH: u8 = 1;
pub(crate) const INTERFACE: u8 = 2;
pub(crate) const MEMBER: u8 = 3;
pub(crate) const ERROR_NAME: u8 = 4;
pub(crate) const REPLY_SERIAL: u8 = 5;
pub(crate) const DESTINATION: u8 = 6;
pub(crate) const SENDER: u8 = 7;
pub(crate) const SIGNATURE: u8 = 8;
pub(crate) const UNIX_FDS: u8 = 9;

impl Serialize for Field<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Field::Path(text) => serialize_variant(serializer, "o", text),
            Field::Text(text) => serialize_variant(serializer, "s", text),
            Field::Signature(text) => serialize_variant(serializer, "g", text),
            Field::Number(number) => serialize_variant(serializer, "u", number),
            Field::Other => Err(S::Error::custom("a field of a type unknown here")),
        }
    }
}

impl<'de> Deserialize<'de> for Field<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Field<'de>, D::Error> {
        deserializer.deserialize_seq(FieldVisitor)
    }
}

struct FieldVisitor;

impl<'de> Visitor<'de> for FieldVisitor {
    type Value = Field<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the value of a header's field")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Field<'de>, A::Error> {
        let cut = || A::Error::custom("a header's field without its value");
        let signature: &str = from.next_element()?.ok_or_else(cut)?;
        Ok(match signature {
            "o" => Field::Path(from.next_element()?.ok_or_else(cut)?),
            "s" => Field::Text(from.next_element()?.ok_or_else(cut)?),
            "g" => Field::Signature(from.next_element()?.ok_or_else(cut)?),
            "u" => Field::Number(from.next_element()?.ok_or_else(cut)?),
            _ => {
                from.next_element::<IgnoredAny>()?.ok_or_else(cut)?;
                Field::Other
            }
        })
    }
}

/// The fields of a header that was read, those that this client knows.
#[derive(Debug, Default)]
pub(crate) struct Fields {
    pub(crate) path: Option<String>,
    pub(crate) interface: Option<String>,
    pub(crate) member: Option<String>,
    pub(crate) error_name: Option<String>,
    pub(crate) reply_serial: Option<u32>,
    pub(crate) destination: Option<String>,
    pub(crate) sender: Option<String>,
    pub(crate) signature: Option<String>,
    /// How many file descriptors come with the message.
    pub(crate) descriptors: Option<u32>,
}

impl Fields {
    /// Keeps `field`, whose code is `code`; one whose code is unknown, which the specification may add later, is
    /// left out, as it asks.
    fn take(&mut self, code: u8, field: Field<'_>) -> Result<(), String> {
        fn keep<T>(code: u8, into: &mut Option<T>, value: Option<T>) -> Result<(), String> {
            if value.is_none() {
                return Err(format!("a header's field {code} of a wrong type"));
            }
            if into.is_some() {
                return Err(format!("a header's field {code} that comes twice"));
            }
            *into = value;
            Ok(())
        }
        let path = |field| match field {
            Field::Path(path) => Some(path.to_owned()),
            _ => None,
        };
        let text = |field| match field {
            Field::Text(text) => Some(text.to_owned()),
            _ => None,
        };
        let signature = |field| match field {
            Field::Signature(text) => Some(text.to_owned()),
            _ => None,
        };
        let number = |field| match field {
            Field::Number(number) => Some(number),
            _ => None,
        };
        match code {
            0 => Err("a header's field of code 0".to_owned()),
            PATH => keep(code, &mut self.path, path(field)),
            INTERFACE => keep(code, &mut self.interface, text(field)),
            MEMBER => keep(code, &mut self.member, text(field)),
            ERROR_NAME => keep(code, &mut self.error_name, text(field)),
            REPLY_SERIAL => keep(code, &mut self.reply_serial, number(field)),
            DESTINATION => keep(code, &mut self.destination, text(field)),
            SENDER => keep(code, &mut self.sender, text(field)),
            SIGNATURE => keep(code, &mut self.signature, signature(field)),
            UNIX_FDS => keep(code, &mut self.descriptors, number(field)),
            _ => Ok(()),
        }
    }
}

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Fields, D::Error> {
        deserializer.deserialize_seq(FieldsVisitor)
    }
}

struct FieldsVisitor;

impl<'de> Visitor<'de> for FieldsVisitor {
    type Value = Fields;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a header's fields")
    }

    /// Each field is taken as it comes: no list of them is held, however long a hostile one is.
    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Fields, A::Error> {
        let mut fields = Fields::default();
        while let Some((code, field)) = from.next_element::<(u8, Field<'de>)>()? {
            fields.take(code, field).map_err(A::Error::custom)?;
        }
        Ok(fields)
    }
}

/// The signature of a message's header: its byte order, its kind, its flags, the protocol's version, its body's
/// length, its serial and its fields, each a code and a variant.
const HEADER: &str = "(yyyyuua(yv))";

/// What a header holds before its fields.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fixed {
    pub(crate) kind: u8,
    pub(crate) flags: u8,
    pub(crate) version: u8,
    pub(crate) body_length: u32,
    pub(crate) serial: u32,
}

/// A header in little-endian bytes, without the padding before its body.
pub(crate) fn encode_header(
    fixed: Fixed,
    fields: &[(u8, Field<'_>)],
) -> Result<Vec<u8>, MessageError> {
    let header = (
        b'l',
        fixed.kind,
        fixed.flags,
        fixed.version,
        fixed.body_length,
        fixed.serial,
        fields,
    );
    let encoded = to_bytes_for_signature(Order::Little.context(), HEADER, &header)
        .map_err(MessageError::malformed)?;
    Ok(encoded.bytes().to_vec())
}

/// Reads the header that `message` begins with, and says where it ends: past the message's own end, by a byte, when
/// its last string lacks the zero that ends it, which zbus skips without a look.
pub(crate) fn decode_header(
    message: &[u8],
    order: Order,
) -> Result<(Fixed, Fields, usize), MessageError> {
    type Header = (u8, u8, u8, u8, u32, u32, Fields);
    let data = Data::new(message, order.context());
    let (header, end): (Header, usize) = data
        .deserialize_for_signature(HEADER)
        .map_err(MessageError::malformed)?;
    let (_, kind, flags, version, body_length, serial, fields) = header;
    let fixed = Fixed {
        kind,
        flags,
        version,
        body_length,
        serial,
    };
    Ok((fixed, fields, end))
}
