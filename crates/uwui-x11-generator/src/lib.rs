//! Writes uwui-x11's code of X11's messages from the protocol's official descriptions, the XML files of
//! xcb-proto.
//!
//! [`read`] reads a description and refuses one that it does not understand whole, [`Library`] checks what
//! several say of one another, and [`write()`] gives the Rust code of the messages [chosen](CHOSEN). The program
//! writes the files of `crates/uwui-x11/src/protocol/`, and this crate's tests refuse that they differ from the
//! descriptions.
//!
//! A tool: no program holds it.

#![warn(clippy::exhaustive_enums)]

mod library;
mod model;
mod names;
mod official;
mod read;
mod write;

pub use library::{Found, Library, Plain};
pub use model::{
    Case, Declared, Description, Error, Event, Expression, Meaning, Meant, Member, Members,
    Operator, Padding, Request, Type,
};
pub use official::{CHOSEN, FOLDER, generate, library};
pub use read::read;
pub use write::{Chosen, write};
