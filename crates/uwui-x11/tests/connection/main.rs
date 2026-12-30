//! A connection beside a server that the tests play: a true one, then one that lies.
//!
//! `references/x11` holds it beside x11rb's, both given a real server.

mod exchange;
mod fuzzed;
mod lies;
mod opening;
mod server;
#[path = "../common/source.rs"]
mod source;
