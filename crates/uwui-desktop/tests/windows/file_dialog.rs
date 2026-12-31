//! The example's menu *File*: Windows' own window that chooses a file stands over the example's, owned by it, and goes with it.

use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, FindWindowExW, GW_OWNER, GetDlgItem, GetWindow, IDCANCEL, IsWindow, IsWindowVisible,
    PostMessageW,
};
use windows_sys::w;

use super::{Example, SETTLE, click, move_mouse, on_client, window_of};
use crate::common::agents;

/// The window that chooses a file, once it shows.
fn chooser() -> HWND {
    let deadline = Instant::now() + SETTLE;
    loop {
        let none = std::ptr::null_mut();
        // SAFETY: constant texts, ended by a null: the class of Windows' dialogs, and the title that the example gives.
        let found = unsafe { FindWindowExW(none, none, w!("#32770"), w!("Open a file")) };
        // SAFETY: a window that Windows named, or one that went, which the call refuses.
        if !found.is_null() && unsafe { IsWindowVisible(found) } != 0 {
            return found;
        }
        assert!(
            Instant::now() < deadline,
            "Windows shows no window that chooses a file"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

impl Example {
    /// The person opens the menu *File* of `window` and presses *Open…*.
    fn asks_for_a_file(&mut self, window: HWND) {
        for path in ["main/window/bar/file", "file menu/items/open"] {
            let at = agents::enabled(path, || self.place(path));
            move_mouse(on_client(window, at));
            std::thread::sleep(Duration::from_millis(100));
            click();
        }
        let told = self.lines.recv_timeout(Duration::from_secs(10));
        assert_eq!(told.as_deref(), Ok("choosing a file"));
    }
}

#[test]
fn windows_own_window_that_chooses_a_file_stands_over_the_examples_and_goes_with_it() {
    let mut example = Example::start("file-dialog", &["--commands"]);
    let window = window_of(example.pid());
    if let Err(error) = example.settled() {
        panic!("the example is not still after its start: {error}");
    }
    example.asks_for_a_file(window);
    let shown = chooser();
    // SAFETY: a live window, for this call and the next.
    let owner = unsafe { GetWindow(shown, GW_OWNER) };
    assert_eq!(owner, window, "the example's window owns it");
    // Given up by its button, pressed again until it is whole enough to take it.
    let deadline = Instant::now() + SETTLE;
    let told = loop {
        // SAFETY: the window, or one that went, which each call refuses.
        unsafe { PostMessageW(GetDlgItem(shown, IDCANCEL), BM_CLICK, 0, 0) };
        if let Ok(told) = example.lines.recv_timeout(Duration::from_secs(1)) {
            break told;
        }
        assert!(Instant::now() < deadline, "its button does nothing");
    };
    assert_eq!(told, "chose nothing");

    // Another window keeps the program: the first takes with it the one that stands on it.
    example.asks_for_a_file(window);
    let shown = chooser();
    example.command("window", "opened window 1");
    example.command("close 0", "closing window 0");
    let mut lines = [(); 2].map(|()| {
        let told = example.lines.recv_timeout(Duration::from_secs(10));
        told.expect("a window closes")
    });
    lines.sort();
    assert_eq!(lines, ["chose nothing", "window 0 closed"]);
    // SAFETY: the call takes any handle.
    assert_eq!(
        unsafe { IsWindow(shown) },
        0,
        "it went with the example's window"
    );
    example.close();
    let (success, rest) = example.ended();
    assert!(success, "{rest:?}");
    println!("file dialog: over its window, closed with it");
}
