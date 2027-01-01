//! `--once`: another start of the example ends before it opens anything, and the first comes to the front with what it was given,
//! from behind the window of the program that started it again.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::{Cover, Example, FOREGROUND, bounds, click, move_mouse, window_of, within};
use crate::common::example;

/// Longer than a start waits for the first: one that then runs by itself opens a window and stays.
const ENDS: Duration = Duration::from_secs(20);

/// Starts the example again, with `names`: what it wrote. It opens no file.
pub(super) fn start_again(state: &Path, names: &[&str]) -> String {
    let _ = std::fs::remove_dir_all(state);
    let mut other = Command::new(example("application"))
        .arg("--once")
        .args(names)
        .env("LOCALAPPDATA", state)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the example starts");
    let ended = within(ENDS, || other.try_wait().is_ok_and(|ended| ended.is_some()));
    if !ended {
        let _ = other.kill();
    }
    let ended_well = other.wait().is_ok_and(|status| status.success());
    let mut wrote = String::new();
    let mut output = other.stdout.take().expect("its output");
    output.read_to_string(&mut wrote).expect("what it wrote");
    assert!(ended && ended_well, "it does not end by itself: {wrote}");
    assert!(!state.exists(), "it opened a file");
    wrote.trim_end().to_owned()
}

#[test]
fn another_start_gives_what_it_was_given_to_the_first_which_comes_to_the_front() {
    let first = Example::start("once", &["--once"]);
    let window = window_of(first.pid());
    if let Err(error) = first.at_rest() {
        panic!("a program that runs once wakes at rest: {error}");
    }

    // Behind a window of the program that starts it again, as a launcher's.
    let [left, top, right, bottom] = bounds(window);
    let launcher = Cover::over([left + 40, top + 40, right, bottom]);
    launcher.takes_the_front();
    // The person's press alone gives it the front whatever had it.
    move_mouse([(left + right) / 2, (top + bottom) / 2]);
    click();
    // SAFETY: a plain read, here and below.
    let front = |wanted: HWND| within(FOREGROUND, || unsafe { GetForegroundWindow() } == wanted);
    assert!(front(launcher.hwnd()), "the launcher is not in front");
    let state = Path::new(env!("CARGO_TARGET_TMPDIR")).join("state-once-again");
    let told = start_again(&state, &["Milk.txt"]);
    assert_eq!(told, "given to the one that runs");
    let told = first.lines.recv_timeout(Duration::from_secs(10));
    assert_eq!(told.as_deref(), Ok("started again with --once Milk.txt"));
    assert!(front(window), "it stays behind");
    drop(launcher);
    if let Err(error) = first.at_rest() {
        panic!("a program that runs once, after another start, wakes at rest: {error}");
    }

    // Ended, it leaves its place: the next start is a first.
    drop(first);
    drop(Example::start("once-next", &["--once"]));
}
