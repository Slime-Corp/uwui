//! What every benchmark shares: what a run was asked, and the figures of a series of times.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// One line of the table: what was measured, its value with its unit, and whether `--counters`
/// checks it.
pub struct Row {
    pub what: String,
    pub value: String,
    pub check: Check,
}

/// What `--counters` checks of a row (`docs/adr/0186-counters-and-ratios-in-ci.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Check {
    /// Nothing: a time, or a figure that varies from one machine or run to the next.
    None,
    /// A counter, the same on every machine and at every run, which [`counters::FILE`] records.
    ///
    /// [`counters::FILE`]: crate::counters::FILE
    Count(u64),
    /// A ratio of counts that a target bounds: a cost for each thing that a frame did.
    Ratio { value: f64, at_most: f64 },
}

impl Check {
    /// Whether a ratio passes the bound of its target, which `--counters` fails on.
    pub fn over_target(self) -> bool {
        matches!(self, Self::Ratio { value, at_most } if value > at_most)
    }
}

impl Row {
    pub fn new(what: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            value: value.into(),
            check: Check::None,
        }
    }

    /// A counter, which `--counters` compares with the one that [`counters::FILE`] records.
    ///
    /// [`counters::FILE`]: crate::counters::FILE
    pub fn count(what: impl Into<String>, value: impl TryInto<u64> + Copy + ToString) -> Self {
        let count = value.try_into().unwrap_or(u64::MAX);
        Self {
            what: what.into(),
            value: value.to_string(),
            check: Check::Count(count),
        }
    }

    /// `count` for each of `per`, which `--counters` checks against `at_most`: a counter's cost
    /// for each thing that it counted, the same on every machine, bounded by a target.
    pub fn per(what: impl Into<String>, count: u64, per: u64, at_most: f64) -> Self {
        let value = count as f64 / per.max(1) as f64;
        Self {
            what: what.into(),
            value: format!("{value:.2}, at most {at_most}"),
            check: Check::Ratio { value, at_most },
        }
    }

    /// The median of `times` and their 90th percentile, as two rows about `what`, which say how
    /// many times were taken.
    pub fn times(what: &str, times: &[Duration]) -> [Self; 2] {
        let count = times.len();
        [
            Self::new(
                format!("{what}, median of {count}"),
                ms(percentile(times, 0.5)),
            ),
            Self::new(
                format!("{what}, 90th percentile of {count}"),
                ms(percentile(times, 0.9)),
            ),
        ]
    }
}

/// How many times each figure of the interface is taken.
pub const RUNS: usize = 15;

/// What the benchmarks of one run share.
pub struct Context {
    /// Whether the run checks or writes counters, which repeats each series once
    /// ([`Context::runs`]).
    counting: bool,
}

impl Context {
    pub fn new(counting: bool) -> Self {
        Self { counting }
    }

    /// How many times a series of `runs` times is timed: once in a run of `--counters`, which
    /// times nothing, so that a debug build runs the scenarios in seconds.
    pub fn runs(&self, runs: usize) -> usize {
        if self.counting { 1 } else { runs }
    }

    /// The machine the figures come from: its logical CPUs, its system and the build.
    pub fn machine() -> String {
        let cpus = std::thread::available_parallelism().map_or(0, usize::from);
        let build = if cfg!(debug_assertions) {
            "a debug build, whose figures are not comparable"
        } else {
            "a release build"
        };
        format!(
            "{cpus} logical CPUs, {} on {}, {build}.",
            std::env::consts::OS,
            std::env::consts::ARCH,
        )
    }

    /// The workspace's directory.
    pub fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the benchmarks' crate is in the workspace")
            .to_path_buf()
    }
}

/// The time at `share` of the way through `times` sorted: 0.5 for the median, 0.9 for the 90th
/// percentile, the nearest of them taken.
pub fn percentile(times: &[Duration], share: f64) -> Duration {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    let index = ((sorted.len() - 1) as f64 * share).round() as usize;
    sorted[index]
}

/// `duration` in milliseconds, to a hundredth, or in microseconds below a millisecond.
pub fn ms(duration: Duration) -> String {
    let milliseconds = duration.as_secs_f64() * 1000.0;
    if milliseconds < 1.0 {
        format!("{:.1} µs", milliseconds * 1000.0)
    } else {
        format!("{milliseconds:.2} ms")
    }
}

/// What `run` gives, and how long it took.
pub fn timed<T>(run: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let value = run();
    (value, start.elapsed())
}

/// The times of `runs` runs of `run`, after two that are not timed.
pub fn times<T>(runs: usize, mut run: impl FnMut() -> T) -> Vec<Duration> {
    black_box(run());
    black_box(run());
    (0..runs).map(|_| timed(|| black_box(run())).1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ratio_over_its_target_fails_and_none_else_does() {
        assert!(!Row::per("under", 10, 10, 1.5).check.over_target());
        assert!(!Row::per("at the bound", 15, 10, 1.5).check.over_target());
        assert!(Row::per("doubled", 20, 10, 1.5).check.over_target());
        assert!(!Row::count("a counter", 2_u64).check.over_target());
        assert!(!Row::new("a time", "1 ms").check.over_target());
    }
}
