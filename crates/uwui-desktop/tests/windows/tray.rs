//! The example's `icon`: on the real taskbar, the program stays without a window while its icon shows, at rest, and a press or another
//! start brings a window back, in front of the program that the person was in; the icon comes back with a shell that starts again, its
//! menu answers, and the session's end still stops a program that has no window.

use std::path::Path;
use std::process::Command;

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_ENDSESSION, WM_QUERYENDSESSION,
};
use windows_sys::w;

use super::notification::rests;
use super::once::start_again;
use super::screen_readers::Client;
use super::{
    Cover, Duration, Example, FOREGROUND, Instant, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    click, foreground, move_mouse, send_mouse, window_of, within,
};

/// Lets the test end the session's shell, and start it again where Windows does not: every icon and every open folder goes with it.
const ENDS_THE_SHELL: &str = "UWUI_TEST_ENDS_THE_SHELL";

/// How long the taskbar may take to show what it was given, on two processors, its shell just started.
const SHOWS: Duration = Duration::from_secs(40);

/// How long an icon is looked for before those that the taskbar folds away are opened.
const AT_HAND: Duration = Duration::from_secs(2);

/// Where the icon that says `text` shows, be it among those that the taskbar folds away.
fn icon(client: &Client, text: &str) -> [i32; 2] {
    let begun = Instant::now();
    let mut names = Vec::new();
    while begun.elapsed() < SHOWS {
        // Windows 11 says the first tooltip before the one of now.
        if let Ok(at) = client.on_screen(AT_HAND, |name, _| name.ends_with(text)) {
            return at;
        }
        let folded = client.on_screen(AT_HAND, |name, _| {
            let name = name.to_lowercase();
            name.contains("hidden icons") || name.contains("chevron")
        });
        match folded {
            Ok(at) => presses(at),
            Err(shown) => names = shown,
        }
    }
    panic!("no icon says {text:?} among {names:?}");
}

fn presses(at: [i32; 2]) {
    move_mouse(at);
    std::thread::sleep(Duration::from_millis(300));
    click();
}

/// Opens the menu of the icon that says `text`: where its line `label` is.
fn opens_the_menu(client: &Client, text: &str, label: &str) -> [i32; 2] {
    move_mouse(icon(client, text));
    std::thread::sleep(Duration::from_millis(300));
    send_mouse(0, 0, MOUSEEVENTF_RIGHTDOWN);
    send_mouse(0, 0, MOUSEEVENTF_RIGHTUP);
    let line = client.on_screen(FOREGROUND, |name, _| name == label);
    line.unwrap_or_else(|names| panic!("no menu reads {label:?} among {names:?}"))
}

/// Presses the line of the icon's menu that reads `label`.
fn chooses(client: &Client, text: &str, label: &str) {
    presses(opens_the_menu(client, text, label));
}

fn next(example: &Example) -> String {
    let line = example.lines.recv_timeout(FOREGROUND);
    line.unwrap_or_else(|_| panic!("the example says nothing, {}", foreground()))
}

/// Closes the example's one window, of the target numbered `target`: it goes on without one.
fn without_a_window(example: &mut Example, target: u32) {
    let closing = format!("closing window {target}");
    example.command(&format!("close {target}"), &closing);
    assert_eq!(next(example), format!("window {target} closed"));
}

/// Whether `window` comes to the front.
fn in_front(window: HWND) -> bool {
    // SAFETY: a plain read.
    within(FOREGROUND, || unsafe { GetForegroundWindow() } == window)
}

/// Its next window, of the target numbered `target`, which `what` opened in front.
fn opens_in_front(example: &Example, target: u32, what: &str) {
    assert_eq!(next(example), format!("opened window {target}"));
    let front = in_front(window_of(example.pid()));
    assert!(front, "{what} opens a window behind, {}", foreground());
    println!("tray: {what} opens a window in front");
}

/// The example run once, which would stay without a window, its icon shown.
fn with_an_icon(client: &Client, run: &str) -> Example {
    let mut example = Example::start(run, &["--once", "--commands"]);
    window_of(example.pid());
    example.command("stay", "staying open");
    example.command("icon Three to do", "showing the icon");
    icon(client, "Three to do");
    example
}

/// The process of the shell, once it shows a taskbar.
fn shell() -> Option<u32> {
    let mut id = 0;
    // SAFETY: a constant text, a window's handle that the second refuses if there is none, and a live place for the id.
    unsafe {
        let taskbar = FindWindowW(w!("Shell_TrayWnd"), std::ptr::null());
        GetWindowThreadProcessId(taskbar, &raw mut id);
    }
    (id != 0).then_some(id)
}

