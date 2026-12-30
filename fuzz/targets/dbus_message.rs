//! One message of D-Bus, as a hostile program or a hostile bus sends it.
#![no_main]

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| uwui_dbus::fuzzing::message(bytes));
