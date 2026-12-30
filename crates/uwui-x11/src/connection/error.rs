use std::fmt;

use crate::wire::{Malformed, Unwritable};

/// How much a connection holds. Each says what happens when it is reached. The bytes held may take up to about twice
/// as much memory, those that went being given back many at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The bytes that the server sent and that no message was made of yet. While there are as many,
    /// [`receive`](super::Connection::receive) refuses more. A longer answer to a question of the caller's is passed
    /// over, and told by [`Message::TooLong`](super::Message::TooLong); any other packet that is longer breaks the
    /// connection. 16 MiB by default.
    pub received: usize,
    /// The bytes that wait to be sent. A request that would make more is refused with [`Unsent::Full`], and one
    /// that is longer than that alone, with [`Unwritable::TooLong`]. The first message, which says who connects, is held
    /// whatever its length, 131,084 bytes at the most. 16 MiB by default.
    pub unsent: usize,
    /// The questions that wait for their answers. One more is refused with [`Unsent::Full`]. 65,536 by default,
    /// of 16 bytes each.
    pub questions: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            received: 16 << 20,
            unsent: 16 << 20,
            questions: 1 << 16,
        }
    }
}

/// What the server sent cannot be: nothing that it sends is understood any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Broken {
    /// A packet that is not the answer to a question of the caller's is longer than [`Limits::received`].
    TooLong,
    /// The number of a message is that of a request that was not made, or goes back.
    OutOfOrder,
    /// An answer came to a request that has none, or that had it.
    NotAsked,
    /// A later message came before the answer to a question.
    Unanswered,
    /// The server says of itself what cannot be.
    Malformed,
}

impl fmt::Display for Broken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::TooLong => "the server sent a message longer than the limit",
            Self::OutOfOrder => "the server sent a message out of order",
            Self::NotAsked => "the server answered what was not asked",
            Self::Unanswered => "the server left a question without an answer",
            Self::Malformed => "the server says of itself what cannot be",
        })
    }
}

impl std::error::Error for Broken {}

impl From<Malformed> for Broken {
    fn from(_: Malformed) -> Self {
        Self::Malformed
    }
}

/// A request that was not made. Nothing of it was kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unsent {
    /// It has no bytes, or is longer than the server takes or than [`Limits::unsent`].
    Unwritable(Unwritable),
    /// A [limit](Limits) is reached: there will be room once bytes are sent, or questions answered.
    Full,
    /// The connection is broken.
    Broken(Broken),
}

impl fmt::Display for Unsent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unwritable(why) => why.fmt(formatter),
            Self::Full => formatter.write_str("too much waits to be sent, or to be answered"),
            Self::Broken(why) => why.fmt(formatter),
        }
    }
}

impl std::error::Error for Unsent {}

impl From<Unwritable> for Unsent {
    fn from(why: Unwritable) -> Self {
        Self::Unwritable(why)
    }
}

/// Bytes that were not taken: as many as [`Limits::received`] wait to be read.
/// [`next_message`](super::Connection::next_message) makes room, called until it gives none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread;

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("too much that the server sent waits to be read")
    }
}

impl std::error::Error for Unread {}

/// Why there is no id to give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoId {
    /// All were given once, and the server is asked which are free again. Its answer is not given as a
    /// message: ask once more each time bytes came, once [`next_message`](super::Connection::next_message) gives none.
    Waiting,
    /// All are in use, or the server does not know how to tell which are free.
    AllUsed,
    /// The server could not be asked.
    Unsent(Unsent),
}

impl fmt::Display for NoId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Waiting => formatter.write_str("the server is asked which ids are free"),
            Self::AllUsed => formatter.write_str("every id of this client is in use"),
            Self::Unsent(why) => why.fmt(formatter),
        }
    }
}

impl std::error::Error for NoId {}
