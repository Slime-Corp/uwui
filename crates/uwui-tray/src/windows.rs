//! Windows: an icon of the taskbar's, given and heard by a window never shown, on a thread of its own
//! ([`Shell_NotifyIconW`](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw)).
//!
//! That thread is there since a menu of Windows' holds the one that shows it, and would stop every window of the program. It sleeps
//! until Windows has something to say, the program shows something else, or the shell that shows the taskbar ends: the icon ends with the
//! shell, and is given again to the next one, which tells every window that it is there.

use std::cell::{Cell, RefCell};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::thread;
use std::time::Duration;

use uwui_system::{ActivationToken, Image, System, WayBack};
use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WAIT_FAILED, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETFOCUS,
    NIM_SETVERSION, NIN_SELECT, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    NOTIFYICONDATAW_0, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, ChangeWindowMessageFilterEx, CreateIcon, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EndMenu,
    FindWindowW, GetSystemMetrics, GetWindowThreadProcessId, HICON, HMENU, KillTimer, MF_CHECKED,
    MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, MSGFLT_ALLOW, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostMessageW, QS_ALLINPUT,
    RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SM_MENUDROPALIGNMENT,
    SetForegroundWindow, SetTimer, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_NULL,
    WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows_sys::core::PCWSTR;
use windows_sys::w;

use crate::shown::{ITSELF, MOST, Numbered, Shown};
use crate::{Icon, Press};

/// The class of the window never shown.
const CLASS: PCWSTR = w!("uwui-tray");

/// The class of the taskbar's window, whose process is the shell.
const TASKBAR: PCWSTR = w!("Shell_TrayWnd");

/// What Windows tells of the icon.
const TOLD: u32 = WM_APP + 1;
/// The program shows something else.
const CHANGED: u32 = WM_APP + 2;
/// The program shows nothing more.
const GONE: u32 = WM_APP + 3;

/// The icon is pressed by the keyboard: `NIN_SELECT | NINF_KEY` of Windows' headers, which the bindings lack.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

/// The icon's number among those of the window.
const NUMBER: u32 = 1;

/// The side of an icon of the taskbar's on a display of the usual density.
const SIDE: u32 = 16;

/// How many times the icon is given again to a shell that is there and takes none, as one that is busy while a session begins: twice as
/// long passes before each, from a quarter of a second, a minute in all.
const TRIES: u32 = 8;
const FIRST_WAIT: u32 = 250;

/// How long a program that ends waits for its icon to go: far above what Windows takes.
const PARTING: Duration = Duration::from_secs(1);

pub(crate) struct Desk {
    system: System,
    program: String,
    shared: Arc<Shared>,
}

/// What the program and its thread share.
struct Shared {
    state: Mutex<State>,
    /// The thread has ended.
    ended: Condvar,
    way_back: WayBack,
}

