//! Damaged and random bytes: an error, never a panic. The random ones come from a seed, new at each run, printed when a
//! case fails: `UWUI_DBUS_SEED=<seed> cargo test -p uwui-dbus` replays it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use std::os::fd::AsFd;

use super::descriptors::{Pipe, becomes_closed, naming, send_with};
use super::messages::call_with_children;
use super::streams::beginning_of_a_long_signal;
use super::*;
use crate::{Address, Variant, fuzzing};

#[path = "../../../uwui-kdl/tests/common/damage.rs"]
mod damage;

#[test]
fn a_damaged_message_is_refused_or_read_never_panicking() {
    damage::damage(&call_with_children().encode(5).unwrap(), fuzzing::message);
}

#[test]
fn a_damaged_variant_is_refused_or_read_never_panicking() {
    let picture = (1_i32, 2_i32, vec![0_u8; 8]);
    let body = Body::new((Variant::new(vec![(1_u8, Variant::new((picture, "é")))]),)).unwrap();
    let bytes = Message::signal("/a", "a.b", "c", body).encode(5).unwrap();
    damage::damage(&bytes, fuzzing::message);
}

#[test]
fn a_damaged_stream_reads_alike_whole_and_in_pieces() {
    let mut stream = b"\x05OK 0a\r\nAGREE_UNIX_FD\r\n".to_vec();
    stream.extend(signal_bytes(2, 3));
    stream.extend(signal_bytes(3, 3));
    damage::damage(&stream, fuzzing::stream);
}

#[test]
fn a_damaged_address_is_refused_or_read_never_panicking() {
    let address = b"tcp:host=a,port=1;unix:path=/a%20b,guid=0a;unix:abstract=c";
    damage::damage(address, |bytes| {
        String::from_utf8_lossy(bytes).parse::<Address>().is_ok()
    });
}

/// How long each random test is given.
const BUDGET: Duration = Duration::from_secs(2);

/// The seed of a random test, and its numbers: they look random, and are the same for the same seed.
fn random() -> (u64, impl FnMut(usize) -> usize) {
    let seed = std::env::var("UWUI_DBUS_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(1, |time| time.as_nanos() as u64)
        })
        | 1;
    // Xorshift.
    let mut state = seed;
    let next = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    (seed, next)
}

/// Random fields and bodies within a frame that holds, so that each reaches what reads them.
#[test]
fn random_messages_never_make_it_panic() {
    let (seed, mut next) = random();
    // What a message is made of, which reads far more often than random bytes do.
    const PIECES: [&[u8]; 20] = [
        b"\0",
        b"\0\0",
        b"\0\0\0\0",
        b"\x01",
        b"\x01\0\0\0",
        b"\x08\0\0\0",
        b"\xff",
        b"\x01s\0",
        b"\x01v\0",
        b"\x01g\0",
        b"\x01o\0",
        b"\x01u\0",
        b"\x01h\0",
        b"\x02ay\0",
        b"\x02av\0",
        b"\x05a{sv}\0",
        b"\x04(su)\0",
        b"/a",
        b"a.b",
        b"\x03",
    ];
    let start = Instant::now();
    while start.elapsed() < BUDGET {
        let order = b"lB"[next(2)];
        let mut bytes = vec![
            order,
            next(6) as u8,
            0,
            1,
            0,
            0,
            0,
            0,
            7,
            0,
            0,
            7,
            0,
            0,
            0,
            next(64) as u8,
        ];
        for _ in 0..next(40) {
            bytes.extend(PIECES[next(PIECES.len())]);
        }
        if catch_unwind(AssertUnwindSafe(|| fuzzing::message(&bytes))).is_err() {
            panic!("the reader failed on {bytes:?}, from the seed UWUI_DBUS_SEED={seed}");
        }
    }
}

/// Messages good, refused and too long, each with the right descriptors, too few or too many, cut anywhere and read at
/// any moment: each good one is given with its own, or none, and none is left open.
#[test]
fn random_streams_give_each_message_its_own_descriptors() {
    let (seed, mut next) = random();
    let start = Instant::now();
    while start.elapsed() < BUDGET {
        let mode = [Descriptors::Accepted, Descriptors::Refused][next(2)];
        let (mut connection, bus) = FakeBus::running(mode);
        let pipe = Pipe::new();
        let mut wanted = Vec::new();
        let mut given = Vec::new();
        let mut read = |connection: &mut Connection| {
            for message in connection.read().expect("a read") {
                given.push((message.serial, message.into_descriptors().len()));
            }
        };
        for serial in 2..20 {
            let announced = 1 + next(3);
            let mut bytes = naming(serial, announced as u32);
            let mut beside = next(4);
            match next(40) {
                0 => {
                    bytes = beginning_of_a_long_signal(serial, crate::MAX_MESSAGE);
                    bytes.resize(bytes.len() + crate::MAX_MESSAGE, 0);
                    wanted.push((serial, 0));
                }
                // Another version of the protocol, or another kind of message.
                1..=8 => bytes[3] = 2,
                9..=16 => bytes[1] = 9,
                17..=24 => {
                    (bytes, beside) = (signal_bytes(serial, next(300)), 0);
                    wanted.push((serial, 0));
                }
                _ => {
                    let own = beside == announced && mode == Descriptors::Accepted;
                    wanted.push((serial, if own { announced } else { 0 }));
                }
            }
            let mut rest = bytes.as_slice();
            while !rest.is_empty() {
                let (piece, after) = rest.split_at(match next(3) {
                    0 => 1 + next(rest.len().min(100)),
                    // Less than a socket holds, since nobody reads while this writes.
                    _ => rest.len().min(50_000),
                });
                send_with(&bus.stream, piece, &vec![pipe.given.as_fd(); beside]);
                (rest, beside) = (after, 0);
                if piece.len() > 1000 || next(3) == 0 {
                    read(&mut connection);
                }
            }
        }
        // The last bytes are in the socket: a read or a few take them.
        for _ in 0..20 {
            read(&mut connection);
        }
        assert_eq!(
            given, wanted,
            "{mode:?}, from the seed UWUI_DBUS_SEED={seed}"
        );
        let Pipe { given, other } = pipe;
        drop(given);
        assert!(
            becomes_closed(&other),
            "a descriptor stays open, from the seed UWUI_DBUS_SEED={seed}"
        );
    }
}

/// What the fuzz targets begin with, and what once broke them.
#[test]
fn the_fuzz_targets_seeds_break_nothing() {
    let seeds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds");
    let run_all = |target: &str, run: fn(&[u8])| {
        let mut count = 0;
        for entry in std::fs::read_dir(seeds.join(target)).expect("the target's seeds") {
            run(&std::fs::read(entry.expect("a seed").path()).expect("its bytes"));
            count += 1;
        }
        assert!(count > 0, "{target} has no seed");
    };
    run_all("dbus_message", fuzzing::message);
    run_all("dbus_stream", fuzzing::stream);
}
