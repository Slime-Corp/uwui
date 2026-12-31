//! Windows' own windows, on the desktop of the machine that runs the tests, answered in the person's place.

use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use std::time::{Duration, Instant};

use uwui_system::Identity;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetDlgCtrlID, GetDlgItem, GetWindowTextW, IDCANCEL, IDOK,
    IsWindowVisible, PostMessageW, SendMessageW, WM_COMMAND, WM_SETTEXT,
};
use windows::core::{HSTRING, w};

use super::*;
use crate::Answer;

/// Far above what a cold machine takes to show such a window: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long a window has to answer a press before it is pressed again: it takes none until it is whole.
const ANSWER: Duration = Duration::from_secs(1);

/// The field of the name in a window that opens files, and in one that opens a folder, as Windows numbers them.
const FILES: i32 = 1148;
const FOLDER: i32 = 1152;

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Answers the window titled `title` until `answer` comes: writes `text` in its field, if it is to, then presses `button`.
fn play<T>(
    title: &str,
    text: Option<(i32, &str)>,
    button: i32,
    answer: Answer<T>,
) -> std::result::Result<Option<T>, FileDialogError> {
    let title = HSTRING::from(title);
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut answer = pin!(answer);
    let limit = Instant::now() + PATIENCE;
    let mut pressed: Option<Instant> = None;
    loop {
        if let Poll::Ready(given) = answer.as_mut().poll(&mut Context::from_waker(&waker)) {
            return given;
        }
        assert!(
            Instant::now() < limit,
            "{title}: no answer; pressed: {pressed:?}"
        );
        if pressed.is_none_or(|at| at.elapsed() > ANSWER) && press(&title, text, button) {
            pressed = Some(Instant::now());
        }
        thread::park_timeout(Duration::from_millis(50));
    }
}

/// Whether the window was there to be answered.
#[expect(unsafe_code, reason = "calls of Win32")]
fn press(title: &HSTRING, text: Option<(i32, &str)>, button: i32) -> bool {
    let mut last = None;
    // SAFETY: these take a window of this process's, or one that went, which they refuse; each text outlives its call.
    while let Ok(window) = unsafe { FindWindowExW(None, last, w!("#32770"), title) } {
        last = Some(window);
        // SAFETY: as above.
        if !unsafe { IsWindowVisible(window) }.as_bool() {
            continue;
        }
        if let Some((number, text)) = text {
            // SAFETY: as above.
            let field = unsafe { GetDlgItem(Some(window), number) }.ok();
            let Some(field) = field.and_then(edit) else {
                println!(
                    "no field {number} in a window that holds {:?}",
                    inside(window)
                );
                continue;
            };
            let text = HSTRING::from(text);
            let text = LPARAM(text.as_ptr() as isize);
            // SAFETY: as above.
            unsafe { SendMessageW(field, WM_SETTEXT, None, Some(text)) };
        }
        let button = WPARAM(usize::try_from(button).expect("a button's number"));
        // SAFETY: as above.
        return unsafe { PostMessageW(Some(window), WM_COMMAND, button, LPARAM(0)) }.is_ok();
    }
    false
}

/// The number, the class and the text of all that `window` holds.
#[expect(unsafe_code, reason = "calls of Win32")]
fn inside(window: HWND) -> Vec<(i32, String, String)> {
    let mut found = Vec::new();
    let mut child = None;
    // SAFETY: as in `press`.
    while let Ok(next) = unsafe { FindWindowExW(Some(window), child, None, None) } {
        child = Some(next);
        let (mut class, mut text) = ([0; 64], [0; 64]);
        // SAFETY: as above; what is written is cut to the length of each.
        let (number, class_length, text_length) = unsafe {
            (
                GetDlgCtrlID(next),
                GetClassNameW(next, &mut class),
                GetWindowTextW(next, &mut text),
            )
        };
        let read = |text: &[u16], length| {
            String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or_default()])
        };
        found.push((number, read(&class, class_length), read(&text, text_length)));
        found.extend(inside(next));
    }
    found
}

