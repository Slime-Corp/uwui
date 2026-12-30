//! Windows: its settings for programs, by the Windows Runtime's `UISettings` and `AccessibilitySettings`.
//!
//! Loading them takes longer than the start of a program may wait, so a thread does it, then ends. Windows tells each change
//! on a thread of its own pool, which reads every setting again and wakes the owner's loop where one is another.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::Waker;
use std::thread;
use std::time::Duration;

use uwui_types::preferences::{ColorScheme, Contrast, TextSize};
use windows::Foundation::TypedEventHandler;
use windows::UI::Color;
use windows::UI::ViewManagement::{AccessibilitySettings, UIColorType, UISettings};
use windows::core::Result;

use crate::SystemPreferences;

#[derive(Debug)]
pub(crate) struct Platform(Arc<Shared>);

/// What the reader shares with Windows' threads, which hold it weakly: they tell nothing once the reader is gone.
#[derive(Debug, Default)]
struct Shared {
    /// Held while the settings are read and told, so that the last ones told are the latest.
    system: Mutex<Option<System>>,
    told: Mutex<Told>,
}

#[derive(Debug, Default)]
struct Told {
    last: Option<SystemPreferences>,
    /// Whether the reader has yet to read them.
    unread: bool,
    waker: Option<Waker>,
}

/// Windows' own objects, which tell the changes as long as they live.
#[derive(Debug)]
struct System {
    settings: UISettings,
    accessibility: Option<AccessibilitySettings>,
}

impl Platform {
    pub(crate) fn start() -> Self {
        let shared = Arc::new(Shared::default());
        let asked = Arc::clone(&shared);
        let started = thread::Builder::new()
            .name("uwui-system-preferences".to_owned())
            .spawn(move || asked.ask());
        if let Err(error) = started {
            tracing::warn!(%error, "no thread to read the system's preferences");
        }
        Self(shared)
    }

    /// What Windows says, when it says something else since the last call.
    pub(crate) fn read(&mut self) -> Option<SystemPreferences> {
        let mut told = lock(&self.0.told);
        if !std::mem::take(&mut told.unread) {
            return None;
        }
        told.last.clone()
    }

    #[expect(
        clippy::unused_self,
        reason = "as on the systems where the time counts"
    )]
    pub(crate) fn due(&self) -> Option<Duration> {
        None
    }

    pub(crate) fn set_waker(&mut self, waker: Waker) {
        let mut told = lock(&self.0.told);
        if told.unread {
            waker.wake_by_ref();
        }
        told.waker = Some(waker);
    }
}

impl Shared {
    /// Asks Windows for its settings and their changes.
    fn ask(self: &Arc<Self>) {
        let mut system = lock(&self.system);
        match System::follow(&Arc::downgrade(self)) {
            Ok(followed) => {
                self.tell(followed.read());
                *system = Some(followed);
            }
            Err(error) => {
                tracing::debug!(%error, "Windows does not give its settings");
                self.tell(SystemPreferences::default());
            }
        }
    }

    fn changed(&self) {
        let system = lock(&self.system);
        if let Some(system) = &*system {
            self.tell(system.read());
        }
    }

