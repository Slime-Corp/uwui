//! The person's settings of Windows, changed while the `application` example runs: each reaches its screen at once, by
//! nothing but Windows' own word of it.
//!
//! They are changed as the person does: high contrast by the call that its shortcut makes; motion and the size of text in
//! Windows' Settings, driven through UI Automation, since no documented call makes Windows tell the programs of theirs;
//! light or dark and transparency by the registry's values that Settings writes, then the message that it sends.

use std::process::Command;

use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, HWND_NOTOPMOST, SPI_GETHIGHCONTRAST, SPI_SETHIGHCONTRAST, SPIF_SENDCHANGE,
    SWP_NOMOVE, WM_SETTINGCHANGE,
};

use super::screen_readers::{Client, Element};
use super::*;

/// How long Settings may take to open on the runner, or to show a page.
const OPENS: Duration = Duration::from_secs(60);

/// Writes `value` under the person's `key` of the registry: whether it did.
fn write(key: &str, name: &str, value: u32) -> bool {
    let key = format!(r"HKCU\Software\Microsoft\{key}");
    let value = value.to_string();
    Command::new("reg")
        .args(["add", &key, "/v", name, "/t", "REG_DWORD"])
        .args(["/d", &value, "/f"])
        .output()
        .is_ok_and(|reg| reg.status.success())
}

/// Turns on the value `name` of the person's theme, or off, and tells the programs, as Settings does: whether it did.
fn set_theme(name: &str, on: bool) -> bool {
    let key = r"Windows\CurrentVersion\Themes\Personalize";
    let written = write(key, name, on.into());
    let what: Vec<u16> = "ImmersiveColorSet\0".encode_utf16().collect();
    let mut answer = 0;
    // SAFETY: a message to every window, whose text lives during the call, which waits a second for each at most.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            what.as_ptr() as LPARAM,
            SMTO_ABORTIFHUNG,
            1000,
            &raw mut answer,
        );
    }
    written
}

/// Turns high contrast on, or off, as its shortcut does: whether it did.
fn set_high_contrast(on: bool) -> bool {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    // SAFETY: a structure of numbers and a pointer, for which zeros are whole.
    let mut contrast: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    contrast.cbSize = size;
    let contrast_at = (&raw mut contrast).cast();
    // SAFETY: a read of the setting into a live structure of the size told, whose text Windows keeps.
    let read = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, contrast_at, 0) };
    if read == 0 {
        return false;
    }
    if on {
        contrast.dwFlags |= HCF_HIGHCONTRASTON;
    } else {
        contrast.dwFlags &= !HCF_HIGHCONTRASTON;
    }
    let contrast_at = (&raw mut contrast).cast();
    // SAFETY: the setting written from the same structure, for the session alone: no profile is written.
    let set =
        unsafe { SystemParametersInfoW(SPI_SETHIGHCONTRAST, size, contrast_at, SPIF_SENDCHANGE) };
    set != 0
}

/// Windows' Settings, closed as it drops; where the test failed, what it may have changed is put back.
struct Settings(Client);

impl Settings {
    /// Shows the page `page`, whose element that Settings calls `id` it gives.
    fn show(&self, page: &str, id: &str) -> Element {
        let opened = Command::new("explorer")
            .arg(format!("ms-settings:{page}"))
            .status();
        assert!(opened.is_ok(), "Settings does not open");
        self.find(id)
    }

    fn find(&self, id: &str) -> Element {
        let class: Vec<u16> = "ApplicationFrameWindow\0".encode_utf16().collect();
        // The next window of this class after `window`, among all programs'.
        let next = |window: HWND| {
            // SAFETY: a search among the top windows, by a name of class that lives during it.
            let next = unsafe {
                FindWindowExW(
                    std::ptr::null_mut(),
                    window,
                    class.as_ptr(),
                    std::ptr::null(),
                )
            };
            (!next.is_null()).then_some(next)
        };
        let mut found = None;
        within(OPENS, || {
            let mut windows = std::iter::successors(next(std::ptr::null_mut()), |&last| next(last));
            found = windows.find_map(|window| self.0.called(window, id));
            found.is_some()
        });
        found.unwrap_or_else(|| panic!("Settings shows no {id}"))
    }
}

impl Drop for Settings {
    fn drop(&mut self) {
        let _ = Command::new("taskkill")
            .args(["/IM", "SystemSettings.exe", "/F"])
            .output();
        if !std::thread::panicking() {
            return;
        }
        // No assertion here: a panic within a panic would end every test. A program reads the size of text there as it starts;
        // the animations are turned on as each example does ([`show_animations`]).
        let back = [
            set_high_contrast(false),
            set_theme("AppsUseLightTheme", true),
            set_theme("EnableTransparency", true),
            write("Accessibility", "TextScaleFactor", 100),
        ];
        println!("preferences: put back {back:?}");
    }
}