#[derive(Default)]
struct State {
    shown: Shown,
    /// The window never shown, once there is one.
    window: Option<usize>,
    /// Whether the thread is there.
    runs: bool,
    /// The program shows no more.
    closed: bool,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing is left half done where a thread panics.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The person pressed `number`, as [`Shown::press`] takes it.
    fn press(&self, number: i32) {
        // Windows lent the program itself the right to come to the front.
        let waker = (self.state().shown).press(number, ActivationToken::none());
        // Once the state is free: a waker may look at it.
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl Desk {
    pub(crate) fn new(system: &System, program: String) -> Self {
        Self {
            system: system.clone(),
            program,
            shared: Arc::new(Shared {
                state: Mutex::default(),
                ended: Condvar::new(),
                way_back: system.way_back(),
            }),
        }
    }

    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    pub(crate) fn show(&self, icon: Icon) {
        if self.system.is_absent() {
            return;
        }
        let mut state = self.shared.state();
        state.shown.show(icon);
        let runs = std::mem::replace(&mut state.runs, true);
        drop(state);
        if runs {
            self.tell_the_thread(CHANGED);
            return;
        }
        let started = thread::Builder::new().name("uwui-tray".to_owned()).spawn({
            let shared = Arc::clone(&self.shared);
            move || serve(&shared)
        });
        if let Err(error) = started {
            tracing::warn!(%error, "no thread to show the program's icon");
            self.shared.state().runs = false;
        }
    }

    pub(crate) fn hide(&self) {
        self.shared.state().shown.hide();
        self.shared.way_back.close();
        self.tell_the_thread(GONE);
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.shared.way_back.is_open()
    }

    pub(crate) fn poll_pressed(&self, context: &mut Context<'_>) -> Poll<Press> {
        self.shared.state().shown.poll_pressed(context)
    }

    /// Has the thread look at what the program shows, by `message`: one that has no window yet does so by itself.
    fn tell_the_thread(&self, message: u32) {
        let window = self.shared.state().window;
        if let Some(window) = window {
            post(std::ptr::with_exposed_provenance_mut(window), message);
        }
    }
}

impl Drop for Desk {
    /// The program most often ends next, and its thread with it: the icon goes before, or it would stay until a person rests the pointer
    /// on it.
    fn drop(&mut self) {
        self.shared.state().closed = true;
        self.shared.way_back.close();
        self.tell_the_thread(GONE);
        let state = self.shared.state();
        let waited = (self.shared.ended).wait_timeout_while(state, PARTING, |state| state.runs);
        let (state, waited) = waited.unwrap_or_else(PoisonError::into_inner);
        drop(state);
        if waited.timed_out() {
            tracing::warn!("Windows is late to take the program's icon away: it may stay");
        }
    }
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Desk")
            .field("program", &self.program)
            .finish_non_exhaustive()
    }
}

/// The thread: shows the program's icon until the program lets go of it.
fn serve(shared: &Arc<Shared>) {
    /// Says so however the thread ends.
    struct Ending<'a>(&'a Shared);
    impl Drop for Ending<'_> {
        fn drop(&mut self) {
            let mut state = self.0.state();
            state.runs = false;
            state.window = None;
            drop(state);
            self.0.way_back.lose();
            self.0.ended.notify_all();
        }
    }
    let _ending = Ending(shared);
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a constant context that Windows defines, for this thread alone: the menu opens where the icon is on any display.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    match Window::open() {
        Ok(window) => {
            shared.state().window = Some(window.0.expose_provenance());
            Taskbar::of(window, shared).serve();
        }
        Err(error) => tracing::warn!(%error, "the program has no icon: no window to hear of it"),
    }
}

thread_local! {
    /// What the window of this thread was told and that its loop did not take yet.
    static HEARD: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
    /// Whether a menu of this thread's is open.
    static MENU: Cell<bool> = const { Cell::new(false) };
}

/// What the window never shown hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Pressed,
    /// The menu is asked, by the pointer or the keyboard, at this place of the displays.
    Menu(i32, i32),
    Changed,
    /// A shell shows a taskbar: another than before, or the same on a display of another density.
    Taskbar,
    /// The icon is to be given again.
    Again,
}

/// Adds `each` to what the loop is to take. While a menu is open the loop takes nothing, and any program may post messages without end: no
/// more presses wait than the program would be told of, and of what says nothing more the second time, one.
fn keep(heard: &mut Vec<Heard>, each: Heard) {
    match each {
        Heard::Pressed => {
            if heard.iter().filter(|other| **other == each).count() == MOST {
                return;
            }
        }
        Heard::Menu(..) => heard.retain(|other| !matches!(other, Heard::Menu(..))),
        Heard::Changed | Heard::Taskbar | Heard::Again => {
            if heard.contains(&each) {
                return;
            }
        }
    }
    heard.push(each);
}

/// The message by which a shell tells every window that its taskbar is there.
fn taskbar_created() -> u32 {
    thread_local! {
        static MESSAGE: Cell<u32> = const { Cell::new(0) };
    }
    if MESSAGE.get() == 0 {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: a constant text ended by a null.
        MESSAGE.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    }
    MESSAGE.get()
}

