//! The file descriptors that came on a connection, until the message that they came with is whole.
//!
//! Linux gives them beside the bytes that they were sent with, not within them, and ends a read there: it never gives in
//! one read those of two sends. A bus sends each message apart, and a message says in its header how many are its own. So
//! a connection, which takes each message as soon as it is whole, gives it the first that wait; those that it leaves, and
//! that came no later than its last byte, are closed, rather than given to a later message.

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
    /// Keeps `descriptor`, which came with one of the bytes that a read gave, the last of which is before the byte `end`.
    pub(crate) fn add(&mut self, end: u64, descriptor: OwnedFd) {
        self.waiting.push_back((end, descriptor));
    }

    /// The descriptors of the message that ends before the byte `end`, which announces `count` of them; none when they
    /// did not all come, or are more than [`MAX_DESCRIPTORS`]: they are closed then. So are those that came before `end`
    /// and that the message does not announce.
    pub(crate) fn take(&mut self, end: u64, count: usize) -> Option<Vec<OwnedFd>> {
        let own = count.min(self.waiting.len());
        let taken: Vec<OwnedFd> = self.waiting.drain(..own).map(|(_, one)| one).collect();
        while self
            .waiting
            .front()
            .is_some_and(|(beside_end, _)| *beside_end <= end)
        {
            self.waiting.pop_front();
        }
        (own == count && count <= MAX_DESCRIPTORS).then_some(taken)
    }

    /// Whether more wait than one message may bring, which only a bus that breaks the protocol sends.
    pub(crate) fn overflows(&self) -> bool {
        self.waiting.len() > MAX_PASSED
    }
}
