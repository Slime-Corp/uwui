//! A message of D-Bus
//! ([the specification](https://dbus.freedesktop.org/doc/dbus-specification.html#message-protocol)).
//!
//! It is a fixed part of 12 bytes, an array of header fields, padding to 8 bytes, then its body. The fields say
//! where it goes, whom it answers and what its body holds.
//!
//! The same rules hold for a message sent and for one received, [`Message::check_header`]: a bus disconnects
//! whoever breaks them, and a name that a program took from a message may go into one of its own.

use std::fmt;
use std::os::fd::OwnedFd;

use thiserror::Error;

use crate::names::{self, LOCAL_INTERFACE, LOCAL_PATH, MAX_NAME};
use crate::value::{Arguments, FromBus, ToBus, Value, signature_of_arguments};
use crate::wire::{self, Field, Fixed, Order};

/// The longest message sent, or held as it comes, its header and its body: 4 MiB, far under the 128 MiB of the
/// specification, so that one message never holds a program's memory nor its loop. The arguments of a longer one are
/// let go as they come.
pub const MAX_MESSAGE: usize = 4 << 20;

/// The longest message of the specification: past it, a length is no length, and the stream cannot be followed.
const LONGEST: usize = 128 << 20;

/// The longest header sent or received: 64 KiB. Its names take 255 bytes each and its path a few hundred, but a hostile
/// one, read as soon as it comes, would take a program's loop for a tenth of a second at 4 MiB.
pub(crate) const MAX_HEADER: usize = 64 << 10;

/// The flag of a call that wants no reply.
pub const NO_REPLY_EXPECTED: u8 = 0x1;

/// The flag of a message for which the bus starts no program to receive it.
pub const NO_AUTO_START: u8 = 0x2;

/// The flag of a call whose service may ask the person for a password, as logind does.
pub const ALLOW_INTERACTIVE_AUTHORIZATION: u8 = 0x4;

/// The fixed part of a header and the length of its fields: what says how long the whole message is.
pub(crate) const FRAME_PREFIX: usize = 16;

/// The version of the protocol, the one that there is.
const VERSION: u8 = 1;

/// What a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A call, which waits for a reply unless it says otherwise.
    MethodCall,
    /// The reply to a call.
    MethodReturn,
    /// The error that answers a call.
    Error,
    /// A signal, to whoever asked the bus for it.
    Signal,
}

impl Kind {
    fn code(self) -> u8 {
        match self {
            Kind::MethodCall => 1,
            Kind::MethodReturn => 2,
            Kind::Error => 3,
            Kind::Signal => 4,
        }
    }

    fn of(code: u8) -> Option<Kind> {
        match code {
            1 => Some(Kind::MethodCall),
            2 => Some(Kind::MethodReturn),
            3 => Some(Kind::Error),
            4 => Some(Kind::Signal),
            _ => None,
        }
    }
}

/// Why a message could not be written or read.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum MessageError {
    /// Longer than [`MAX_MESSAGE`]: how many bytes.
    #[error("a message of {0} bytes, over the {MAX_MESSAGE} that are held")]
    TooLong(usize),
    /// What breaks the specification, or a bound of this client.
    #[error("a malformed message: {0}")]
    Malformed(String),
    /// Its body holds other types than those asked.
    #[error("a body of signature {held:?}, not {asked:?}")]
    OtherSignature {
        /// The signature of the body.
        held: String,
        /// The signature of the types asked.
        asked: String,
    },
    /// A kind that the specification may add later: its code. A connection leaves such a message out, as it asks.
    #[error("a message of unknown kind {0}")]
    UnknownKind(u8),
}

impl MessageError {
    pub(crate) fn malformed(why: impl fmt::Display) -> MessageError {
        MessageError::Malformed(why.to_string())
    }

    /// `value`, given as `field`, is no valid `kind`. It is told by its length alone past [`MAX_NAME`], since a program
    /// may give one of megabytes.
    pub(crate) fn invalid(field: &str, value: &str, kind: &str, why: &str) -> MessageError {
        let shown = if value.len() <= MAX_NAME {
            format!("{value:?}")
        } else {
            format!("of {} bytes", value.len())
        };
        MessageError::malformed(format_args!("{field} {shown} is not a valid {kind}: {why}"))
    }
}

const LONG_HEADER: &str = "a header longer than 64 KiB";

