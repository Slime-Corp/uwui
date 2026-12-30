//! The messages given hostile bytes: cut at each byte, damaged, random. They are read or refused: nothing
//! panics, and nothing is held for a length that is not there.
//!
//! `UWUI_X11_SEED=<seed> cargo test -p uwui-x11 --test hostile` replays the seed that a failure prints.

use std::mem::needs_drop;

use uwui_x11::protocol::{Event, composite, res, sync, xc_misc, xfixes, xproto};
use uwui_x11::wire::{Extensions, Numbers, Read, Reader};

#[macro_use]
mod common;

use common::shapes::shape;
use common::source::{Source, with_source};

/// How many messages of each type are cut, then damaged.
const MESSAGES: usize = 40;

/// How many damaged copies each has.
const DAMAGED: usize = 50;

/// The bytes that a value holds in memory, beside itself.
trait Held {
    fn held(&self) -> usize;
}

/// The types that hold bytes beside themselves.
const HOLDING: [&str; 5] = [
    "ClientIdValue",
    "QueryClientIdsReply",
    "Depth",
    "Screen",
    "Setup",
];

fn list<T>(values: &Vec<T>, held: impl Fn(&T) -> usize) -> usize {
    values.capacity() * size_of::<T>() + values.iter().map(held).sum::<usize>()
}

impl Held for xproto::Depth {
    fn held(&self) -> usize {
        list(&self.visuals, |_| 0)
    }
}

impl Held for xproto::Screen {
    fn held(&self) -> usize {
        list(&self.allowed_depths, Held::held)
    }
}

impl Held for xproto::Setup<'_> {
    fn held(&self) -> usize {
        list(&self.pixmap_formats, |_| 0) + list(&self.roots, Held::held)
    }
}

impl Held for res::ClientIdValue {
    fn held(&self) -> usize {
        list(&self.value, |_| 0)
    }
}

impl Held for res::QueryClientIdsReply {
    fn held(&self) -> usize {
        list(&self.ids, Held::held)
    }
}

/// The most that a list of `bytes` takes: twice its values, as a list grows, each of which is at the most
/// four times its bytes; and the room for four values that a list begins with.
fn is_little(held: usize, bytes: usize) -> bool {
    held <= bytes * 8 + 512
}

/// `bytes` with a few changes, of those that a reader takes for a count or a length.
fn damaged(bytes: &[u8], from: &mut Source<'_>) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for _ in 0..=from.below(4) {
        let at = from.below(bytes.len() + 1);
        match from.below(4) {
            0 => bytes.truncate(at),
            1 if at < bytes.len() => bytes[at] = from.number() as u8,
            2 if at + 4 <= bytes.len() => {
                let value = [0, 1, 0xff, 0xffff, 0x7fff_ffff, 0x8000_0000, u32::MAX][from.below(7)];
                bytes[at..at + 4].copy_from_slice(&value.to_ne_bytes());
            }
            _ => bytes.extend_from_slice(from.bytes(at.min(16))),
        }
    }
    bytes
}

#[test]
fn a_hostile_message_is_read_or_refused() {
    macro_rules! read {
        ($($module:ident::$name:ident,)*) => {
            with_source(|from| {$(
                let name = stringify!($name);
                let read = |bytes: &[u8]| $module::$name::read(&mut Reader::new(bytes)).is_ok();
                for _ in 0..MESSAGES {
                    let bytes = shape(name, from);
                    assert!(read(&bytes), "{name} is not in {bytes:?}");
                    for length in 0..bytes.len() {
                        read(&bytes[..length]);
                    }
                    for _ in 0..DAMAGED {
                        read(&damaged(&bytes, from));
                        let count = from.below(200);
                        read(from.bytes(count));
                    }
                }
            )*});
        };
    }
    every_read!(read);
}

#[test]
fn a_message_holds_no_more_than_a_small_multiple_of_its_bytes() {
    macro_rules! measured {
        ($($module:ident::$name:ident)*) => {
            with_source(|from| {$(
                for _ in 0..MESSAGES * DAMAGED {
                    let bytes = damaged(&shape(stringify!($name), from), from);
                    let Ok(value) = $module::$name::read(&mut Reader::new(&bytes)) else {
                        continue;
                    };
                    let held = value.held();
                    assert!(is_little(held, bytes.len()), "{held} bytes for {bytes:?}");
                }
            )*});
            assert_eq!([$(stringify!($name)),*], HOLDING);
        };
    }
    measured! {
        res::ClientIdValue res::QueryClientIdsReply xproto::Depth xproto::Screen xproto::Setup
    }
}

/// The others need nothing measured: what needs no drop holds nothing beside itself.
#[test]
fn every_type_that_holds_memory_is_measured() {
    macro_rules! holding {
        ($($module:ident::$name:ident,)*) => {$(
            let name = stringify!($name);
            assert_eq!(needs_drop::<$module::$name>(), HOLDING.contains(&name), "{name}");
        )*};
    }
    every_read!(holding);
}

/// A count that says more than there is, in the largest message that a reader may be given.
#[test]
fn a_false_count_takes_no_memory_before_it_is_refused() {
    let mut reply = vec![0; 1 << 20];
    reply[8..12].copy_from_slice(&u32::MAX.to_ne_bytes());
    let read = res::QueryClientIdsReply::read(&mut Reader::new(&reply));
    assert!(read.is_err());
}

#[test]
fn any_packet_is_an_event_whatever_the_server_said_of_its_extensions() {
    with_source(|from| {
        for _ in 0..20_000 {
            let mut extensions = Extensions::default();
            for extension in [&sync::EXTENSION, &xfixes::EXTENSION] {
                let numbers = Numbers {
                    major_opcode: from.number() as u8,
                    first_event: from.number() as u8,
                    first_error: from.number() as u8,
                };
                extensions.set(extension, Some(numbers));
            }
            assert!(Event::read(from.bytes(32), &extensions).is_ok());
            let count = from.below(32);
            let _ = Event::read(from.bytes(count), &extensions);
        }
    });
}
