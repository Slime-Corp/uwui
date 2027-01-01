//! The run's window of messages, never shown: made before the first window, it goes after the last.
//!
//! It is a top-level one rather than one of messages alone (`HWND_MESSAGE`), which Windows tells neither the session's end nor a
//! resume: it hears them for a program that stays open without a window.

use std::rc::Rc;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, WM_CLOSE, WM_ENDSESSION,
    WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_WTSSESSION_CHANGE, WS_EX_TOOLWINDOW, WS_POPUP,
    WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

use super::life::Notices;
use super::{MESSAGES_CLASS, Run, failed, wide};
use crate::Error;

/// Opens the window of messages of `run`, whose class is registered.
pub(super) fn open(run: &Rc<Run>) -> Result<HWND, Error> {
    let class = wide(MESSAGES_CLASS);
    // SAFETY: a class registered by the caller, and the run, borrowed, as `open_window` gives a window's state: it outlives the
    // window.
    let messages = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            run.instance,
            Rc::as_ptr(run).cast(),
        )
    };
    if messages.is_null() {
        let error = failed("the layer's window of messages could not open");
        run.lent.resume();
        return Err(error);
    }
    run.messages.set(messages);
    *run.notices.borrow_mut() = Some(Notices::register(messages));
    Ok(messages)
}

impl Run {
    /// Handles what the system tells every top-level window, for the window of messages; none to leave it to Windows' own handling.
    pub(super) fn system_told(
        &self,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match message {
            WM_POWERBROADCAST => {
                self.power_told(wparam);
                Some(1)
            }
            WM_WTSSESSION_CHANGE => {
                self.lock_told(wparam);
                Some(0)
            }
            WM_QUERYENDSESSION => Some(1),
            // The windows hear it too, and one of them then shows why the end waits.
            WM_ENDSESSION if !self.windows.borrow().is_empty() => Some(0),
            WM_ENDSESSION => Some(self.session_ends(self.messages.get(), wparam != 0, lparam)),
            // Any program may ask it: the window lives as long as the run.
            WM_CLOSE => Some(0),
            _ => None,
        }
    }

    /// Windows' notice of a suspend or a resume, `what` of `WM_POWERBROADCAST`: whether the system resumed. Each window is told:
    /// the run's suspends take it once.
    pub(super) fn power_told(&self, what: WPARAM) -> bool {
        match what as u32 {
            PBT_APMSUSPEND => self.suspends.borrow_mut().suspending(),
            PBT_APMRESUMEAUTOMATIC => {
                self.suspends.borrow_mut().notified();
                self.pending.set(true);
                return true;
            }
            _ => {}
        }
        false
    }

    /// Whether the session was locked or unlocked, `what` of `WM_WTSSESSION_CHANGE`: none for another change.
    pub(super) fn lock_told(&self, what: WPARAM) -> Option<bool> {
        let locked = match what as u32 {
            WTS_SESSION_LOCK => true,
            WTS_SESSION_UNLOCK => false,
            _ => return None,
        };
        self.locked.set(locked);
        Some(locked)
    }
}
