//! How X11's messages are laid out as bytes, whatever they say.
//!
//! Numbers are in this machine's own order, which a client asks for as it connects. What is read borrows the
//! message; what is written goes at the end of a buffer of the caller's.

mod reader;
mod writer;

use std::fmt;

use crate::protocol::bigreq::EnableReply;

pub use reader::{Read, Reader};
pub use writer::{Order, Question, Request, Write, write_request};
pub(crate) use writer::{fit, pad, whole};

/// A message that does not hold what it says: cut short, or of a length that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a message of X11's that does not hold what it says")
    }
}

impl std::error::Error for Malformed {}

/// A message that X11 has no bytes for. Nothing of it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unwritable {
    /// The value of this name does not fit the message: a number too large, a list too long, or a list that is
    /// not as long as the message's other values say.
    Unfit(&'static str),
    /// The request is longer than the server takes, or than its connection
    /// [may hold](crate::connection::Limits::unsent).
    TooLong,
    /// The server does not have the extension of this name.
    NoExtension(&'static str),
}

impl fmt::Display for Unwritable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unfit(name) => write!(formatter, "`{name}` does not fit its message"),
            Self::TooLong => formatter.write_str(
                "the request is longer than the server takes, or than may wait to be sent",
            ),
            Self::NoExtension(name) => write!(formatter, "the server has no extension {name}"),
        }
    }
}

impl std::error::Error for Unwritable {}

/// An extension of X11 that this crate has messages of.
#[derive(Debug, PartialEq, Eq)]
pub struct Extension {
    /// The name that servers know it by.
    pub name: &'static str,
    /// The version that these messages are of, which a client asks for.
    pub version: (u32, u32),
    /// Its place in [`EXTENSIONS`](crate::protocol::EXTENSIONS).
    pub(crate) place: usize,
}

/// The numbers that a server gave to an extension, which its answer to
/// [`QueryExtension`](crate::protocol::xproto::QueryExtension) holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbers {
    /// The first byte of its requests.
    pub major_opcode: u8,
    /// The number of its first event.
    pub first_event: u8,
    /// The number of its first error.
    pub first_error: u8,
}

/// What a server told of itself, which the bytes of a message depend on.
#[derive(Clone, Debug)]
pub struct Server {
    extensions: [Option<Numbers>; crate::protocol::EXTENSIONS.len()],
    longest_request: u32,
}

/// The longest request that the usual length says, in units of 4 bytes.
const USUAL: u32 = 0xffff;

/// A server without extensions, that takes requests of the usual length.
impl Default for Server {
    fn default() -> Self {
        Self {
            extensions: Default::default(),
            longest_request: USUAL,
        }
    }
}

impl Server {
    /// Keeps the numbers that the server gave to `extension`, or that it does not have it.
    ///
    /// # Errors
    ///
    /// Where they are among those of the core protocol: its requests would be taken for others. The extension
    /// is then one that the server does not have.
    pub fn set_extension(
        &mut self,
        extension: &Extension,
        numbers: Option<Numbers>,
    ) -> Result<(), Malformed> {
        // From the protocol's specification. An extension without events or errors has 0.
        let is_free = |numbers: &Numbers| {
            numbers.major_opcode >= 128
                && matches!(numbers.first_event, 0 | 64..=127)
                && matches!(numbers.first_error, 0 | 128..)
        };
        let kept = numbers.filter(is_free);
        self.extensions[extension.place] = kept;
        if kept == numbers {
            Ok(())
        } else {
            Err(Malformed)
        }
    }

    /// The numbers of `extension`. None where the server does not have it, or was not asked.
    #[must_use]
    pub fn extension(&self, extension: &Extension) -> Option<Numbers> {
        self.extensions[extension.place]
    }

    /// Keeps the longest request that the server takes, in units of 4 bytes, as its
    /// [`Setup`](crate::protocol::xproto::Setup) says.
    pub fn set_longest_request(&mut self, units: u16) {
        self.longest_request = units.into();
    }

    /// Keeps the longest request that the server takes now that it was asked to take longer ones, by
    /// [`Enable`](crate::protocol::bigreq::Enable).
    ///
    /// Only its answer allows them: a server that was not asked reads what a longer request holds as requests of
    /// their own.
    pub fn take_longer_requests(&mut self, answer: &EnableReply) {
        self.longest_request = answer.maximum_request_length;
    }

    /// The longest request that the server takes, in bytes.
    #[must_use]
    pub fn longest_request(&self) -> usize {
        usize::try_from(u64::from(self.longest_request) * 4).unwrap_or(usize::MAX)
    }

    /// The number that `code`, an event's, has among those of `extension`.
    pub(crate) fn event_of(&self, extension: &Extension, code: u8) -> Option<u8> {
        match self.extension(extension)?.first_event {
            0 => None,
            first => code.checked_sub(first),
        }
    }
}

/// What the lengths of a message's lists are worked out with. None: no length that can be.
pub(crate) mod length {
    pub(crate) fn multiply(left: Option<u64>, right: Option<u64>) -> Option<u64> {
        left?.checked_mul(right?)
    }

    pub(crate) fn divide(left: Option<u64>, right: Option<u64>) -> Option<u64> {
        left?.checked_div(right?)
    }
}

/// A number whose bits each mean something: they are put together with `|`.
macro_rules! bits {
    ($name:ident) => {
        impl $name {
            /// Whether every bit of `other` is there.
            #[must_use]
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
        }

        impl std::ops::BitOr for $name {
            type Output = Self;

            fn bitor(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        }
    };
}

pub(crate) use bits;