fn post(window: HWND, message: u32) {
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a message without content, to the window, or to one that went, which the call refuses.
    unsafe {
        PostMessageW(window, message, 0, 0);
    }
}

/// The window never shown. It is no message-only one, which Windows would not tell of a taskbar that starts. Its thread alone has it, and
/// destroys it.
struct Window(HWND);

impl Window {
    fn open() -> io::Result<Self> {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: no name: the program's own module, which stays.
        let module = unsafe { GetModuleHandleW(null()) };
        let class = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(u32::MAX),
            lpfnWndProc: Some(heard),
            hInstance: module,
            lpszClassName: CLASS,
            ..Default::default()
        };
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: a live structure whose size its field says, whose name is constant and whose function lives as long as the
        // program.
        let registered = unsafe { RegisterClassExW(&raw const class) };
        if registered == 0 {
            let error = io::Error::last_os_error();
            // By this crate, for an icon before in the same process.
            if error.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS.cast_signed()) {
                return Err(error);
            }
        }
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the class registered above. Without `WS_VISIBLE`, it is not shown, and nothing here shows it.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the live window and a message's number. An administrator's program would otherwise not hear the shell, whose rights are
        // fewer.
        unsafe {
            ChangeWindowMessageFilterEx(window, taskbar_created(), MSGFLT_ALLOW, null_mut());
        }
        Ok(Self(window))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the window that this thread made, destroyed once.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

/// What Windows calls for each message to the window, on its thread.
#[expect(unsafe_code, reason = "a function that Windows calls")]
extern "system" fn heard(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    let told = match message {
        TOLD => read(wide, long),
        // A menu that is open stays so: what it says of a line that went or changed is pressed in vain.
        CHANGED => Some(Heard::Changed),
        GONE => {
            // The menu may be open, and holds the thread.
            if MENU.get() {
                // SAFETY: a call of the thread that shows the menu.
                unsafe {
                    EndMenu();
                }
            }
            Some(Heard::Changed)
        }
        WM_TIMER => {
            // SAFETY: the live window, and the number of the timer that came, which is this crate's.
            unsafe {
                KillTimer(window, wide);
            }
            Some(Heard::Again)
        }
        // Any program may ask it: the program alone ends it.
        WM_CLOSE => return 0,
        _ if message == taskbar_created() && message != 0 => Some(Heard::Taskbar),
        // SAFETY: what Windows gave this function, whole.
        _ => return unsafe { DefWindowProcW(window, message, wide, long) },
    };
    if let Some(each) = told {
        HEARD.with_borrow_mut(|heard| keep(heard, each));
    }
    0
}

/// What Windows tells of the icon, as its version 4 writes it: the event and the icon's number, and the place of the icon.
fn read(wide: WPARAM, long: LPARAM) -> Option<Heard> {
    let halves = |value: u32| (value & 0xffff, value >> 16);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Windows writes two halves of 16 bits in the lower 32"
    )]
    let ((event, number), (x, y)) = (halves(long as u32), halves(wide as u32));
    if number != NUMBER {
        return None;
    }
    // A display may lie at the left of the first, or above it.
    let place = |half: u32| i32::from(u16::try_from(half).unwrap_or_default().cast_signed());
    match event {
        NIN_SELECT | NIN_KEYSELECT => Some(Heard::Pressed),
        WM_CONTEXTMENU => Some(Heard::Menu(place(x), place(y))),
        _ => None,
    }
}

/// The program's icon on the taskbar.
struct Taskbar<'a> {
    window: Window,
    shared: &'a Arc<Shared>,
    /// The process of the shell that has the icon, where Windows says it.
    shell: Option<OwnedHandle>,
    /// The shell was asked to show the icon, and may do so whatever it answered.
    asked: bool,
    /// The shell shows it, and tells what is pressed of it.
    given: bool,
    /// How many times the shell refused it.
    refused: u32,
}

