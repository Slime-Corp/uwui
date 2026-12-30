//! A message that is refused takes no memory for what it said and did not hold.
//!
//! Alone in its program, whose memory it measures: the most that Linux ever gave it, whether it was used or not.
#![cfg(target_os = "linux")]

use uwui_x11::connection::{Limits, Opening, Progress};
use uwui_x11::protocol::{res, xproto};
use uwui_x11::wire::{Read, Reader};

/// What Linux says of this program's memory under `name`, in KiB.
fn memory(name: &str) -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("Linux says it");
    let line = status.lines().find_map(|line| line.strip_prefix(name));
    let number = line.and_then(|line| line.split_whitespace().next());
    number
        .and_then(|number| number.parse().ok())
        .expect("Linux says it in KiB")
}

/// What a server says of itself: 40 bytes, that it takes requests of the usual length, and ids.
const SETUP: [u8; 40] = {
    let mut setup = [0; 40];
    setup[0] = 1;
    // The rest is 8 units long, in either order of the bytes.
    (setup[6], setup[7]) = if cfg!(target_endian = "big") {
        (0, 8)
    } else {
        (8, 0)
    };
    // A base and a mask that share no bit, in either order.
    (setup[12], setup[15]) = (0x40, 0x40);
    (setup[16], setup[26], setup[27]) = (0x0f, 0xff, 0xff);
    setup
};

/// The most memory that this program was ever given.
const MOST: &str = "VmPeak:";

#[test]
fn a_false_count_takes_no_memory() {
    const BYTES: usize = 1 << 20;
    let mut reply = vec![0; BYTES];
    let mut setup = vec![0; BYTES];
    // Said to hold as many clients as there are bytes, the most that is not refused at once; and 255 screens,
    // the first of which has 255 depths, the first of which has 65,535 visuals.
    let clients = (BYTES - 32) as u32;
    reply[8..12].copy_from_slice(&clients.to_ne_bytes());
    // The first client has a length that goes past the end.
    reply[40..44].copy_from_slice(&u32::MAX.to_ne_bytes());
    setup[28] = 0xff;
    setup[40 + 39] = 0xff;
    setup[80 + 2..80 + 4].copy_from_slice(&[0xff; 2]);
    setup.truncate(4096);

    // The program had more as it started than it has now: that is taken again, or it would hide as much.
    let gap = (memory(MOST) - memory("VmSize:")) * 1024;
    let filled = std::hint::black_box(Vec::<u8>::with_capacity(gap));

    let before = memory(MOST);
    assert!(res::QueryClientIdsReply::read(&mut Reader::new(&reply)).is_err());
    assert!(xproto::Setup::read(&mut Reader::new(&setup)).is_err());
    // An answer of nearly 16 MiB, the most that a connection waits for, of which 32 bytes came.
    let mut said = vec![0; 32];
    said[0] = 1;
    said[2..4].copy_from_slice(&1_u16.to_ne_bytes());
    said[4..8].copy_from_slice(&((16_u32 << 20) / 4 - 8).to_ne_bytes());
    let mut opening = Opening::new(b"", b"", &[], Limits::default()).unwrap();
    opening.receive(&SETUP).unwrap();
    opening.receive(&said).unwrap();
    assert!(matches!(opening.advance(), Ok(Progress::Waiting(_))));
    let taken = memory(MOST) - before;
    drop(filled);
    assert!(taken < 1024, "{taken} KiB for lists that are not there");
}
