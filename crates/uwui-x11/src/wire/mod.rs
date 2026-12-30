//! How X11's messages are laid out as bytes, whatever they say.
//!
//! Numbers are in this machine's own order, which a client asks for as it connects. What is read borrows the
//! message; what is written goes at the end of a buffer of the caller's.

mod reader;
mod writer;

use std::fmt;

pub use reader::{Read, Reader};
pub use writer::{Question, Request, Write, write_request};
pub(crate) use writer::{fit, pad};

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
    /// The server does not have the extension of this name.
    NoExtension(&'static str),
}

impl fmt::Display for Unwritable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unfit(name) => write!(formatter, "`{name}` does not fit its message"),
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

/// The extensions that a server has, with their numbers.
#[derive(Clone, Debug, Default)]
pub struct Extensions {
    known: [Option<Numbers>; crate::protocol::EXTENSIONS.len()],
}

impl Extensions {
    /// Keeps the numbers that the server gave to `extension`, or that it does not have it.
    pub fn set(&mut self, extension: &Extension, numbers: Option<Numbers>) {
        self.known[extension.place] = numbers;
    }

    /// The numbers of `extension`. None where the server does not have it, or was not asked.
    #[must_use]
    pub fn get(&self, extension: &Extension) -> Option<Numbers> {
        self.known[extension.place]
    }

    /// The number that `code`, an event's, has among those of `extension`.
    pub(crate) fn event_of(&self, extension: &Extension, code: u8) -> Option<u8> {
        // Those below are the core protocol's, whatever a server says.
        const FIRST: u8 = 64;
        let first = self.get(extension)?.first_event;
        (first >= FIRST).then(|| code.checked_sub(first))?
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