impl<'a> Taskbar<'a> {
    fn of(window: Window, shared: &'a Arc<Shared>) -> Self {
        Self {
            window,
            shared,
            shell: None,
            asked: false,
            given: false,
            refused: 0,
        }
    }

    fn serve(mut self) {
        self.bring();
        while !self.shared.state().closed {
            self.wait();
            loop {
                let heard = HEARD.take();
                if heard.is_empty() {
                    break;
                }
                for each in heard {
                    self.hear(each);
                }
            }
        }
    }

    fn hear(&mut self, heard: Heard) {
        match heard {
            Heard::Pressed => self.shared.press(ITSELF),
            Heard::Menu(x, y) => {
                if let Some(icon) = self.shown()
                    && let Some(number) = self.ask(&icon, x, y)
                {
                    self.shared.press(number);
                }
            }
            Heard::Taskbar => {
                self.shell = None;
                self.refused = 0;
                self.bring();
            }
            Heard::Changed | Heard::Again => self.bring(),
        }
    }

    /// Sleeps until a message comes, which the window hears, or the shell ends.
    fn wait(&mut self) {
        let shell = self.shell.as_ref().map(AsRawHandle::as_raw_handle);
        let count = u32::from(shell.is_some());
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: as many live handles as said, one at most.
        let waited = unsafe {
            MsgWaitForMultipleObjectsEx(
                count,
                shell.as_ref().map_or(null(), |shell| &raw const *shell),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
        if waited == WAIT_OBJECT_0 && count == 1 {
            // What it showed went with it. The next one tells that it is there.
            self.shell = None;
            self.asked = false;
            self.given = false;
            self.shared.way_back.lose();
            return;
        }
        if waited == WAIT_FAILED {
            // Of the messages alone, this cannot fail.
            tracing::debug!(error = %io::Error::last_os_error(), "the end of the shell will not be known");
            self.shell = None;
        }
        let mut message = MSG::default();
        #[expect(unsafe_code, reason = "calls of Win32")]
        // SAFETY: a live place for the message, and the one that Windows just gave. Another program may ask the thread to quit, which the
        // program alone decides.
        unsafe {
            while PeekMessageW(&raw mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&raw const message);
            }
        }
    }

    /// What the program shows now.
    fn shown(&self) -> Option<Numbered> {
        let state = self.shared.state();
        let icon = state.shown.icon().filter(|_| !state.closed);
        icon.cloned()
    }

    /// Brings the taskbar to what the program shows.
    fn bring(&mut self) {
        let Some(icon) = self.shown() else {
            self.take_back();
            return;
        };
        let taskbar = self.find_the_shell();
        let image = HandleOfIcon::of(&icon.images, side_on(taskbar));
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = TOLD;
        data.hIcon = image.as_ref().map_or(null_mut(), |image| image.0);
        // The last stays zero, which ends the text.
        let end = data.szTip.len() - 1;
        for (unit, text) in data.szTip[..end]
            .iter_mut()
            .zip(icon.tooltip.encode_utf16())
        {
            *unit = text;
        }
        // One that the shell has still is changed: it may have taken it though it said nothing in time.
        self.asked = true;
        let taken = (!self.given && tell(NIM_ADD, &data)) || tell(NIM_MODIFY, &data);
        data.Anonymous = NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        };
        // Without the version, the icon would show and nothing of it could be pressed: it leads nobody back.
        let given = taken && (self.given || tell(NIM_SETVERSION, &data));
        if !given {
            self.given = false;
            self.shared.way_back.lose();
            // Without a taskbar, the next one tells that it is there.
            if !taskbar.is_null() && self.refused < TRIES {
                self.ask_again();
            }
            return;
        }
        self.given = true;
        self.refused = 0;
        // Not where the program hid it meanwhile: another message comes for that.
        let state = self.shared.state();
        if state.shown.icon().is_some() && !state.closed {
            self.shared.way_back.open();
        }
    }

    /// Has the icon given again a little later.
    fn ask_again(&mut self) {
        let wait = FIRST_WAIT << self.refused;
        self.refused += 1;
        if self.refused == TRIES {
            tracing::warn!("the taskbar does not take the program's icon");
        }
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the live window, and no function: the time comes as a message.
        unsafe {
            SetTimer(self.window.0, 1, wait, None);
        }
    }

