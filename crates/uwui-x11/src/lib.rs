//! X11, a client's side: its messages, written as bytes and read back within limits, and the connection that gives
//! them an order, by a crate that depends on nothing and does no input or output.
//!
//! [`protocol`] holds each message as a type, by the description of the protocol that says it; [`wire`] says
//! how any of them is laid out; [`connection`] opens a connection, cuts what the server sends into messages and
//! knows which answer is which request's. The caller carries the bytes, over any stream.
//!
//! A message can be written and read without a connection:
//!
//! ```
//! use uwui_x11::protocol::xproto;
//! use uwui_x11::wire::{Read, Reader, Server, write_request};
//!
//! let mut to_send = Vec::new();
//! let request = xproto::InternAtom {
//!     only_if_exists: false,
//!     name: b"WM_S0",
//! };
//! write_request(&request, &Server::default(), &mut to_send)?;
//! assert_eq!(to_send.len(), 16);
//!
//! // What the server answers, a packet of 32 bytes: 1 says that it is an answer, and the atom is at the ninth.
//! let mut packet = [0; 32];
//! packet[0] = 1;
//! packet[8..12].copy_from_slice(&321_u32.to_ne_bytes());
//! let reply = xproto::InternAtomReply::read(&mut Reader::new(&packet))?;
//! assert_eq!(reply.atom, 321);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What a message holds is read, not judged: a number without a known meaning is kept, a window may not
//! exist, and what another client sent through the server may say anything. A message that does not hold what
//! it says is an error, [`Malformed`](wire::Malformed), never a panic, and takes no more memory than a small
//! multiple of its bytes.

#![warn(clippy::exhaustive_enums)]

pub mod connection;
pub mod protocol;
pub mod wire;
