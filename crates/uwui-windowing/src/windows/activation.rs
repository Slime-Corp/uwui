//! What Windows' taskbar and its front know of the program: its identity, and a window brought to the
//! front or flashed.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, SetForegroundWindow,
};

use super::wide;
use crate::Activation;

/// Gives the process its AppUserModelID, `app_id`: what the taskbar groups its windows by, and its
/// shortcut and its notifications name. One that Windows refuses leaves the program's own path in
/// its place, and is only logged: the windows open all the same.
pub(super) fn name_process(app_id: &str) {
    let id = wide(app_id);
    // SAFETY: a wide string ended by a null, which the call copies.
    let answer = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    if answer < 0 {
        tracing::warn!(
            app_id,
            answer = format!("{answer:#010x}"),
            "Windows refused the program's identity"
        );
    }
}

/// Brings the live window `hwnd` to the front, or has it ask for attention.
pub(super) fn activate(hwnd: HWND, activation: &Activation) {
    // Windows may refuse the front to a program that the person did not last use: it asks
    // for attention then.
    let front = matches!(activation, Activation::Front | Activation::FrontBy(_));
    // SAFETY: the live window.
    if front && unsafe { SetForegroundWindow(hwnd) } != 0 {
        return;
    }
    let flash = FLASHWINFO {
        cbSize: u32::try_from(size_of::<FLASHWINFO>()).unwrap_or(u32::MAX),
        hwnd,
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: 0,
        dwTimeout: 0,
    };
    // SAFETY: a live structure whose size its field says, of the live window.
    unsafe { FlashWindowEx(&raw const flash) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_process_takes_the_programs_identity() {
        use windows_sys::Win32::UI::Shell::GetCurrentProcessExplicitAppUserModelID;

        let id = "io.github.slime_corp.uwui.identity_test";
        name_process(id);
        let mut text = std::ptr::null_mut();
        // SAFETY: a live place for the text, which the call allocates.
        let answer = unsafe { GetCurrentProcessExplicitAppUserModelID(&raw mut text) };
        assert_eq!(answer, 0, "the process has an identity");
        // SAFETY: the call gave a wide string ended by a null, which is as long as `id` at least, or
        // ends before: each unit read lies in it. Its few bytes stay until the test's end.
        let read = |at: usize| unsafe { *text.add(at) };
        for (at, unit) in wide(id).into_iter().enumerate() {
            assert_eq!(read(at), unit, "the unit {at} of {id}");
        }
    }
}
