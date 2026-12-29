//! How far the answers of a connection are written, and how long a listener dropped waits for the last
//! of them.

use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::sys::Stream;

/// How long a listener dropped waits, for every connection together, while no byte of the answers
/// left is written: little for a person who closes a program whose tool reads no more.
pub(crate) const STILL: Duration = Duration::from_millis(500);
/// How long it waits at most while bytes are written still: a tool on a loaded machine reads a
/// capture slowly.
const AT_MOST: Duration = Duration::from_secs(5);
/// The most bytes that a writer gives the system at once, so that a listener dropped sees an answer
/// advance.
const PIECE: usize = 256 * 1024;

/// The bytes of a connection's answers.
#[derive(Default)]
pub(crate) struct Bytes {
    /// Those left to write.
    pub(crate) unwritten: AtomicU64,
    /// Those that its writer gave the system since it began.
    pub(crate) written: AtomicU64,
}

/// A connection's stream that counts what is written, piece by piece: a write that the system holds
/// up until the tool read it all would tell nothing meanwhile.
pub(crate) struct Advancing<'a> {
    pub(crate) stream: Stream,
    pub(crate) written: &'a AtomicU64,
}

impl Write for Advancing<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.stream.write(&bytes[..bytes.len().min(PIECE)])?;
        self.written.fetch_add(count as u64, Ordering::Relaxed);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// The wait of a listener dropped for the answers left: [`STILL`] after the last byte written, and
/// [`AT_MOST`] in all.
pub(crate) struct Patience {
    end: Instant,
    still: Instant,
    written: u64,
}

impl Patience {
    /// A wait that begins now, for the connections of these `bytes`.
    pub(crate) fn new<'a>(bytes: impl Iterator<Item = &'a Bytes>) -> Self {
        let now = Instant::now();
        Self {
            end: now + AT_MOST,
            still: now + STILL,
            written: written(bytes),
        }
    }

    /// What is left of it now, where the connections are at `bytes`: none once it is over.
    pub(crate) fn left<'a>(&mut self, bytes: impl Iterator<Item = &'a Bytes>) -> Option<Duration> {
        let now = Instant::now();
        let written = written(bytes);
        if written != self.written {
            self.written = written;
            self.still = now + STILL;
        }
        let left = self.still.min(self.end).saturating_duration_since(now);
        (!left.is_zero()).then_some(left)
    }
}

fn written<'a>(bytes: impl Iterator<Item = &'a Bytes>) -> u64 {
    bytes.map(|each| each.written.load(Ordering::Relaxed)).sum()
}
