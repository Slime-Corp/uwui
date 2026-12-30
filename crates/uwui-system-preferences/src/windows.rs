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
use windows::Win32::System::Com::CoIncrementMTAUsage;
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
    last: SystemPreferences,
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
    /// Starts on what is `known`, which stays where Windows does not answer.
    pub(crate) fn start(known: &SystemPreferences) -> Self {
        let shared = Arc::new(Shared::default());
        lock(&shared.told).last = known.clone();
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
        std::mem::take(&mut told.unread).then(|| told.last.clone())
    }

    #[expect(
        clippy::unused_self,
        reason = "as on the systems where the time counts"
    )]
    pub(crate) fn due(&self) -> Option<Duration> {
        None
    }

    pub(crate) fn set_waker(&mut self, waker: Waker) {
        lock(&self.0.told).waker = Some(waker);
    }
}

impl Shared {
    /// Asks Windows for its settings and their changes.
    fn ask(self: &Arc<Self>) {
        let mut system = lock(&self.system);
        match System::follow(&Arc::downgrade(self)) {
            Ok(followed) => {
                self.tell_read(system.insert(followed));
            }
            Err(error) => {
                tracing::warn!(%error, "Windows does not give its settings: the last values known stay");
            }
        }
    }

    fn changed(&self) {
        let system = lock(&self.system);
        if let Some(system) = &*system {
            self.tell_read(system);
        }
    }

    fn tell_read(&self, system: &System) {
        let last = lock(&self.told).last.clone();
        self.tell(system.read(&last));
    }

    /// Windows tells one change several times: the owner is woken once.
    fn tell(&self, said: SystemPreferences) {
        let mut told = lock(&self.told);
        if told.last == said {
            return;
        }
        told.last = said;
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
        keep_the_apartment()?;
        let settings = UISettings::new()?;
        // High contrast changes the colours too: `AccessibilitySettings` tells its own change to a window of the Windows
        // Runtime alone.
        followed("colours", settings.ColorValuesChanged(&handler(shared)));
        let text = settings.TextScaleFactorChanged(&handler(shared));
        followed("size of text", text);
        let transparency = settings.AdvancedEffectsEnabledChanged(&handler(shared));
        followed("transparency", transparency);
        // Since Windows 10's version 2004.
        let animations = settings.AnimationsEnabledChanged(&handler(shared));
        followed("animations", animations);
        let accessibility = AccessibilitySettings::new()
            .inspect_err(|error| tracing::warn!(%error, "Windows does not say its contrast"))
            .ok();
        Ok(Self {
            settings,
            accessibility,
        })
    }

    /// What Windows says now; what does not read stays as in `last`.
    fn read(&self, last: &SystemPreferences) -> SystemPreferences {
        let settings = &self.settings;
        let mut said = SystemPreferences {
            preferences: last.preferences.clone(),
            ..SystemPreferences::default()
        };
        let preferences = &mut said.preferences;
        if let Some(background) = read("colours", settings.GetColorValue(UIColorType::Background)) {
            preferences.color_scheme = Some(scheme(background));
        }
        if let Some(accessibility) = &self.accessibility
            && let Some(high) = read("contrast", accessibility.HighContrast())
        {
            preferences.contrast = Some(if high {
                Contrast::More
            } else {
                Contrast::Normal
            });
        }
        if let Some(factor) = read("size of text", settings.TextScaleFactor()) {
            #[expect(clippy::cast_possible_truncation, reason = "it goes from 1 to 2.25")]
            let size = TextSize::factor(factor as f32);
            match size {
                Ok(size) => preferences.text_size = Some(size),
                Err(_) => tracing::warn!(factor, "Windows gives a size of text out of bounds"),
            }
        }
        if let Some(full) = read("animations", settings.AnimationsEnabled()) {
            preferences.reduced_motion = Some(!full);
        }
        if let Some(full) = read("transparency", settings.AdvancedEffectsEnabled()) {
            preferences.reduced_transparency = Some(!full);
        }
        said
    }
}

/// Keeps COM's multithreaded apartment, in which the settings live, for as long as the program runs. `windows-core` does so
/// where there is none; where another thread of the program holds one, it would go with that thread.
///
/// It is never let go, even with the last reader: `windows-core` keeps what makes the settings for the next one, and uses it
/// again without a look.
fn keep_the_apartment() -> Result<()> {
    #[expect(unsafe_code, reason = "a call of COM")]
    // SAFETY: the call reads nothing of the program's, and any thread may make it, but while the program or a library loads or
    // ends: a reader calls it from the thread that it starts.
    unsafe { CoIncrementMTAUsage() }.map(drop)
}

/// The setting `what`, where it reads.
fn read<T>(what: &str, setting: Result<T>) -> Option<T> {
    setting
        .inspect_err(|error| tracing::warn!(%error, "Windows' {what} does not read"))
        .ok()
}

/// Says it where the changes of `what` are not told: they are read with the next change of another setting.
fn followed(what: &str, registered: Result<i64>) {
    if let Err(error) = registered {
        tracing::warn!(%error, "Windows does not tell the changes of its {what}");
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
    use std::time::Instant;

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
        let mut platform = Platform::start(&SystemPreferences::default());
        let (sender, woken) = channel();
        platform.set_waker(Waker::from(Arc::new(Woken(Mutex::new(sender)))));
        // Windows may have said it all before there was a waker.
        let said = platform.read().or_else(|| {
            let _ = woken.recv_timeout(Duration::from_secs(20));
            platform.read()
        });
        let said = said.expect("what Windows says").preferences;
        assert!(said.color_scheme.is_some(), "{said:?}");
        assert!(said.contrast.is_some(), "{said:?}");
        assert!(said.text_size.is_some(), "{said:?}");
        assert!(said.reduced_motion.is_some(), "{said:?}");
        assert!(said.reduced_transparency.is_some(), "{said:?}");
        assert_eq!(platform.read(), None, "said once");

        // Windows tells that something changed, and nothing did. The first wait is for the thread that loads, whose wake may
        // come after its word was read.
        platform.0.changed();
        let _ = woken.try_recv();
        platform.0.changed();
        assert_eq!(platform.read(), None);
        assert!(woken.try_recv().is_err(), "woken for nothing");
        let mut others = lock(&platform.0.told).last.clone();
        others.preferences.color_scheme = None;
        platform.0.tell(others.clone());
        assert!(woken.try_recv().is_ok());
        assert_eq!(platform.read(), Some(others));
    }

    #[test]
    fn what_windows_fails_to_give_stays_as_it_was() {
        let mut system = System::follow(&Weak::new()).expect("Windows' settings");
        system.accessibility = None;
        let mut last = SystemPreferences::default();
        last.preferences.contrast = Some(Contrast::More);
        let said = system.read(&last).preferences;
        assert_eq!(said.contrast, Some(Contrast::More));
        assert!(said.color_scheme.is_some(), "{said:?}");
    }

    #[test]
    fn what_the_last_run_knew_is_not_told_again() {
        let said = System::follow(&Weak::new()).expect("Windows' settings");
        let said = said.read(&SystemPreferences::default());
        let mut platform = Platform::start(&said);
        // Windows' word has come once the settings are there.
        let end = Instant::now() + Duration::from_secs(20);
        while lock(&platform.0.system).is_none() {
            assert!(Instant::now() < end, "Windows does not give its settings");
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(platform.read(), None);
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