/// What a message's first [`FRAME_PREFIX`] bytes say of the others.
pub(crate) struct Frame {
    order: Order,
    /// Where the body starts, after the header and its padding.
    body_start: usize,
    pub(crate) length: usize,
}

impl Frame {
    /// None while `prefix` is shorter than [`FRAME_PREFIX`]. What is refused here leaves the stream impossible to
    /// follow.
    pub(crate) fn read(prefix: &[u8]) -> Result<Option<Frame>, MessageError> {
        let Some(fixed) = prefix.get(..FRAME_PREFIX) else {
            return Ok(None);
        };
        let order = Order::of(fixed[0]).ok_or_else(|| {
            MessageError::malformed(format_args!("a byte order of {:#04x}", fixed[0]))
        })?;
        let read = |at: usize| {
            let word = [fixed[at], fixed[at + 1], fixed[at + 2], fixed[at + 3]];
            u64::from(match order {
                Order::Little => u32::from_le_bytes(word),
                Order::Big => u32::from_be_bytes(word),
            })
        };
        let (body, fields) = (read(4), read(12));
        let body_start = (FRAME_PREFIX as u64 + fields).next_multiple_of(8);
        let whole = |length| usize::try_from(length).unwrap_or(usize::MAX);
        let (body_start, length) = (whole(body_start), whole(body_start + body));
        if length > LONGEST {
            return Err(MessageError::TooLong(length));
        }
        Ok(Some(Frame {
            order,
            body_start,
            length,
        }))
    }

    /// How many bytes are read as its header: none of one that is too long.
    pub(crate) fn header(&self) -> usize {
        if self.body_start <= MAX_HEADER {
            self.body_start
        } else {
            0
        }
    }

    /// How many of the message's first bytes are held to read it: all, or its header alone when it is too long, or less
    /// when its header is.
    pub(crate) fn held(&self) -> usize {
        if self.length <= MAX_MESSAGE {
            self.length
        } else if self.body_start <= MAX_HEADER {
            self.body_start
        } else {
            FRAME_PREFIX
        }
    }
}

/// The arguments of a message to send, encoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    signature: String,
    bytes: Vec<u8>,
    order: Order,
}

impl Default for Body {
    fn default() -> Body {
        Body::empty()
    }
}

impl Body {
    /// No argument.
    pub fn empty() -> Body {
        Body {
            signature: String::new(),
            bytes: Vec::new(),
            order: Order::Little,
        }
    }

    /// `arguments`, a tuple, whose types give the body's signature.
    ///
    /// # Errors
    ///
    /// When they take more than [`MAX_MESSAGE`], when a string holds a zero, which D-Bus cannot carry, when variants
    /// nest deeper than its 64 containers, or when their signature is longer than its 255 bytes.
    pub fn new<T: Arguments + ToBus>(arguments: T) -> Result<Body, MessageError> {
        let signature = signature_of_arguments::<T>();
        let values = match arguments.into_value() {
            Value::Structure(values) => values,
            other => vec![other],
        };
        let bytes = wire::encode_arguments(&signature, values)?;
        if bytes.len() > MAX_MESSAGE {
            return Err(MessageError::TooLong(bytes.len()));
        }
        Ok(Body {
            signature,
            bytes,
            order: Order::Little,
        })
    }

    #[cfg(test)]
    pub(crate) fn raw(signature: &str, bytes: Vec<u8>) -> Body {
        Body {
            signature: signature.to_owned(),
            bytes,
            order: Order::Little,
        }
    }
}