/// The field in which one writes, `control` or within it.
#[expect(unsafe_code, reason = "calls of Win32")]
fn edit(control: HWND) -> Option<HWND> {
    let mut class = [0; 32];
    // SAFETY: as above; the name is cut to the length of `class`.
    let length = unsafe { GetClassNameW(control, &mut class) };
    let class = &class[..usize::try_from(length).ok()?];
    if String::from_utf16_lossy(class) == "Edit" {
        return Some(control);
    }
    let mut child = None;
    loop {
        // SAFETY: as above.
        child = Some(unsafe { FindWindowExW(Some(control), child, None, None) }.ok()?);
        if let Some(found) = child.and_then(edit) {
            return Some(found);
        }
    }
}

fn system() -> System {
    System::new(Identity::new("org.example.Notes").expect("an identity"))
}

/// A folder of the test's own, with two files.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("uwui-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).expect("a folder");
    for file in ["one.txt", "été.txt"] {
        std::fs::write(folder.join(file), "").expect("a file");
    }
    // Without the short names that a path to the temporary folder may hold.
    std::fs::canonicalize(&folder).expect("its path")
}

/// The name of `file`, which stands in `folder`.
fn name_in(folder: &Path, file: &Path) -> String {
    let parent = std::fs::canonicalize(file.parent().expect("a folder")).expect("its path");
    assert_eq!(parent, folder);
    file.file_name()
        .and_then(OsStr::to_str)
        .expect("a name")
        .to_owned()
}

/// `folder` as the shell takes it, without the prefix that Rust's canonical paths have.
fn plain(folder: &Path) -> String {
    let text = folder.to_str().expect("a text");
    text.strip_prefix(r"\\?\").unwrap_or(text).to_owned()
}

#[test]
fn files_are_chosen_in_windows_own_window() {
    let folder = folder("open");
    let system = system();
    let current = std::env::current_dir().expect("a folder");
    let dialog = |title: &str| FileDialog::new().title(title).folder(plain(&folder));

    let answer = dialog("uwui opens one").open(&system);
    let file = play("uwui opens one", Some((FILES, "one.txt")), IDOK.0, answer);
    let file = file.expect("an answer").expect("a file");
    assert_eq!(name_in(&folder, &file), "one.txt");

    let answer = dialog("uwui opens several").open_several(&system);
    let files = play(
        "uwui opens several",
        Some((FILES, "\"one.txt\" \"été.txt\"")),
        IDOK.0,
        answer,
    );
    let mut names: Vec<String> = files
        .expect("an answer")
        .expect("files")
        .iter()
        .map(|file| name_in(&folder, file))
        .collect();
    names.sort();
    assert_eq!(names, ["one.txt", "été.txt"]);

    let answer = dialog("uwui opens a folder").open_folder(&system);
    let path = plain(&folder);
    let chosen = play("uwui opens a folder", Some((FOLDER, &path)), IDOK.0, answer);
    let chosen = chosen.expect("an answer").expect("a folder");
    assert_eq!(std::fs::canonicalize(chosen).expect("its path"), folder);
    assert_eq!(std::env::current_dir().expect("a folder"), current);
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// The folder and the name are those that the program gave: nothing is written in the window.
#[test]
fn a_name_to_save_under_is_proposed_in_the_folder_given() {
    let folder = folder("save");
    let answer = FileDialog::new()
        .title("uwui saves")
        .folder(plain(&folder))
        .save(&system(), "../a:b %TEMP%.txt");
    let file = play("uwui saves", None, IDOK.0, answer);
    let file = file.expect("an answer").expect("a file");
    assert_eq!(name_in(&folder, &file), "a_b _TEMP_.txt");
    assert!(!file.exists(), "nothing is written");
    std::fs::remove_dir_all(&folder).expect("removed");
}

#[test]
fn a_window_closed_gives_no_file() {
    let answer = FileDialog::new().title("uwui is refused").open(&system());
    let file = play("uwui is refused", None, IDCANCEL.0, answer);
    assert!(matches!(file, Ok(None)), "{file:?}");
}
