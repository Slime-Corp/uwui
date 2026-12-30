//! The file descriptors that came on a connection, until the message that they came with is whole.
//!
//! Linux gives them beside the bytes that they were sent with, not within them, and ends a read there: the last byte
//! that a read gives beside descriptors was sent with them. So they are the message's that holds this byte, since a bus
//! sends each message apart; and a message says in its header how many it brings. Those of a message that is refused, or
//! that did not all come, are closed: none is given to another message.

use std::collections::VecDeque;
use std::os::fd::OwnedFd;

/// The most descriptors that a message may bring: those of one that brings more are closed. logind and the portals
/// send one or two.
pub(crate) const MAX_DESCRIPTORS: usize = 64;

/// The most descriptors that Linux passes at once (its `SCM_MAX_FD`), and so the most that a bus sends with a message.
pub(crate) const MAX_PASSED: usize = 253;

#[derive(Debug, Default)]
pub(crate) struct Arrived {
    /// Each with the end of the bytes that it came beside, counted from the connection's first.
    waiting: VecDeque<(u64, OwnedFd)>,
}

impl Arrived {
    /// Keeps `descriptor`, which came with one of the bytes that a read gave, the last of which is before the byte
    /// `end`.
    pub(crate) fn add(&mut self, end: u64, descriptor: OwnedFd) {
        self.waiting.push_back((end, descriptor));
    }

    /// The descriptors that came with the message that ends before the byte `end`, which announces `count` of them;
    /// none when another number came, or more than [`MAX_DESCRIPTORS`]: they are closed then.
    pub(crate) fn take(&mut self, end: u64, count: usize) -> Option<Vec<OwnedFd>> {
        let own = self.waiting.partition_point(|(beside, _)| *beside <= end);
        let taken: Vec<OwnedFd> = self.waiting.drain(..own).map(|(_, one)| one).collect();
        (own == count && count <= MAX_DESCRIPTORS).then_some(taken)
    }

    /// Whether more wait than one message may bring, which only a bus that breaks the protocol sends.
    pub(crate) fn overflows(&self) -> bool {
        self.waiting.len() > MAX_PASSED
    }
}
