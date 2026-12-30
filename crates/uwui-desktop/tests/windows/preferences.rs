//! The person's settings of Windows, changed while the `application` example runs: each reaches its screen at once, by
//! nothing but Windows' own word of it.
//!
//! They are changed as the person does: high contrast by the call that its shortcut makes; motion and the size of text in
//! Windows' Settings, driven through UI Automation, since no documented call makes Windows tell the programs of theirs;
//! light or dark and transparency by the registry's values that Settings writes, then the message that it sends.

use std::process::Command;

use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SPI_GETHIGHCONTRAST, SPI_SETHIGHCONTRAST, SPIF_SENDCHANGE, WM_SETTINGCHANGE,
};

use super::screen_readers::{Client, Element};
use super::*;

/// How long Settings may take to open on the runner, or to show a page.
const OPENS: Duration = Duration::from_secs(60);

/// Turns on the value `name` of the person's theme, or off, and tells the programs, as Settings does.
fn set_theme(name: &str, on: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let value = if on { "1" } else { "0" };
    let written = Command::new("reg")
        .args(["add", key, "/v", name, "/t", "REG_DWORD", "/d", value, "/f"])
        .output();
    assert!(
        written.is_ok_and(|reg| reg.status.success()),
        "{name} not written"
    );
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
}

fn set_high_contrast(on: bool) {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    // SAFETY: a structure of numbers and a pointer, for which zeros are whole.
    let mut contrast: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    contrast.cbSize = size;
    let contrast_at = (&raw mut contrast).cast();
    // SAFETY: a read of the setting into a live structure of the size told, whose text Windows keeps.
    let read = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, contrast_at, 0) };
    assert_ne!(read, 0, "high contrast is not read");
    if on {
        contrast.dwFlags |= HCF_HIGHCONTRASTON;
    } else {
        contrast.dwFlags &= !HCF_HIGHCONTRASTON;
    }
    let contrast_at = (&raw mut contrast).cast();
    // SAFETY: the setting written from the same structure, for the session alone: no profile is written.
    let set =
        unsafe { SystemParametersInfoW(SPI_SETHIGHCONTRAST, size, contrast_at, SPIF_SENDCHANGE) };
    assert_ne!(set, 0, "high contrast is not set");
}

/// Windows' Settings, closed as it drops, with what the test changed out of it put back.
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
        let mut found = None;
        within(OPENS, || {
            // SAFETY: a search among the top windows, by a name of class that lives during it.
            let window = unsafe {
                FindWindowExW(
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    class.as_ptr(),
                    std::ptr::null(),
                )
            };
            found = (!window.is_null())
                .then(|| self.0.called(window, id))
                .flatten();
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
        // The tests after this one find Windows as it was.
        set_high_contrast(false);
        set_theme("AppsUseLightTheme", true);
        set_theme("EnableTransparency", true);
    }
}

/// Makes `change`, and finds `said` in what the example then says of the preferences, drawn though nothing else woke it.
fn follows(example: &mut Example, said: &str, change: impl FnOnce()) {
    let before = example.frames();
    change();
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
    set_theme("AppsUseLightTheme", true);
    set_theme("EnableTransparency", true);
    let mut example = Example::start("preferences", &["--commands"]);
    let mut first = String::new();
    let known = within(Duration::from_secs(10), || {
        first = example.asked("preferences");
        !first.contains("unsaid")
    });
    assert!(known, "Windows does not say all: {first:?}");
    println!("preferences: {first}");
    assert!(
        first.starts_with("light, normal contrast, text at 100 %")
            && first.ends_with("full transparency"),
        "{first:?}"
    );

    let dark = |example: &mut Example, on: bool| {
        let said = if on { "dark, normal" } else { "light, normal" };
        follows(example, said, || set_theme("AppsUseLightTheme", !on));
    };
    dark(&mut example, true);
    // What Windows runs for the changes that it tells rests too.
    if let Err(woke) = example.at_rest() {
        panic!("a change once followed: {woke}");
    }
    dark(&mut example, false);
    follows(&mut example, "less transparency", || {
        set_theme("EnableTransparency", false);
    });
    follows(&mut example, "full transparency", || {
        set_theme("EnableTransparency", true);
    });
    follows(&mut example, "more contrast", || set_high_contrast(true));
    follows(&mut example, "light, normal contrast", || {
        set_high_contrast(false);
    });

    let animations = settings.show(
        "easeofaccess-visualeffects",
        "SystemSettings_Accessibility_IsAnimationsEnabled_ToggleSwitch",
    );
    // Windows Server begins without them.
    let (now, then) = if first.contains("less motion") {
        ("less motion", "full motion")
    } else {
        ("full motion", "less motion")
    };
    for said in [then, now] {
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
