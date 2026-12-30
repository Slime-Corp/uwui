//! uwui's client of D-Bus, by which the programs of a Linux desktop speak to each other and to the system.
//!
//! A [`Connection`] sends and receives [`Message`]s through a bus, found by its [`Address`]. It never waits, runs no
//! thread and sets no timer: its owner watches its socket in its own loop. What a message holds is written and read as
//! types of Rust ([`Type`]), whose signature follows from them; a value whose type is known only once it comes is a
//! [`Variant`].
//!
//! ```no_run
//! use uwui_dbus::{Address, BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Connection, Descriptors, Message};
//!
//! # fn wait_for(connection: &Connection) {}
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let mut bus = Connection::connect(&Address::session()?, Descriptors::Refused)?;
//! let body = Body::new(("org.freedesktop.portal.Desktop",))?;
//! let call = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "NameHasOwner", body);
//! let serial = bus.send(&call)?;
//! loop {
//!     bus.flush()?;
//!     // In a program, its own loop, which watches the socket: for writing too, if `bus.wants_write()`.
//!     wait_for(&bus);
//!     for message in bus.read()? {
//!         // Any program may name this serial: the bus writes who did.
//!         let from_bus = message.sender.as_deref() == Some(BUS_NAME);
//!         if from_bus && message.reply_serial == Some(serial) {
//!             let (is_there,): (bool,) = message.body()?;
//!             println!("the portals are there: {is_there}");
//!             return Ok(());
//!         }
//!     }
//! }
//! # }
//! ```
//!
//! # What comes from a bus is not trusted
//!
//! Any program of the session may send to another. What is malformed gives an error, never a panic, and one message costs
//! what its bounds say:
//!
//! - a message holds [`MAX_MESSAGE`], 4 MiB, at most; past it, the stream is not followed, and the connection fails;
//! - its header holds 64 KiB at most: a longer one is left out, and logged;
//! - a body holds 262,144 values at most, so that small ones in a long list take some 20 MiB at the very most, not
//!   hundreds;
//! - a message brings 64 file descriptors at most, each given with its own message, and closed when nobody takes it;
//! - [`Connection::read`] reads 1 MiB at a time, and 8 MiB at most wait to be written ([`MAX_UNSENT`]).
//!
//! # What it leaves out
//!
//! It sends no file descriptor, listens for no connection, and starts no bus. It keeps no table of calls: a program
//! matches each reply to its call by its serial and its sender.
//!
//! On other systems than Linux, the crate is empty.
#![cfg(target_os = "linux")]
// A public enumeration may gain cases without breaking a program; one closed by nature says why it is not marked.
#![warn(clippy::exhaustive_enums)]

mod address;
mod connection;
mod descriptors;
#[cfg(any(test, fuzzing))]
pub mod fuzzing;
mod message;
mod names;
mod value;
mod wire;

#[cfg(test)]
mod tests;

pub use address::{Address, AddressError};
pub use connection::{Connection, ConnectionError, Descriptors, MAX_UNSENT};
pub use message::{
    ALLOW_INTERACTIVE_AUTHORIZATION, Body, Kind, MAX_MESSAGE, Message, MessageError, NO_AUTO_START,
    NO_REPLY_EXPECTED,
};
pub use value::{Arguments, Descriptor, FromBus, Key, ObjectPath, ToBus, Type, Variant};

/// The bus itself, among the names that it holds.
pub const BUS_NAME: &str = "org.freedesktop.DBus";

/// The object by which the bus answers.
pub const BUS_PATH: &str = "/org/freedesktop/DBus";

/// The interface of the bus: `RequestName`, `AddMatch`, `NameOwnerChanged`.
pub const BUS_INTERFACE: &str = "org.freedesktop.DBus";
