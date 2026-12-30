//! All that a server sends to a client that connects, then asks.
#![no_main]

#[path = "../../crates/uwui-x11/tests/connection/fuzzed.rs"]
#[allow(dead_code)]
mod fuzzed;
#[path = "../../crates/uwui-x11/tests/connection/server.rs"]
#[allow(dead_code)]
mod server;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| fuzzed::stream(bytes));