    fn take_back(&mut self) {
        self.given = false;
        if std::mem::take(&mut self.asked) {
            tell(NIM_DELETE, &self.data());
        }
    }

    /// The taskbar's window, null without one, its process held so that its end is known.
    fn find_the_shell(&mut self) -> HWND {
        let mut id = 0;
        #[expect(unsafe_code, reason = "calls of Win32")]
        // SAFETY: a constant text ended by a null; then the window that it found, which the next refuses if it went, and a live place for
        // the id.
        let taskbar = unsafe {
            let taskbar = FindWindowW(TASKBAR, null());
            GetWindowThreadProcessId(taskbar, &raw mut id);
            taskbar
        };
        if self.shell.is_none() && id != 0 {
            #[expect(unsafe_code, reason = "calls of Win32")]
            // SAFETY: it takes any number, and gives a handle to close, or null.
            unsafe {
                let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
                if process.is_null() {
                    tracing::debug!(error = %io::Error::last_os_error(), "the end of the shell will not be known");
                } else {
                    self.shell = Some(OwnedHandle::from_raw_handle(process));
                }
            }
        }
        taskbar
    }

    /// What names the icon.
    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(u32::MAX),
            hWnd: self.window.0,
            uID: NUMBER,
            ..Default::default()
        }
    }

    /// Shows the menu of `icon` at a place of the displays, until the person chooses a line, whose number it gives, or none.
    fn ask(&self, icon: &Numbered, x: i32, y: i32) -> Option<i32> {
        if icon.lines.is_empty() {
            return None;
        }
        let menu = Menu::of(icon)?;
        // Its first line under the pointer, or its last above it: Windows turns it over where it has no room.
        let at = POINT { x, y };
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: it takes any number.
        let side = match unsafe { GetSystemMetrics(SM_MENUDROPALIGNMENT) } {
            0 => TPM_LEFTALIGN,
            _ => TPM_RIGHTALIGN,
        };
        MENU.set(true);
        #[expect(unsafe_code, reason = "calls of Win32")]
        // SAFETY: the live window and the live menu, of this thread. In front, the menu closes as the person presses elsewhere; the empty
        // message has it close the first time too, as Microsoft asks.
        let chosen = unsafe {
            SetForegroundWindow(self.window.0);
            let chosen = TrackPopupMenuEx(
                menu.0,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | side,
                at.x,
                at.y,
                self.window.0,
                null(),
            );
            PostMessageW(self.window.0, WM_NULL, 0, 0);
            chosen
        };
        MENU.set(false);
        let place = usize::try_from(chosen)
            .ok()
            .and_then(|place| place.checked_sub(1));
        let Some(place) = place else {
            // Closed without a choice, as by Escape: the keyboard goes back to the icon.
            tell(NIM_SETFOCUS, &self.data());
            return None;
        };
        icon.lines.get(place).map(|(number, _)| *number)
    }
}

impl Drop for Taskbar<'_> {
    fn drop(&mut self) {
        self.take_back();
    }
}

fn tell(what: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: a live structure whose size its field says, its text ended by a null, its window of this thread.
    unsafe {
        Shell_NotifyIconW(what, data) != 0
    }
}

/// The side of the icons of `taskbar`, in pixels.
fn side_on(taskbar: HWND) -> u32 {
    #[expect(unsafe_code, reason = "calls of Win32")]
    // SAFETY: a window's handle, which the call refuses by zero if it went, and then any numbers.
    let side = unsafe {
        let density = GetDpiForWindow(taskbar);
        if density == 0 {
            0
        } else {
            GetSystemMetricsForDpi(SM_CXSMICON, density)
        }
    };
    u32::try_from(side)
        .ok()
        .filter(|&side| side > 0)
        .unwrap_or(SIDE)
}

