//! uwui-x11's messages beside x11rb's, on random values: each request writes the bytes that x11rb reads and
//! writes itself, and each reply, event and structure holds what x11rb reads in the same bytes.
//!
//! Every message that uwui-x11's generator wrote is there: a new one does not build until it is judged.
//!
//! The values come from a seed, new at each run, printed when a case fails:
//! `UWUI_X11_SEED=<seed> cargo test --manifest-path references/x11/Cargo.toml` replays it.

#[macro_use]
#[path = "../../../../crates/uwui-x11/tests/common/mod.rs"]
mod common;
mod differences;
mod events;
mod numbers;
mod pairs;
mod random;
mod read;
mod requests;
mod theirs;

use uwui_x11::protocol as ours;
