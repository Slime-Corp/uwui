#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

mod kept;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(target_os = "linux", windows)))]
mod silent;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
use self::windows as platform;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(target_os = "linux", windows)))]
use silent as platform;

use std::path::PathBuf;
use std::time::Duration;

use uwui_types::preferences::Preferences;
use uwui_types::window::WindowButtons;

/// What the system says of a person's preferences. What it does not say is left unsaid.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct SystemPreferences {
    /// Those that an interface reads. A host completes what the person chose in the application with them
    /// ([`Preferences::or`]).
    pub preferences: Preferences,
    /// The buttons of a window's bar, in the desktop's own order. Linux's desktops say it.
    pub window_buttons: Option<WindowButtons>,
}

/// Reads what the system says of a person's preferences, then each change.
///
/// It never waits. It starts on the last values known, those that the run before kept in a file, and gives the system's own
/// once they come. Nothing runs while nothing changes: its owner's loop is turned by the socket that `Reader::watched` gives, on
/// Linux, or by the waker that `Reader::set_waker` takes, on Windows; and by the time that [`Reader::due`] gives, while a bus
/// is too busy to answer.
#[derive(Debug)]
pub struct Reader {
    known: SystemPreferences,
    /// The file that keeps them from one run to the next.
    file: Option<PathBuf>,
    platform: platform::Platform,
}

impl Reader {
    /// Starts on what `file` kept, and asks the system. Without a file, or with one that does not read, nothing is known
    /// until the system answers.
    ///
    /// The file is the reader's own: it is written again, whole, when the system says something else. Several programs may
    /// share one.
    #[must_use]
    pub fn start(file: Option<PathBuf>) -> Self {
        let known = file.as_deref().and_then(kept::read).unwrap_or_default();
        Self {
            platform: platform::Platform::start(&known),
            known,
            file,
        }
    }

    /// What the system says, as far as is known.
    #[must_use]
    pub fn known(&self) -> &SystemPreferences {
        &self.known
    }

    /// Reads what came since the last call: whether what is known changed. Its owner calls it as the socket is ready or the
    /// waker woke it, and as the time due comes; at another time, it finds nothing.
    pub fn read(&mut self) -> bool {
        let Some(said) = self.platform.read() else {
            return false;
        };
        if said == self.known {
            return false;
        }
        tracing::info!(?said, "the system's preferences");
        self.known = said;
        if let Some(file) = &self.file
            && let Err(error) = kept::write(file, &self.known)
        {
            tracing::warn!(%error, file = %file.display(), "the system's preferences are not kept for the next start");
        }
        true
    }

    /// How long from now to the next [`Reader::read`] that nothing else would ask; none most of the time.
    #[must_use]
    pub fn due(&self) -> Option<Duration> {
        self.platform.due()
    }

    /// Gives the reader what wakes its owner's loop, which then calls [`Reader::read`]: Windows tells a change on a thread of
    /// its own. What it told before is there to read, without a wake. A waker that panics at a change ends the program.
    #[cfg(windows)]
    pub fn set_waker(&mut self, waker: std::task::Waker) {
        self.platform.set_waker(waker);
    }

    /// The socket to watch for reading and, where the second says so, for writing; none where there is nothing to watch. It
    /// changes from one [`Reader::read`] to the next.
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn watched(&self) -> Option<(std::os::fd::BorrowedFd<'_>, bool)> {
        self.platform.watched()
    }
}