/// A message, to send or received.
///
/// It is made by [`method_call`](Message::method_call), [`method_return`](Message::method_return),
/// [`error`](Message::error) or [`signal`](Message::signal), and its other fields are set by hand.
#[derive(Debug)]
#[non_exhaustive]
pub struct Message {
    /// What it is.
    pub kind: Kind,
    /// Its flags, [`NO_REPLY_EXPECTED`] and those beside it.
    pub flags: u8,
    /// The number that its sender gave it, which a reply names; 0 in a message to send, which the connection numbers.
    pub serial: u32,
    /// The object that is called, or that emits the signal.
    pub path: Option<String>,
    /// The interface of the method or of the signal.
    pub interface: Option<String>,
    /// The method's name, or the signal's.
    pub member: Option<String>,
    /// The error's name.
    pub error_name: Option<String>,
    /// The serial of the call that it answers, in a [`Kind::MethodReturn`] or a [`Kind::Error`] alone: one that comes
    /// in another kind is left out. Alone, it does not prove who answers: the session's bus, as it is most often set,
    /// lets any program send a reply that nobody asked it for. The [`sender`](Message::sender) does.
    pub reply_serial: Option<u32>,
    /// Whom it is for: a bus name.
    pub destination: Option<String>,
    /// Who sent it: the unique name of its connection, `:1.42`, which the bus writes itself in each message, a signal
    /// included, over whatever its sender wrote; [`BUS_NAME`](crate::BUS_NAME) in the bus's own.
    ///
    /// That of another program is never the well-known name that was called, `org.freedesktop.login1`. A program that must be sure of who
    /// answers asks the bus who holds that name, by `GetNameOwner`, then `NameOwnerChanged`, and believes these from
    /// [`BUS_NAME`](crate::BUS_NAME) alone. It then takes a reply from that holder, or an error from the bus, which
    /// answers itself when the call cannot be served.
    pub sender: Option<String>,
    body: Body,
    /// The length of the message, when its body was let go because it was too long.
    too_long: Option<usize>,
    descriptors: Vec<OwnedFd>,
}

impl Message {
    fn new(kind: Kind, body: Body) -> Message {
        Message {
            kind,
            flags: 0,
            serial: 0,
            path: None,
            interface: None,
            member: None,
            error_name: None,
            reply_serial: None,
            destination: None,
            sender: None,
            body,
            too_long: None,
            descriptors: Vec::new(),
        }
    }

    /// A call of `member` of `interface` on the object `path` of `destination`.
    pub fn method_call(
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
        body: Body,
    ) -> Message {
        Message {
            destination: Some(destination.to_owned()),
            path: Some(path.to_owned()),
            interface: Some(interface.to_owned()),
            member: Some(member.to_owned()),
            ..Message::new(Kind::MethodCall, body)
        }
    }

    /// The reply to `call`, with `body`.
    pub fn method_return(call: &Message, body: Body) -> Message {
        Message {
            reply_serial: Some(call.serial),
            destination: call.sender.clone(),
            ..Message::new(Kind::MethodReturn, body)
        }
    }

    /// The error `name` that answers `call`, with `text` for whoever reads it, which is left out when no message can
    /// carry it.
    pub fn error(call: &Message, name: &str, text: &str) -> Message {
        Message {
            reply_serial: Some(call.serial),
            destination: call.sender.clone(),
            error_name: Some(name.to_owned()),
            ..Message::new(Kind::Error, Body::new((text,)).unwrap_or_default())
        }
    }

    /// The signal `member` of `interface`, from the object `path`, for whoever asked the bus for it.
    pub fn signal(path: &str, interface: &str, member: &str, body: Body) -> Message {
        Message {
            path: Some(path.to_owned()),
            interface: Some(interface.to_owned()),
            member: Some(member.to_owned()),
            ..Message::new(Kind::Signal, body)
        }
    }

    /// The signature of its body, `su` for a string and a number, empty without arguments.
    pub fn signature(&self) -> &str {
        &self.body.signature
    }

    /// Whether its sender waits for a reply.
    pub fn expects_reply(&self) -> bool {
        self.kind == Kind::MethodCall && self.flags & NO_REPLY_EXPECTED == 0
    }

    fn is_reply(&self) -> bool {
        matches!(self.kind, Kind::MethodReturn | Kind::Error)
    }

    /// Its arguments, a tuple: `message.body::<(String, u32)>()`.
    ///
    /// # Errors
    ///
    /// When the message was longer than [`MAX_MESSAGE`], when its signature is not that of `T`, or when its bytes are
    /// not what its signature says: only the header was read when the message came. More than 262,144 values are
    /// refused: containers count, and each letter of a variant's signature; bytes (`Vec<u8>`) count for one.
    pub fn body<T: Arguments + FromBus>(&self) -> Result<T, MessageError> {
        if let Some(length) = self.too_long {
            return Err(MessageError::TooLong(length));
        }
        let asked = signature_of_arguments::<T>();
        if self.body.signature != asked {
            return Err(MessageError::OtherSignature {
                held: self.body.signature.clone(),
                asked,
            });
        }
        let values = wire::decode_arguments(
            &self.body.signature,
            &self.body.bytes,
            self.body.order,
            &self.descriptors,
        )?;
        T::from_value(Value::Structure(values))
            .ok_or_else(|| MessageError::malformed("arguments that are not of its signature"))
    }