#[test]
fn a_program_stays_without_a_window_while_its_icon_shows() {
    let client = Client::new();
    let mut example = with_an_icon(&client, "tray");
    // The program that the person is in meanwhile.
    let other = Cover::over([40, 40, 500, 400]);
    let in_another = || {
        other.takes_the_front();
        presses([200, 200]);
        assert!(in_front(other.hwnd()), "the other window is not in front");
    };

    without_a_window(&mut example, 0);
    rests(&example, "without a window");
    in_another();
    presses(icon(&client, "Three to do"));
    assert_eq!(next(&example), "pressed nothing of the icon");
    opens_in_front(&example, 1, "a press");

    without_a_window(&mut example, 1);
    in_another();
    let state = Path::new(env!("CARGO_TARGET_TMPDIR")).join("state-tray-again");
    assert_eq!(start_again(&state, &[]), "given to the one that runs");
    assert_eq!(next(&example), "started again with --once");
    opens_in_front(&example, 2, "another start");

    without_a_window(&mut example, 2);
    // The icon says another thing while the person has its menu open.
    let quiet = opens_the_menu(&client, "Three to do", "Quiet");
    example.command("icon All done", "showing the icon");
    std::thread::sleep(Duration::from_millis(500));
    presses(quiet);
    assert_eq!(next(&example), "pressed quiet of the icon");

    if std::env::var_os(ENDS_THE_SHELL).is_some() {
        let before = shell().expect("a shell");
        // SAFETY: the shell's process, which another number would only be refused for, its handle closed once.
        unsafe {
            let process = OpenProcess(PROCESS_TERMINATE, 0, before);
            assert_ne!(TerminateProcess(process, 1), 0, "the shell does not end");
            CloseHandle(process);
        }
        let back = || shell().is_some_and(|now| now != before);
        // Windows starts it again by itself in a person's session, not in that of a hosted machine.
        if !within(AT_HAND, back) {
            let started = Command::new("cmd")
                .args(["/c", "start", "explorer"])
                .status();
            assert!(
                started.is_ok_and(|status| status.success()),
                "no shell starts"
            );
        }
        assert!(within(SHOWS, back), "no shell is back");
        in_another();
        chooses(&client, "All done", "Open");
        assert_eq!(next(&example), "pressed open of the icon");
        opens_in_front(&example, 3, "the menu, once the shell started again,");
        without_a_window(&mut example, 3);
    } else {
        println!("tray: {ENDS_THE_SHELL} does not let the test end the shell");
    }

    chooses(&client, "All done", "Quit");
    assert_eq!(next(&example), "pressed quit of the icon");
    let (success, rest) = example.ended();
    assert!(success, "the run fails");
    assert_eq!(rest, ["stopped", "dropped"]);
    let left = client.on_screen(AT_HAND, |name, _| name.ends_with("All done"));
    assert!(left.is_err(), "the icon outlives its program");
}

/// The window that hears the session for the example, never shown.
fn hears(pid: u32) -> HWND {
    let mut window = std::ptr::null_mut();
    loop {
        let mut id = 0;
        // SAFETY: a window that the call gave before, or null for the first, a constant class, and a live place for the id.
        unsafe {
            window = FindWindowExW(
                std::ptr::null_mut(),
                window,
                w!("uwui messages"),
                std::ptr::null(),
            );
            GetWindowThreadProcessId(window, &raw mut id);
        }
        assert!(!window.is_null(), "nothing hears the session");
        if id == pid {
            return window;
        }
    }
}

#[test]
fn the_sessions_end_stops_a_program_that_has_no_window() {
    let client = Client::new();
    let mut example = with_an_icon(&client, "tray-session");
    without_a_window(&mut example, 0);
    let window = hears(example.pid());
    let told = |message: u32, wide: usize| {
        let mut answer = 0;
        // SAFETY: a live window, a message without pointers, and an answer to fill.
        let sent = unsafe {
            SendMessageTimeoutW(
                window,
                message,
                wide,
                0,
                SMTO_ABORTIFHUNG,
                10_000,
                &raw mut answer,
            )
        };
        (sent != 0).then_some(answer)
    };
    assert_eq!(told(WM_QUERYENDSESSION, 0), Some(1));
    // The process ends within the message.
    told(WM_ENDSESSION, 1);
    let (code, lines) = example.ended_with();
    assert_eq!(code, Some(0), "the process did not end with success");
    assert_eq!(lines, ["stopped"]);
}

/// Nothing tells a program of the icon that it took away itself.
#[test]
fn a_program_without_a_window_that_hides_its_icon_shows_itself() {
    let client = Client::new();
    let mut example = with_an_icon(&client, "tray-alone");
    without_a_window(&mut example, 0);
    example.command("icon", "hiding the icon");
    assert_eq!(next(&example), "reopened");
    assert_eq!(next(&example), "opened window 1");
    // Without an icon, it ends with that window.
    example.command("close 1", "closing window 1");
    let (success, rest) = example.ended();
    assert!(success, "the run fails");
    assert_eq!(rest, ["stopped", "dropped"]);
}

/// Nothing would lead a person back to it.
#[test]
fn a_program_that_hid_its_icon_ends_with_its_last_window() {
    let client = Client::new();
    let mut example = with_an_icon(&client, "tray-hidden");
    example.command("icon", "hiding the icon");
    example.command("close 0", "closing window 0");
    let (success, rest) = example.ended();
    assert!(success, "the run fails");
    assert_eq!(rest, ["stopped", "dropped"]);
}
