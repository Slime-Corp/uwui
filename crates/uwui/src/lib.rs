#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program;
// one closed by nature says why it is not marked (docs/rules/errors.md).
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

pub mod action;
#[cfg(feature = "unstable-agents")]
pub mod agents;
pub mod behaviour;
pub mod clock;
pub mod declaration;
pub mod display;
pub mod dock;
mod document;
mod drops;
pub mod host;
mod layout;
pub mod live;
mod one_line;
mod paint;
pub mod problem;
mod rect;
pub mod shortcuts;
pub mod signals;
pub mod style;
pub mod tasks;
pub mod text;
pub mod theme;
pub mod tree;
#[cfg(test)]
mod verdicts_tests;
#[cfg(test)]
mod versions_tests;

pub use document::{DocumentError, DocumentErrors};
pub use rect::Rect;
/// The colors that an interface draws, the input, the times and the preferences that a host gives,
/// and the words of a window, held by the crate `uwui-types`, below uwui and its desktop host's
/// platform layer.
pub use uwui_types::{color, input, preferences, time, window};
