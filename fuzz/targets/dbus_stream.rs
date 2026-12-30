//! What a hostile bus sends on a connection, from its first answer on.
#![no_main]

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| uwui_dbus::fuzzing::stream(bytes));