/// Of `images`, the one that shows best in a square of `side`: the smallest that fills it, or the largest.
fn nearest(images: &[Image], side: u32) -> Option<&Image> {
    let filling = images
        .iter()
        .filter(|image| image.width().min(image.height()) >= side);
    filling
        .min_by_key(|image| image.width() * image.height())
        .or_else(|| {
            images
                .iter()
                .max_by_key(|image| image.width() * image.height())
        })
}

/// An image as Windows holds it, which ends with this.
struct HandleOfIcon(HICON);

impl HandleOfIcon {
    fn of(images: &[Image], side: u32) -> Option<Self> {
        let image = nearest(images, side)?;
        let (mask, colours) = planes(image);
        let side = |side: u32| i32::try_from(side).unwrap_or_default();
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: an image of one plane of 32 bits a pixel and its mask of one bit, whole rows as `planes` writes them, which the call
        // copies.
        let icon = unsafe {
            CreateIcon(
                null_mut(),
                side(image.width()),
                side(image.height()),
                1,
                32,
                mask.as_ptr(),
                colours.as_ptr(),
            )
        };
        if icon.is_null() {
            let error = io::Error::last_os_error();
            tracing::warn!(%error, "Windows does not take the image of the program's icon");
            return None;
        }
        Some(Self(icon))
    }
}

impl Drop for HandleOfIcon {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the icon that this made, destroyed once: the shell keeps a copy.
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

/// `image` as Windows takes it: a bit for each pixel that hides nothing of what is behind, in rows of whole words of 16 bits; then
/// each pixel's blue, green, red and opacity.
fn planes(image: &Image) -> (Vec<u8>, Vec<u8>) {
    let width = image.width() as usize;
    let row = width.div_ceil(16) * 2;
    let mut mask = vec![0; row * image.height() as usize];
    let mut colours = Vec::with_capacity(image.pixels().len());
    let pixels = image.pixels().as_chunks::<4>().0;
    for (place, &[red, green, blue, opacity]) in pixels.iter().enumerate() {
        if opacity == 0 {
            let (x, y) = (place % width, place / width);
            mask[y * row + x / 8] |= 0x80 >> (x % 8);
        }
        colours.extend([blue, green, red, opacity]);
    }
    (mask, colours)
}

/// A menu of Windows', which ends with this.
struct Menu(HMENU);

impl Menu {
    /// The menu of `icon`: the lines' numbers are their places, from one, since zero says that none was chosen.
    fn of(icon: &Numbered) -> Option<Self> {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: it takes nothing.
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            let error = io::Error::last_os_error();
            tracing::warn!(%error, "no menu for the program's icon");
            return None;
        }
        let menu = Self(menu);
        for (place, (_, line)) in icon.lines.iter().enumerate() {
            let (flags, label) = match line {
                None => (MF_SEPARATOR, Vec::new()),
                Some(entry) => {
                    let grey = if entry.enabled { 0 } else { MF_GRAYED };
                    let mark = if entry.checked == Some(true) {
                        MF_CHECKED
                    } else {
                        0
                    };
                    (MF_STRING | grey | mark, written(&entry.label))
                }
            };
            #[expect(unsafe_code, reason = "a call of Win32")]
            // SAFETY: the live menu, and a text ended by a null that the call copies, or none for a separator.
            let added = unsafe {
                let label = if label.is_empty() {
                    null()
                } else {
                    label.as_ptr()
                };
                AppendMenuW(menu.0, flags, place + 1, label)
            };
            if added == 0 {
                let error = io::Error::last_os_error();
                tracing::warn!(%error, "a line is missing from the icon's menu");
            }
        }
        Some(menu)
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: the menu that this made, of no window, destroyed once.
        unsafe {
            DestroyMenu(self.0);
        }
    }
}

/// `label` as a menu of Windows' reads it, a zero after it: one `&` alone would underline what follows.
fn written(label: &str) -> Vec<u16> {
    (label.replace('&', "&&").encode_utf16())
        .chain([0])
        .collect()
}

#[cfg(test)]
mod tests;