    /// Windows tells one change several times: the owner is woken once.
    fn tell(&self, said: SystemPreferences) {
        let mut told = lock(&self.told);
        if told.last.as_ref() == Some(&said) {
            return;
        }
        told.last = Some(said);
        told.unread = true;
        let waker = told.waker.clone();
        drop(told);
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl System {
    fn follow(shared: &Weak<Shared>) -> Result<Self> {
        let settings = UISettings::new()?;
        // High contrast changes the colours too: `AccessibilitySettings` tells its own change to a window of the Windows
        // Runtime alone.
        settings.ColorValuesChanged(&handler(shared))?;
        settings.TextScaleFactorChanged(&handler(shared))?;
        settings.AdvancedEffectsEnabledChanged(&handler(shared))?;
        // Since Windows 10's version 2004. Before it, a change of the motion is read with the next change of another setting.
        if let Err(error) = settings.AnimationsEnabledChanged(&handler(shared)) {
            tracing::debug!(%error, "Windows does not tell the changes of its animations");
        }
        let accessibility = AccessibilitySettings::new()
            .inspect_err(|error| tracing::debug!(%error, "Windows does not say its contrast"))
            .ok();
        Ok(Self {
            settings,
            accessibility,
        })
    }

    fn read(&self) -> SystemPreferences {
        let settings = &self.settings;
        let mut said = SystemPreferences::default();
        let preferences = &mut said.preferences;
        preferences.color_scheme = settings
            .GetColorValue(UIColorType::Background)
            .ok()
            .map(scheme);
        preferences.contrast = self
            .accessibility
            .as_ref()
            .and_then(|accessibility| accessibility.HighContrast().ok())
            .map(|high| {
                if high {
                    Contrast::More
                } else {
                    Contrast::Normal
                }
            });
        #[expect(clippy::cast_possible_truncation, reason = "it goes from 1 to 2.25")]
        let factor = settings.TextScaleFactor().ok().map(|factor| factor as f32);
        preferences.text_size = factor.and_then(|factor| TextSize::factor(factor).ok());
        preferences.reduced_motion = settings.AnimationsEnabled().ok().map(|full| !full);
        preferences.reduced_transparency = settings.AdvancedEffectsEnabled().ok().map(|full| !full);
        said
    }
}

type Handler<A> = TypedEventHandler<UISettings, A>;

/// What Windows calls at a change.
fn handler<A: windows::core::RuntimeType + 'static>(shared: &Weak<Shared>) -> Handler<A> {
    let shared = Weak::clone(shared);
    Handler::new(move |_, _| {
        if let Some(shared) = shared.upgrade() {
            shared.changed();
        }
        Ok(())
    })
}

/// Whether a window's `background` is dark, by the weights that Microsoft gives for it: the eye sees green best.
fn scheme(background: Color) -> ColorScheme {
    let [r, g, b] = [background.R, background.G, background.B].map(u32::from);
    if 5 * g + 2 * r + b > 8 * 128 {
        ColorScheme::Light
    } else {
        ColorScheme::Dark
    }
}

/// A thread that panicked holding one leaves values that are whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::task::Wake;

    use super::*;

    struct Woken(Mutex<Sender<()>>);

    impl Wake for Woken {
        fn wake(self: Arc<Self>) {
            let _ = lock(&self.0).send(());
        }
    }

    /// Reads the settings of the person at this machine, and changes none.
    #[test]
    fn windows_says_every_setting_and_wakes_who_reads_them_once() {
        let mut platform = Platform::start();
        let (sender, woken) = channel();
        platform.set_waker(Waker::from(Arc::new(Woken(Mutex::new(sender)))));
        woken
            .recv_timeout(Duration::from_secs(20))
            .expect("a wake for what Windows says");
        let said = platform.read().expect("what Windows says").preferences;
        assert!(said.color_scheme.is_some(), "{said:?}");
        assert!(said.contrast.is_some(), "{said:?}");
        assert!(said.text_size.is_some(), "{said:?}");
        assert!(said.reduced_motion.is_some(), "{said:?}");
        assert!(said.reduced_transparency.is_some(), "{said:?}");
        assert_eq!(platform.read(), None, "said once");

        // Windows tells that something changed, and nothing did.
        platform.0.changed();
        assert_eq!(platform.read(), None);
        assert!(woken.try_recv().is_err(), "woken for nothing");
        let mut others = lock(&platform.0.told).last.clone().expect("said");
        others.preferences.color_scheme = None;
        platform.0.tell(others.clone());
        assert!(woken.try_recv().is_ok());
        assert_eq!(platform.read(), Some(others));
    }

    #[test]
    fn a_background_is_dark_by_what_the_eye_sees_of_it() {
        let color = |r, g, b| Color {
            A: 255,
            R: r,
            G: g,
            B: b,
        };
        assert_eq!(scheme(color(255, 255, 255)), ColorScheme::Light);
        assert_eq!(scheme(color(0, 0, 0)), ColorScheme::Dark);
        // Two of high contrast's: the night sky's, the desert's.
        assert_eq!(scheme(color(0x2d, 0x32, 0x36)), ColorScheme::Dark);
        assert_eq!(scheme(color(0xff, 0xfa, 0xef)), ColorScheme::Light);
        // As bright by their numbers, the green alone seen so.
        assert_eq!(scheme(color(0, 255, 0)), ColorScheme::Light);
        assert_eq!(scheme(color(0, 0, 255)), ColorScheme::Dark);
    }
}
