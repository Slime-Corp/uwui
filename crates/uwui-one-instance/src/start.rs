//! What a start of the program was given.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "linux", windows))]
use std::time::Duration;

use uwui_system::ActivationToken;

/// The most bytes that one start gives another, its arguments and its folder together.
pub(crate) const LONGEST: usize = 1 << 20;

/// The most arguments, each of which costs more than its bytes once read.
pub(crate) const MOST: usize = 4096;

/// How long before a start stops waiting the first one stops taking it: far above what the rest of the program's step takes, after
/// which the answer goes, and what it takes to come back.
#[cfg(any(target_os = "linux", windows))]
pub(crate) const MARGIN: Duration = Duration::from_secs(1);

/// The most that the starts that wait for the program to take them cost, as [`Start::cost`] counts; one more is refused. A person
/// who opens a thousand files at once stays far below.
#[cfg(any(target_os = "linux", windows))]
pub(crate) const WAITING: usize = 8 << 20;

/// What a start of the program was given: its arguments, and the folder that they are read from.
///
/// Any program of the person's session may send one, as any may start the program with the arguments that it wants: what it
/// holds is data, to read as carefully as the program's own arguments.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Start {
    pub(crate) arguments: Vec<OsString>,
    pub(crate) folder: Option<PathBuf>,
    pub(crate) token: ActivationToken,
}

impl Start {
    /// That of this process.
    pub(crate) fn of_this_program() -> Self {
        Self {
            arguments: std::env::args_os().skip(1).collect(),
            folder: std::env::current_dir().ok(),
            token: token(),
        }
    }

    /// Its arguments, without the program's name. A desktop that opens files with the program by itself gives their addresses,
    /// `file:///home/a/notes.txt`, as it would in the arguments of a new start.
    #[must_use]
    pub fn arguments(&self) -> &[OsString] {
        &self.arguments
    }

    /// The folder that it was started from, from which the relative paths among its arguments lead; none where it does not say.
    #[must_use]
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// What lets a window of the program come to the front for it: the host's `bring_to_front_with` takes it.
    #[must_use]
    pub fn token(&self) -> &ActivationToken {
        &self.token
    }

    /// The most bytes that it holds once read, about.
    #[cfg(any(target_os = "linux", windows))]
    pub(crate) fn cost(&self) -> usize {
        const ARGUMENT: usize = 64;
        // With the call to answer.
        const START: usize = 512;
        let token = self.token.text().map_or(0, str::len);
        self.length() + token + self.arguments.len() * ARGUMENT + START
    }

    fn length(&self) -> usize {
        let folder = self
            .folder
            .as_deref()
            .map_or(0, |folder| folder.as_os_str().len());
        let arguments: usize = self.arguments.iter().map(|each| OsStr::len(each)).sum();
        arguments + folder
    }

    /// Whether it is within what one start may give another.
    pub(crate) fn is_bounded(&self) -> bool {
        self.arguments.len() <= MOST && self.length() <= LONGEST
    }
}

impl fmt::Debug for Start {
    /// Not what it holds: a link may hold a secret, and a path is the person's.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Start")
            .field("arguments", &self.arguments.len())
            .field("token", &self.token)
            .finish_non_exhaustive()
    }
}

/// What the launcher gave this start to come to the front with.
#[cfg(target_os = "linux")]
fn token() -> ActivationToken {
    // Wayland's, then X11's.
    ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(ActivationToken::new)
        .find(|token| token.text().is_some())
        .unwrap_or_default()
}

/// Windows gives none: the start lends its right to the first.
#[cfg(not(target_os = "linux"))]
fn token() -> ActivationToken {
    ActivationToken::none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_start_holds_is_bounded_and_not_shown() {
        let start = |arguments: Vec<OsString>, folder: usize| Start {
            arguments,
            folder: Some("f".repeat(folder).into()),
            token: ActivationToken::new("token"),
        };
        assert!(start(vec!["a".repeat(LONGEST - 1).into()], 1).is_bounded());
        assert!(!start(vec!["a".repeat(LONGEST - 1).into()], 2).is_bounded());
        assert!(start(vec![OsString::new(); MOST], 0).is_bounded());
        assert!(!start(vec![OsString::new(); MOST + 1], 0).is_bounded());
        #[cfg(any(target_os = "linux", windows))]
        {
            let one = std::mem::size_of::<OsString>();
            assert!(start(vec![OsString::new(); MOST], 0).cost() > MOST * one);
            let mut long = start(Vec::new(), 0);
            long.token = ActivationToken::new("t".repeat(1024));
            assert!(long.cost() > 1024 + std::mem::size_of::<Start>());
        }
        let shown = format!("{:?}", start(vec!["secret".into()], 1));
        assert_eq!(
            shown,
            "Start { arguments: 1, token: ActivationToken(..), .. }"
        );
    }
}
