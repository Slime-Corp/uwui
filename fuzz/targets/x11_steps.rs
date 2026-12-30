//! What a program does and what its server sends, in any order, on a connection that is open.
#![no_main]

#[path = "../../crates/uwui-x11/tests/connection/fuzzed.rs"]
#[allow(dead_code)]
mod fuzzed;
#[path = "../../crates/uwui-x11/tests/connection/server.rs"]
#[allow(dead_code)]
mod server;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| fuzzed::steps(bytes));
