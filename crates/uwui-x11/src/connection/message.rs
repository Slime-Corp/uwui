use std::fmt;
use std::marker::PhantomData;

use crate::protocol::Event;
use crate::wire::{Malformed, Question, Read, Reader};

/// The number of a request: the first of a connection is 1, and each is one more than the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestNumber(pub(super) u64);

impl RequestNumber {
    /// The number itself, of which a server says the last 16 bits.
    #[must_use]
    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for RequestNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A question that was asked, by which its answer is known and read. It is of its connection alone: nothing tells
/// it from another connection's of the same number.
pub struct Asked<Q> {
    number: RequestNumber,
    question: PhantomData<fn() -> Q>,
}

impl<Q> Asked<Q> {
    pub(super) fn new(number: RequestNumber) -> Self {
        Self {
            number,
            question: PhantomData,
        }
    }

    /// The question's number, which its answer has, or its error.
    #[must_use]
    pub fn number(&self) -> RequestNumber {
        self.number
    }
}

// Derived, they would ask as much of the question.
impl<Q> Clone for Asked<Q> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Q> Copy for Asked<Q> {}

impl<Q> fmt::Debug for Asked<Q> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Asked")
            .field(&self.number.0)
            .finish()
    }
}

/// What the server sent, in the order in which it sent it.
#[derive(Clone, Copy, Debug)]
#[allow(
    clippy::exhaustive_enums,
    reason = "a caller must say what it does of each"
)]
pub enum Message<'c> {
    /// The answer to a question.
    Answer(Answer<'c>),
    /// A request that failed. The answer to one that is a question does not come.
    Failure(Failure),
    /// The answer to this question is longer than [`Limits::received`](super::Limits::received): it is passed over as it
    /// comes, and the connection goes on.
    ///
    /// Another client chooses how long its property is. One that is asked in pieces, by the `long_offset` and the
    /// `long_length` of [`GetProperty`](crate::protocol::xproto::GetProperty), always comes: 32 bytes, then 4 for each
    /// unit of `long_length`.
    TooLong(RequestNumber),
    /// Something happened, or another client says so.
    Happened(Happened),
}

/// The answer to a question.
#[derive(Clone, Copy)]
pub struct Answer<'c> {
    pub(super) request: RequestNumber,
    pub(super) packet: &'c [u8],
}

impl<'c> Answer<'c> {
    /// The number of the question.
    #[must_use]
    pub fn request(&self) -> RequestNumber {
        self.request
    }

    /// What it says, where it is `asked`'s answer.
    ///
    /// # Errors
    ///
    /// Where the answer does not hold what it says. The connection goes on: the next message is read as usual.
    #[must_use]
    pub fn to<Q: Question>(&self, asked: Asked<Q>) -> Option<Result<Q::Reply<'c>, Malformed>> {
        (self.request == asked.number).then(|| Read::read(&mut Reader::new(self.packet)))
    }
}

// Its bytes may be many, or what a person copied: they are not shown.
impl fmt::Debug for Answer<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Answer")
            .field("request", &self.request)
            .field("length", &self.packet.len())
            .finish()
    }
}

/// A request that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Failure {
    /// The request's number.
    pub request: RequestNumber,
    /// What went wrong: a number of [`xproto::error`](crate::protocol::xproto::error), or, from an extension's
    /// [`first_error`](crate::wire::Numbers::first_error) on, one of the extension's own.
    pub code: u8,
    /// The value at fault, or the id, where the error is of one.
    pub value: u32,
    /// The first byte of the request.
    pub major_opcode: u8,
    /// The request's number within its extension.
    pub minor_opcode: u16,
}

impl Failure {
    pub(super) fn read(request: RequestNumber, packet: &[u8]) -> Result<Self, Malformed> {
        let reader = &mut Reader::new(packet);
        reader.take(1)?;
        let code = Read::read(reader)?;
        reader.take(2)?;
        Ok(Self {
            request,
            code,
            value: Read::read(reader)?,
            minor_opcode: Read::read(reader)?,
            major_opcode: Read::read(reader)?,
        })
    }
}

/// An event, and what its packet says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Happened {
    /// What happened.
    pub event: Event,
    /// Whether another client made it up, by [`SendEvent`](crate::protocol::xproto::SendEvent): the server did not
    /// check what it says.
    pub is_from_a_client: bool,
    /// The last request that the server had read by then: what asked for this event, if it was a request, is no
    /// later. A `KeymapNotify` does not say it: it has that of the message before it.
    pub request: RequestNumber,
}