    /// The file descriptors that came with it, in the order in which a [`Descriptor`](crate::Descriptor) of its body
    /// names them. Those of a message that is dropped are closed.
    pub fn into_descriptors(self) -> Vec<OwnedFd> {
        self.descriptors
    }

    pub(crate) fn give_descriptors(&mut self, descriptors: Vec<OwnedFd>) {
        self.descriptors = descriptors;
    }

    /// An error's name and its text, for a person who reads a log.
    pub fn error_text(&self) -> String {
        let name = self.error_name.as_deref().unwrap_or_default();
        match self.body::<(String,)>() {
            Ok((text,)) => format!("{name}: {text}"),
            Err(_) => name.to_owned(),
        }
    }

    /// The message's bytes, as a connection sends them, with `serial`. For the tests of a program that answers messages
    /// without a bus, with [`Message::decode`].
    ///
    /// # Errors
    ///
    /// When a bus would disconnect whoever sends it, for a name or a path that breaks the rules, or a field missing;
    /// when it is longer than [`MAX_MESSAGE`], or its header than 64 KiB; when it holds file descriptors, which this
    /// client does not send.
    pub fn encode(&self, serial: u32) -> Result<Vec<u8>, MessageError> {
        if serial == 0 {
            return Err(MessageError::malformed("a serial of 0"));
        }
        if self.body.order != Order::Little {
            return Err(MessageError::malformed("a big-endian body is never sent"));
        }
        if !self.descriptors.is_empty() {
            return Err(MessageError::malformed("file descriptors are never sent"));
        }
        if let Some(length) = self.too_long {
            return Err(MessageError::TooLong(length));
        }
        if self.reply_serial.is_some() && !self.is_reply() {
            return Err(MessageError::malformed(
                "a reply serial in a message that is no reply",
            ));
        }
        self.check_header()?;
        let mut fields = Vec::new();
        if let Some(path) = &self.path {
            fields.push((wire::PATH, Field::Path(path)));
        }
        let texts = [
            (wire::INTERFACE, &self.interface),
            (wire::MEMBER, &self.member),
            (wire::ERROR_NAME, &self.error_name),
            (wire::DESTINATION, &self.destination),
            (wire::SENDER, &self.sender),
        ];
        for (code, text) in texts {
            fields.extend(text.as_deref().map(|text| (code, Field::Text(text))));
        }
        if let Some(reply_serial) = self.reply_serial {
            fields.push((wire::REPLY_SERIAL, Field::Number(reply_serial)));
        }
        if !self.body.signature.is_empty() {
            fields.push((wire::SIGNATURE, Field::Signature(&self.body.signature)));
        }
        self.encode_with(serial, &fields)
    }

