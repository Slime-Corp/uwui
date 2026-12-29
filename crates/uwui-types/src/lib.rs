#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program;
// one closed by nature says why it is not marked (docs/rules/errors.md).
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

pub mod color;
pub mod input;
pub mod preferences;
pub mod time;
pub mod window;
