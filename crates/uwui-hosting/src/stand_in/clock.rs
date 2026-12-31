//! The stand-in host's clock.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use uwui_types::time::Instant;

/// A clock moved by hand, or the machine's to which what is moved by hand is added. Its clones are one
/// clock: the simulated GPU reads it from the guest's thread.
#[derive(Clone, Debug)]
pub(super) struct Clock {
    /// When the clock was made, for the machine's.
    started: Option<std::time::Instant>,
    by_hand: Arc<AtomicU64>,
}

impl Clock {
    pub(super) fn new(real: bool) -> Self {
        Self {
            started: real.then(std::time::Instant::now),
            by_hand: Arc::default(),
        }
    }

    pub(super) fn is_real(&self) -> bool {
        self.started.is_some()
    }

    pub(super) fn now(&self) -> Instant {
        let real = self
            .started
            .map_or(Duration::ZERO, |started| started.elapsed());
        Instant::from_nanos(self.by_hand.load(Ordering::Acquire)) + real
    }

    /// Moves the clock on.
    pub(super) fn advance(&self, by: Duration) {
        let by = u64::try_from(by.as_nanos()).unwrap_or(u64::MAX);
        self.by_hand.fetch_add(by, Ordering::AcqRel);
    }
}
