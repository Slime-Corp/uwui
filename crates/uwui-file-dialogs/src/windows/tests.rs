//! Windows' own windows, on the desktop of the machine that runs the tests, answered in the person's place.

use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use std::time::{Duration, Instant};

use uwui_system::{Identity, ParentWindow};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, FindWindowExW,
    GW_OWNER, GetClassNameW, GetDlgItem, GetWindow, IDCANCEL, IDOK, IsWindowVisible, MSG,
    PM_REMOVE, PeekMessageW, PostMessageW, SendMessageW, WM_SETTEXT, WS_OVERLAPPEDWINDOW,
    WS_VISIBLE,
};
use windows::core::{HSTRING, w};

use super::*;
use crate::{Answer, FileDialog};

/// Far above what a cold machine takes to show such a window: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long a window has to answer a press before it is pressed again: it takes none until it is whole.
const ANSWER: Duration = Duration::from_secs(1);

/// The field of the name in a window that opens files, as Windows numbers it.
const NAME: i32 = 1148;

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Answers the window titled `title` until `answer` comes: writes `text` in its field, if it is to, then presses `button`.
fn play<T>(
    title: &str,
    text: Option<&str>,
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
fn press(title: &HSTRING, text: Option<&str>, button: i32) -> bool {
    let mut last = None;
    // SAFETY: these take a window of this process's, or one that went, which they refuse; each text outlives its call.
    while let Ok(window) = unsafe { FindWindowExW(None, last, w!("#32770"), title) } {
        last = Some(window);
        // SAFETY: as above.
        if !unsafe { IsWindowVisible(window) }.as_bool() {
            continue;
        }
        if let Some(text) = text {
            // SAFETY: as above.
            let field = unsafe { GetDlgItem(Some(window), NAME) }.ok();
            let Some(field) = field.and_then(edit) else {
                continue;
            };
            let text = HSTRING::from(text);
            let text = LPARAM(text.as_ptr() as isize);
            // SAFETY: as above.
            unsafe { SendMessageW(field, WM_SETTEXT, None, Some(text)) };
        }
        // A click, and not the command that it sends: a window that opens a folder leaves that one without an answer.
        // SAFETY: as above.
        let Ok(button) = (unsafe { GetDlgItem(Some(window), button) }) else {
            continue;
        };
        // SAFETY: as above.
        return unsafe { PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0)) }.is_ok();
    }
    false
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

#[test]
fn a_canonical_folder_is_given_as_the_shell_reads_it() {
    for (folder, given) in [
        (r"\\?\C:\Users\été", r"C:\Users\été"),
        (r"\\?\UNC\server\share\été", r"\\server\share\été"),
        (r"C:\Users", r"C:\Users"),
        (r"\\server\share", r"\\server\share"),
        (r"\\?\Volume{1}\a", r"\\?\Volume{1}\a"),
    ] {
        assert_eq!(super::plain(Path::new(folder)), OsStr::new(given));
    }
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
    let file = play("uwui opens one", Some("one.txt"), IDOK.0, answer);
    let file = file.expect("an answer").expect("a file");
    assert_eq!(name_in(&folder, &file), "one.txt");

    let answer = dialog("uwui opens several").open_several(&system);
    let files = play(
        "uwui opens several",
        Some("\"one.txt\" \"été.txt\""),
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

    // The path as Rust gives it, which the shell does not read, and nothing written: the folder is the one that was given.
    let answer = FileDialog::new()
        .title("uwui opens a folder")
        .folder(&folder)
        .open_folder(&system);
    let chosen = play("uwui opens a folder", None, IDOK.0, answer);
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

/// A window of the program's own, on the test's thread.
#[expect(unsafe_code, reason = "calls of Win32")]
fn program_window() -> HWND {
    // SAFETY: a class that Windows itself registers, and texts that outlive the call.
    let window = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("uwui's own"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            400,
            300,
            None,
            None,
            None,
            None,
        )
    };
    window.expect("a window")
}

/// Reads what Windows sent this thread's windows: one that owns another's shares its input.
#[expect(unsafe_code, reason = "calls of Win32")]
fn pump() {
    let mut message = MSG::default();
    // SAFETY: a live structure, and the thread's own messages.
    unsafe {
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&raw const message);
        }
    }
}

/// What the test's thread, whose window owns the one that chooses, awaits while it answers both.
fn answered<T>(answer: Answer<T>) -> std::result::Result<Option<T>, FileDialogError> {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut answer = pin!(answer);
    let limit = Instant::now() + PATIENCE;
    loop {
        if let Poll::Ready(given) = answer.as_mut().poll(&mut Context::from_waker(&waker)) {
            return given;
        }
        assert!(Instant::now() < limit, "no answer");
        pump();
        thread::park_timeout(Duration::from_millis(20));
    }
}

/// The window titled `title` once it shows, with the one that owns it.
#[expect(unsafe_code, reason = "calls of Win32")]
fn owned(title: &str) -> (HWND, Option<HWND>) {
    let title = HSTRING::from(title);
    let limit = Instant::now() + PATIENCE;
    loop {
        pump();
        // SAFETY: texts that outlive the call.
        let found = unsafe { FindWindowExW(None, None, w!("#32770"), &title) };
        if let Ok(window) = found
            // SAFETY: a window of this process's, or one that went, which the call refuses.
            && unsafe { IsWindowVisible(window) }.as_bool()
        {
            // SAFETY: as above.
            return (window, unsafe { GetWindow(window, GW_OWNER) }.ok());
        }
        assert!(Instant::now() < limit, "no window");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_window_over_the_programs_is_owned_by_it_and_goes_with_it() {
    let system = system();
    let own = program_window();
    let window = ParentWindow::new();
    window.name(Some(WindowName::Handle(own.0 as isize)));
    let parent = window.parent();
    let answer = FileDialog::new()
        .title("uwui stands over")
        .over(&parent)
        .open(&system);
    let (shown, owner) = owned("uwui stands over");
    assert_eq!(owner, Some(own));
    // As the host does: the window goes, then its owner's hold of it.
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: the test's own window, on the thread that made it.
    unsafe { DestroyWindow(own) }.expect("destroyed");
    drop(window);
    let given = answered(answer);
    assert!(matches!(given, Ok(None)), "{given:?}");
    assert!(super::is_gone(shown), "it went with its owner");

    // One asked over a window that went, whose handle the host gave before.
    let window = ParentWindow::new();
    window.name(Some(WindowName::Handle(own.0 as isize)));
    let given = answered(FileDialog::new().over(&window.parent()).open(&system));
    assert!(matches!(given, Ok(None)), "{given:?}");
}
