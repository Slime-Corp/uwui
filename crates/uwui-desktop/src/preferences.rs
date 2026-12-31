//! The person's preferences: those that they chose in the application ([`Windows::set_preferences`]), completed by what
//! the system says (`uwui-system-preferences`), given to the interface; and the desktop's own order of the buttons of a
//! window's bar.
//!
//! The first frame waits for nothing: it is drawn in the last values known, kept beside the application's crash
//! directory, unless the system answered while the window opened.

use std::time::Duration;

use uwui::preferences::Preferences;
use uwui::tree::Ui;
use uwui::window::WindowButtons;
use uwui_system_preferences::{Reader, SystemPreferences};
use uwui_windowing::Happened;

use crate::app::Windows;
use crate::crash;

/// The file that keeps what the system last said, in the application's directory of the user's state.
const KEPT: &str = "system-preferences";

#[derive(Default)]
pub(crate) struct Followed {
    /// None for a program that a test runs, for which no system speaks.
    reader: Option<Reader>,
    /// What the interface was last given.
    given: Preferences,
    /// Whether the system said something since.
    changed: bool,
}

impl Followed {
    /// Starts on what the application `app_id` last knew of the system's preferences, and asks the system, without waiting.
    pub(crate) fn start(app_id: &str) -> Self {
        let file = crash::application_directory(app_id).map(|directory| directory.join(KEPT));
        Self::by(Reader::start(file))
    }

    fn by(reader: Reader) -> Self {
        Self {
            reader: Some(reader),
            // What the last run knew.
            changed: true,
            ..Self::default()
        }
    }

    /// Reads what the system said, if it did.
    pub(crate) fn read(&mut self) {
        self.changed |= self.reader.as_mut().is_some_and(Reader::read);
    }

    /// Reads what the system said, where what `happened` or the time tells that it may have.
    pub(crate) fn turn(&mut self, happened: &Happened) {
        #[cfg(target_os = "linux")]
        let ready = happened.watched[crate::system::PREFERENCES];
        #[cfg(not(target_os = "linux"))]
        let ready = happened.woken;
        if ready || self.due() == Some(Duration::ZERO) {
            self.read();
        }
    }

    /// Gives `ui` the preferences, where the application, in `windows`, or the system changed one: whether they are
    /// others than it last gave.
    pub(crate) fn tell(&mut self, ui: &mut Ui, windows: &mut Windows) -> bool {
        // Both are taken.
        if !(std::mem::take(&mut self.changed) | windows.take_preferences_chosen()) {
            return false;
        }
        if *ui.preferences() != self.given {
            tracing::warn!(
                "the preferences that the application gave its interface itself are lost: \
                 `Windows::set_preferences` keeps them before the system's"
            );
        }
        let chosen = windows.preferences().clone();
        let given = match self.known() {
            Some(known) => chosen.or(&known.preferences),
            None => chosen,
        };
        if *ui.preferences() != given {
            ui.set_preferences(given.clone());
        }
        let others = given != self.given;
        self.given = given;
        others
    }

    fn known(&self) -> Option<&SystemPreferences> {
        self.reader.as_ref().map(Reader::known)
    }

    /// The buttons of the bar that uwui draws, as the desktop places them.
    pub(crate) fn window_buttons(&self) -> WindowButtons {
        self.known()
            .and_then(|known| known.window_buttons.clone())
            .unwrap_or_default()
    }

    /// How long from now to the next turn that the reader needs and nothing else asks.
    pub(crate) fn due(&self) -> Option<Duration> {
        self.reader.as_ref().and_then(Reader::due)
    }

    /// What wakes the loop as the system tells a change, on a thread of its own.
    #[cfg(windows)]
    pub(crate) fn set_waker(&mut self, waker: std::task::Waker) {
        if let Some(reader) = &mut self.reader {
            reader.set_waker(waker);
        }
    }

    /// The socket to watch while the loop waits.
    #[cfg(target_os = "linux")]
    pub(crate) fn watched(&self) -> Option<uwui_windowing::Watched<'_>> {
        self.reader.as_ref().and_then(Reader::watched)
    }
}

#[cfg(test)]
mod tests {
    use uwui::preferences::ColorScheme;
    use uwui::text::Fonts;

    use super::*;
    use crate::app::WindowSettings;

    /// Each setting that the person chose in the application comes before the others', which it leaves as they are; and what
    /// they choose reaches the interface once.
    #[test]
    fn what_the_person_chose_comes_first_and_is_told_once() {
        let mut ui = Ui::new(Fonts::new());
        let mut windows = Windows::new(WindowSettings::new("a window", "org.example.Test"));
        let mut followed = Followed::default();
        followed.tell(&mut ui, &mut windows);
        assert_eq!(ui.preferences(), &Preferences::default());
        let dark = Preferences::default().color_scheme(ColorScheme::Dark);
        windows.set_preferences(dark.clone());
        assert!(followed.tell(&mut ui, &mut windows));
        assert_eq!(ui.preferences(), &dark);
        // Set behind the host's back, they stay until something changes.
        let light = Preferences::default().color_scheme(ColorScheme::Light);
        ui.set_preferences(light.clone());
        followed.tell(&mut ui, &mut windows);
        assert_eq!(ui.preferences(), &light);
        followed.changed = true;
        // A step asked for each time would never end, for an application that sets its own at each.
        assert!(!followed.tell(&mut ui, &mut windows));
        assert_eq!(ui.preferences(), &dark);
    }
}