/// Puts `window` above the others, where nothing covers it. The runner's own Terminal comes to the front as the window of
/// the test before closes, and the next may open behind it: covered whole, it would be looked at every two seconds, and
/// never rest.
fn raise(window: HWND) {
    // Always on top, then no more, which leaves it above every other: without the foreground, a program may not ask
    // for that at once.
    for place in [HWND_TOPMOST, HWND_NOTOPMOST] {
        let kept = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
        // SAFETY: a window's handle, which Windows checks, and constants: only its place among the others changes.
        let placed = unsafe { SetWindowPos(window, place, 0, 0, 0, 0, kept) };
        assert!(placed != 0, "the window is not raised");
    }
}

/// How many times the example's log tells what Windows says.
fn heard(example: &Example) -> usize {
    let log = example.read_log();
    log.matches("the system's preferences").count()
}

/// Makes `change`, and finds `said` in what the example then says of the preferences, heard and drawn before a question
/// wakes it.
fn follows(example: &mut Example, said: &str, change: impl FnOnce()) {
    let (before, heard_before) = (example.frames(), heard(example));
    change();
    let told = within(Duration::from_secs(10), || heard(example) > heard_before);
    assert!(told, "Windows' word of {said:?} did not wake the example");
    example.drawn_after(before, said);
    let mut line = String::new();
    let came = within(Duration::from_secs(10), || {
        line = example.asked("preferences");
        line.contains(said)
    });
    assert!(came, "the example says {line:?}, not {said:?}");
    println!("preferences: {line}");
}

#[test]
fn the_persons_settings_reach_the_window_as_they_change() {
    if std::env::var_os("UWUI_TEST_SETS_PREFERENCES").is_none_or(|value| value != "1") {
        println!("preferences: not changed, UWUI_TEST_SETS_PREFERENCES is not set");
        return;
    }
    let settings = Settings(Client::new());
    assert!(set_theme("AppsUseLightTheme", true));
    assert!(set_theme("EnableTransparency", true));
    let mut example = Example::start("preferences", &["--commands"]);
    raise(window_of(example.pid()));
    let mut first = String::new();
    let known = within(Duration::from_secs(10), || {
        first = example.asked("preferences");
        !first.contains("unsaid")
    });
    assert!(known, "Windows does not say all: {first:?}");
    println!("preferences: {first}");
    assert!(
        first == "light, normal contrast, text at 100 %, full motion, full transparency",
        "{first:?}"
    );

    let dark = |example: &mut Example, on: bool| {
        let said = if on { "dark, normal" } else { "light, normal" };
        follows(example, said, || {
            assert!(set_theme("AppsUseLightTheme", !on))
        });
    };
    dark(&mut example, true);
    // What Windows runs for the changes that it tells rests too.
    if let Err(woke) = example.at_rest() {
        panic!("a change once followed: {woke}");
    }
    dark(&mut example, false);
    follows(&mut example, "less transparency", || {
        assert!(set_theme("EnableTransparency", false));
    });
    follows(&mut example, "full transparency", || {
        assert!(set_theme("EnableTransparency", true));
    });
    // The contrast theme of Windows' own choice is dark: both are waited for, as Windows may tell them apart.
    follows(&mut example, "dark, more contrast", || {
        assert!(set_high_contrast(true));
    });
    follows(&mut example, "light, normal contrast", || {
        assert!(set_high_contrast(false));
    });

    let animations = settings.show(
        "easeofaccess-visualeffects",
        "SystemSettings_Accessibility_IsAnimationsEnabled_ToggleSwitch",
    );
    for said in ["less motion", "full motion"] {
        follows(&mut example, said, || {
            animations.toggle().expect("the switch turns");
        });
    }

    let text = "SystemSettings_EaseOfAccess_Experience_TextScalingDesktop";
    for percent in [150, 100] {
        let slider = settings.show("easeofaccess-display", &format!("{text}_Slider"));
        follows(&mut example, &format!("text at {percent} %"), || {
            slider.slide(f64::from(percent)).expect("the slider moves");
            let apply = settings.find(&format!("{text}_ButtonRemove"));
            assert!(within(OPENS, || apply.enabled()), "nothing to apply");
            apply.press().expect("applied");
        });
    }
    example.close();
    let (success, _) = example.ended();
    assert!(success, "the example did not end with success");
}
