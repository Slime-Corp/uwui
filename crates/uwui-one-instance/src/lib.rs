#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]
#![cfg_attr(
    not(any(target_os = "linux", windows)),
    allow(
        dead_code,
        reason = "nothing is given where two starts do not meet yet"
    )
)]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "linux", windows)))]
mod none;
mod start;
#[cfg(windows)]
mod windows;

use std::time::Duration;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(target_os = "linux", windows)))]
use none as platform;
use uwui_system::System;
#[cfg(windows)]
use windows as platform;

pub use start::Start;

/// Whether this start of the program is the one that runs.
#[derive(Debug)]
#[must_use = "a start that was given to the first must end"]
#[allow(
    clippy::exhaustive_enums,
    reason = "a start is the first, or not, or alone: a program must answer each"
)]
pub enum Claim {
    /// It is: the next ones give it what they were given.
    First(Starts),
    /// Another runs and took what this one was given: this one has nothing left to do but end.
    Given,
    /// Nothing tells it, or the one that runs did not take what this one was given: the program chooses, most often to run,
    /// since the person asked for it.
    Alone(Alone),
}

/// Why a start knows no other, or was not taken by the one that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Alone {
    /// The system has nothing by which two starts would meet: on Linux, no bus of the session, or one that does not answer.
    #[error("the system has nothing by which two starts of the program would meet")]
    Unavailable,
    /// The one that runs did not answer in time: it hangs, or takes long to start or to end. It will not take what this one was
    /// given later, once it goes on; one that hangs as it takes it may still open it too.
    #[error("the program runs already and does not answer")]
    Unanswered,
    /// What holds the program's name does not take what this one was given: another program, a version that reads it
    /// otherwise, or one for which too many wait already.
    #[error("what holds the program's name does not take another start")]
    Refused,
    /// The one that runs cannot be given so much: more than 1 MiB, or than 4096 arguments.
    #[error("the program runs already and cannot be given so much")]
    TooLong,
}

/// Asks whether this start of the program that `system` names is the first, and gives the one that runs what this one was given
/// ([`Start`]) if not.
///
/// It is called once, before the program opens a file, a window or a GPU, which a start that only ends never needs. It returns
/// at once for the first. For another, it waits until the first takes what it is given, ten seconds at most. A first that ends
/// meanwhile leaves its place to this one.
///
/// The program goes on with the same `system`, by which the next starts reach it: one on uwui's desktop host gives it to
/// `uwui_desktop::run_on`.
pub fn claim(system: &System) -> Claim {
    platform::claim(system, Start::of_this_program(), Patience::default())
}

/// How long a start waits before the program runs without the others.
#[derive(Clone, Copy, Debug)]
struct Patience {
    /// For what the system says of who runs.
    #[cfg_attr(windows, expect(dead_code, reason = "Windows says it at once"))]
    system: Duration,
    /// For the first to take what it is given, from the beginning: longer than a program takes to start on a slow machine or to
    /// keep its work as it ends, and short enough for a person who sees nothing come.
    first: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            system: Duration::from_secs(2),
            first: Duration::from_secs(10),
        }
    }
}

/// The next starts of the program, which its first one takes.
///
/// It lasts as long as the program does. Dropped, the program is no longer the one that runs: from the loop's next turn, a start is a first.
#[derive(Debug)]
pub struct Starts(platform::Starts);

impl Starts {
    /// The next start of the program, once there is one; none once no more can come, as the system's end of the session.
    ///
    /// That start waits meanwhile. It is told that it was taken once the turn's work is done and the program goes on, as its loop calls
    /// `System::speak`, which uwui's desktop host does by itself: a program that ends before leaves it its place. So a program takes
    /// one as it can answer it, its window there, and answers it at once: work of more than a second would have it run too. One task
    /// at a time awaits it.
    pub async fn next(&mut self) -> Option<Start> {
        std::future::poll_fn(|context| self.0.poll_next(context)).await
    }
}
