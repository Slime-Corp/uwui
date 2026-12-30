//! What a client reads: replies, events and the structures that they hold.

use uwui_x11::wire::{Read, Reader, Write};
use x11rb_protocol::x11_utils::{Serialize, TryParse};

use crate::common::shapes::shape;
use crate::common::source::{Source, with_source};
use crate::pairs::Same;
use crate::random::CASES;
use crate::{ours, theirs};

const EVENTS: [&str; 17] = [
    "AlarmNotify",
    "CirculateNotify",
    "CirculateRequest",
    "ClientMessage",
    "ConfigureNotify",
    "ConfigureRequest",
    "CreateNotify",
    "DestroyNotify",
    "KeymapNotify",
    "MapNotify",
    "MapRequest",
    "PropertyNotify",
    "ReparentNotify",
    "SelectionClear",
    "SelectionNotify",
    "SelectionRequest",
    "UnmapNotify",
];

/// Whether x11rb takes these bytes for a whole packet, which it looks at in each type, and uwui-x11 in its
/// connection.
fn is_whole(name: &str, bytes: &[u8]) -> bool {
    let length = |at: usize| u32::from_ne_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    if name.ends_with("Reply") {
        bytes.len() >= 32 && bytes[0] == 1 && bytes.len() >= 32 + length(4) * 4
    } else if EVENTS.contains(&name) {
        bytes.len() >= 32
    } else {
        true
    }
}

/// Reads the same bytes with both.
fn judge<'b, O, T>(name: &str, bytes: &'b [u8]) -> bool
where
    O: Read<'b> + Same<T> + std::fmt::Debug,
    T: TryParse + std::fmt::Debug,
{
    let ours = O::read(&mut Reader::new(bytes));
    match (ours, T::try_parse(bytes)) {
        (Ok(ours), Ok((theirs, _))) => {
            assert!(
                ours.same(&theirs),
                "{name}: {ours:?} is not {theirs:?} in {bytes:?}"
            );
            true
        }
        (Err(_), Err(_)) => false,
        (Err(_), Ok((theirs, _))) => panic!("{name}: {theirs:?} is refused in {bytes:?}"),
        (Ok(ours), Err(_)) => {
            // The last padding may be left out.
            let mut padded = bytes.to_vec();
            padded.extend([0; 3]);
            assert!(
                !is_whole(name, bytes)
                    || T::try_parse(&padded).is_ok_and(|(theirs, _)| ours.same(&theirs)),
                "{name}: {ours:?} is read in {bytes:?}"
            );
            false
        }
    }
}

/// Bytes that are nearly a message.
fn damaged(mut bytes: Vec<u8>, from: &mut Source<'_>) -> Vec<u8> {
    for _ in 0..=from.below(3) {
        let at = from.below(bytes.len().max(1));
        match from.below(3) {
            0 => bytes.truncate(at),
            1 if at < bytes.len() => bytes[at] = from.number() as u8,
            _ => bytes.extend_from_slice(from.bytes(at.min(8))),
        }
    }
    bytes
}

#[test]
fn every_message_holds_what_x11rb_reads() {
    macro_rules! read {
        ($($module:ident::$name:ident,)*) => {
            with_source(|from| {$(
                let name = stringify!($name);
                for _ in 0..CASES {
                    let bytes = shape(name, from);
                    let read = judge::<ours::$module::$name, theirs::$module::$name>(name, &bytes);
                    assert!(read, "{name} is not in {bytes:?}");
                    let bytes = damaged(bytes, from);
                    judge::<ours::$module::$name, theirs::$module::$name>(name, &bytes);
                }
            )*});
        };
    }
    every_read!(read);
}

#[test]
fn every_structure_writes_the_bytes_that_x11rb_writes() {
    macro_rules! rewrite {
        ($($module:ident::$name:ident)*) => {
            with_source(|from| {$(
                for _ in 0..CASES {
                    let bytes = shape(stringify!($name), from);
                    let ours = ours::$module::$name::read(&mut Reader::new(&bytes)).unwrap();
                    let (theirs, _) = theirs::$module::$name::try_parse(&bytes).unwrap();
                    let mut written = Vec::new();
                    ours.write(&mut written).unwrap();
                    assert_eq!(written, theirs.serialize(), "{ours:?}");
                }
            )*});
        };
    }
    rewrite! {
        res::ClientIdSpec res::ClientIdValue sync::Int64 xproto::Depth xproto::Format xproto::Screen
        xproto::Setup xproto::SetupAuthenticate xproto::SetupFailed xproto::SetupRequest xproto::Visualtype
    }
}
