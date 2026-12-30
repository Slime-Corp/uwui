//! Windows' settings outlive the thread of the program that held COM's multithreaded apartment as they loaded.
//!
//! In a program of its own: whatever loads the Windows Runtime without an apartment keeps one up for the whole program, the
//! crate's other tests among them.
#![cfg(windows)]
#![expect(unsafe_code, reason = "calls of COM")]

use std::thread;
use std::time::{Duration, Instant};

use uwui_system_preferences::Reader;
use windows::Win32::System::Com::{
    APTTYPE, APTTYPEQUALIFIER, COINIT_MULTITHREADED, CoGetApartmentType, CoInitializeEx,
    CoUninitialize,
};
use windows::core::Result;

/// A reader, once it read Windows' settings.
fn read() -> Reader {
    let mut reader = Reader::start(None);
    let end = Instant::now() + Duration::from_secs(20);
    while !reader.read() {
        assert!(Instant::now() < end, "Windows does not give its settings");
        thread::sleep(Duration::from_millis(1));
    }
    reader
}

/// Whether this thread, which never asked for an apartment, is in the multithreaded one: it is as long as the program has it.
fn apartment() -> Result<()> {
    let (mut kind, mut qualifier) = (APTTYPE::default(), APTTYPEQUALIFIER::default());
    // SAFETY: both places live during the call, which any thread may make.
    unsafe { CoGetApartmentType(&raw mut kind, &raw mut qualifier) }
}

#[test]
fn the_settings_apartment_stays_once_the_thread_that_held_it_left() {
    assert!(
        apartment().is_err(),
        "an apartment before any was asked for"
    );
    let first = thread::spawn(|| {
        // SAFETY: the thread is new, and leaves the apartment below. It makes no object of its own there; the reader answers for
        // the reader's, which is what the test asks.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .expect("the apartment");
        let reader = read();
        // SAFETY: once for the call above, on its thread.
        unsafe { CoUninitialize() };
        reader
    })
    .join()
    .expect("the thread that holds the apartment");
    apartment().expect("the apartment that the settings live in");
    // Every setting is read again, by what the first reader left loaded.
    let second = read();
    assert_eq!(second.known(), first.known());
}
