use std::fmt;

/// Bytes that come and go in order: what the server sent and nobody read, or what waits to be sent.
#[derive(Default)]
pub(super) struct Queue {
    bytes: Vec<u8>,
    /// Where those that did not go yet begin.
    start: usize,
}

// The bytes hold the proof of who connects, and what a person copied: they are not shown.
impl fmt::Debug for Queue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.held().len())
    }
}

/// The room that an empty queue keeps, so that small messages take no memory each time.
const KEPT: usize = 64 * 1024;

impl Queue {
    /// What did not go yet.
    pub(super) fn held(&self) -> &[u8] {
        &self.bytes[self.start..]
    }

    pub(super) fn add(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// Lets `write` add at the end, unless it fails, or more than `most` bytes would be held: it then holds what
    /// it did. The room that was taken for more is given back.
    pub(super) fn write<E>(
        &mut self,
        most: usize,
        write: impl FnOnce(&mut Vec<u8>) -> Result<(), E>,
    ) -> Result<(), NotAdded<E>> {
        let before = self.bytes.len();
        let written = write(&mut self.bytes);
        let added = self.bytes.len() - before;
        let why = match written {
            Err(why) => NotAdded::Failed(why),
            Ok(()) if self.held().len() <= most => return Ok(()),
            Ok(()) if added > most => NotAdded::TooLong,
            Ok(()) => NotAdded::Full,
        };
        self.bytes.truncate(before);
        self.bytes.shrink_to(KEPT);
        Err(why)
    }

    /// The first `count` bytes go, or all of them where there are fewer.
    pub(super) fn pass(&mut self, count: usize) {
        self.start = self.start.saturating_add(count).min(self.bytes.len());
        // Those that are left are moved once at least as many went: each byte is moved once on average.
        let is_worth_moving = self.start >= KEPT && self.start >= self.bytes.len() / 2;
        if self.start == self.bytes.len() || is_worth_moving {
            self.bytes.drain(..self.start);
            self.start = 0;
            self.bytes.shrink_to(KEPT);
        }
    }
}

/// Why nothing was added to a [`Queue`].
#[derive(Debug, PartialEq, Eq)]
pub(super) enum NotAdded<E> {
    Failed(E),
    /// Longer than all that the queue may hold.
    TooLong,
    /// There will be room once some of it goes.
    Full,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_go_in_the_order_they_came() {
        let mut queue = Queue::default();
        let (mut next, mut expected) = (0_u32, 0_u32);
        for round in 0..2000_usize {
            for _ in 0..round % 97 * 8 {
                queue.add(&next.to_ne_bytes());
                next += 1;
            }
            let count = (round * 31 % 400).min(queue.held().len() / 4);
            for value in queue.held()[..count * 4].chunks(4) {
                assert_eq!(value, expected.to_ne_bytes());
                expected += 1;
            }
            queue.pass(count * 4);
            assert_eq!(queue.held().len(), (next - expected) as usize * 4);
            assert!(queue.bytes.len() <= queue.held().len() * 2 + KEPT);
        }
    }

    #[test]
    fn an_empty_queue_gives_its_memory_back() {
        let mut queue = Queue::default();
        queue.add(&vec![0; KEPT * 20]);
        queue.pass(KEPT * 20 - 1);
        assert_eq!(queue.held().len(), 1);
        queue.pass(usize::MAX);
        assert_eq!(queue.held(), []);
        assert!(queue.bytes.capacity() <= KEPT);
    }

    #[test]
    fn what_does_not_fit_leaves_what_was_there() {
        let mut queue = Queue::default();
        queue.add(&[1; 6]);
        let mut write = |count: usize| {
            let added = queue.write(10, |to| {
                to.resize(to.len() + count, 2);
                if count == 3 { Err(()) } else { Ok(()) }
            });
            (added, queue.held().len())
        };
        assert_eq!(write(11), (Err(NotAdded::TooLong), 6));
        assert_eq!(write(5), (Err(NotAdded::Full), 6));
        assert_eq!(write(3), (Err(NotAdded::Failed(())), 6));
        assert_eq!(write(4), (Ok(()), 10));
    }

    #[test]
    fn what_was_not_added_takes_no_memory() {
        for (most, is_failed) in [(10, false), (usize::MAX, true)] {
            let mut queue = Queue::default();
            let added = queue.write(most, |to| {
                to.resize(KEPT * 20, 0);
                if is_failed {
                    to.clear();
                    Err(())
                } else {
                    Ok(())
                }
            });
            assert!(added.is_err());
            assert!(queue.bytes.capacity() <= KEPT);
        }
    }
}
