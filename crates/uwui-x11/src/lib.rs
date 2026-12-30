//! X11's messages, a client's side: written as bytes and read back within limits, by a crate that depends on
//! nothing and does no input or output.
//!
//! [`protocol`] holds each message as a type, by the description of the protocol that says it; [`wire`] says
//! how any of them is laid out. Three things are left to the caller: carrying the bytes, cutting what the
//! server sends into packets, and knowing which reply answers which request.
//!
//! ```
//! use uwui_x11::protocol::xproto;
//! use uwui_x11::wire::{Extensions, Read, Reader, write_request};
//!
//! let mut to_send = Vec::new();
//! let request = xproto::InternAtom {
//!     only_if_exists: false,
//!     name: b"WM_S0",
//! };
//! write_request(&request, &Extensions::default(), &mut to_send)?;
//! assert_eq!(to_send.len(), 16);
//!
//! // What the server answers, a packet of 32 bytes: the atom's number is at the ninth.
//! let mut packet = [0; 32];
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

pub mod protocol;
pub mod wire;