    /// Its bytes with `fields`, whatever they are.
    pub(crate) fn encode_with(
        &self,
        serial: u32,
        fields: &[(u8, Field<'_>)],
    ) -> Result<Vec<u8>, MessageError> {
        let length = self.body.bytes.len();
        let fixed = Fixed {
            kind: self.kind.code(),
            flags: self.flags,
            version: VERSION,
            body_length: u32::try_from(length).map_err(|_| MessageError::TooLong(length))?,
            serial,
        };
        let mut bytes = wire::encode_header(fixed, fields)?;
        if bytes.len() > MAX_HEADER {
            return Err(MessageError::malformed(LONG_HEADER));
        }
        bytes.resize(bytes.len().next_multiple_of(8), 0);
        bytes.extend_from_slice(&self.body.bytes);
        if bytes.len() > MAX_MESSAGE {
            return Err(MessageError::TooLong(bytes.len()));
        }
        Ok(bytes)
    }

    /// Reads `bytes`, one whole message as a connection sends it, without the file descriptors that it may name. For
    /// the tests of a program that answers messages without a bus, with [`Message::encode`].
    ///
    /// # Errors
    ///
    /// When the bytes are not one message, or one longer than [`MAX_MESSAGE`], or when its header breaks the
    /// specification.
    pub fn decode(bytes: &[u8]) -> Result<Message, MessageError> {
        match Frame::read(bytes)? {
            Some(frame) if frame.length > MAX_MESSAGE => Err(MessageError::TooLong(frame.length)),
            _ => Message::decode_held(bytes).map(|(message, _)| message),
        }
    }

    /// Reads what [`Frame::held`] says to hold of a message, and says how many file descriptors it announces.
    pub(crate) fn decode_held(bytes: &[u8]) -> Result<(Message, u32), MessageError> {
        let Some(frame) = Frame::read(bytes)?.filter(|frame| frame.held() == bytes.len()) else {
            return Err(MessageError::malformed(format_args!(
                "{} bytes that are not one whole message",
                bytes.len()
            )));
        };
        let order = frame.order;
        if frame.body_start > MAX_HEADER {
            return Err(MessageError::malformed(LONG_HEADER));
        }
        let (fixed, fields, header_end) = wire::decode_header(bytes, order)?;
        if fixed.version != VERSION {
            return Err(MessageError::malformed(format_args!(
                "version {} of the protocol",
                fixed.version
            )));
        }
        if fixed.serial == 0 {
            return Err(MessageError::malformed("a serial of 0"));
        }
        let kind = Kind::of(fixed.kind).ok_or(MessageError::UnknownKind(fixed.kind))?;
        let (Some(padding), Some(body)) = (
            bytes.get(header_end..frame.body_start),
            bytes.get(frame.body_start..),
        ) else {
            return Err(MessageError::malformed("a header longer than it says"));
        };
        if padding.iter().any(|&byte| byte != 0) {
            return Err(MessageError::malformed("padding that is not zero"));
        }
        let signature = fields.signature.unwrap_or_default();
        wire::check_signature(&signature)?;
        // Every type takes a byte at least: a body and a signature come together or not at all.
        if signature.is_empty() != (frame.length == frame.body_start) {
            return Err(MessageError::malformed(
                "a body and a signature that do not match",
            ));
        }
        let body = Body {
            signature,
            bytes: body.to_vec(),
            order,
        };
        let mut message = Message {
            flags: fixed.flags,
            serial: fixed.serial,
            path: fields.path,
            interface: fields.interface,
            member: fields.member,
            error_name: fields.error_name,
            reply_serial: fields.reply_serial,
            destination: fields.destination,
            sender: fields.sender,
            too_long: (frame.length > MAX_MESSAGE).then_some(frame.length),
            ..Message::new(kind, body)
        };
        message.check_header()?;
        if !message.is_reply() {
            message.reply_serial = None;
        }
        Ok((message, fields.descriptors.unwrap_or(0)))
    }

    /// Refuses a header that a bus disconnects its sender for (the specification's *Header Fields* and *Valid Names*):
    /// a kind without the fields that it must have, a reply serial of 0, a name or a path that breaks its rules, and
    /// those that the bus keeps for itself.
    fn check_header(&self) -> Result<(), MessageError> {
        if !self.has_required_fields() {
            return Err(MessageError::malformed(format_args!(
                "a {:?} without the fields that it must have",
                self.kind
            )));
        }
        if self.reply_serial == Some(0) {
            return Err(MessageError::malformed("a reply serial of 0"));
        }
        if self.path.as_deref() == Some(LOCAL_PATH) {
            return Err(MessageError::malformed(
                "the path that the bus keeps for itself",
            ));
        }
        if self.interface.as_deref() == Some(LOCAL_INTERFACE) {
            return Err(MessageError::malformed(
                "the interface that the bus keeps for itself",
            ));
        }
        type Check = fn(&str) -> Result<(), &'static str>;
        let named: [(&str, &Option<String>, &str, Check); 6] = [
            ("path", &self.path, "object path", names::check_object_path),
            (
                "destination",
                &self.destination,
                "bus name",
                names::check_bus_name,
            ),
            ("sender", &self.sender, "bus name", names::check_bus_name),
            (
                "interface",
                &self.interface,
                "interface name",
                names::check_interface_name,
            ),
            (
                "member",
                &self.member,
                "member name",
                names::check_member_name,
            ),
            // An error's name has an interface's rules.
            (
                "error name",
                &self.error_name,
                "error name",
                names::check_interface_name,
            ),
        ];
        for (field, value, kind, check) in named {
            if let Some(value) = value {
                check(value).map_err(|why| MessageError::invalid(field, value, kind, why))?;
            }
        }
        Ok(())
    }

    fn has_required_fields(&self) -> bool {
        match self.kind {
            Kind::MethodCall => self.path.is_some() && self.member.is_some(),
            Kind::Signal => {
                self.path.is_some() && self.interface.is_some() && self.member.is_some()
            }
            Kind::Error => self.error_name.is_some() && self.reply_serial.is_some(),
            Kind::MethodReturn => self.reply_serial.is_some(),
        }
    }
}
