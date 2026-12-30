//! A message that is refused takes no memory for what it said and did not hold.
//!
//! Alone in its program, whose memory it measures: the most that Linux ever gave it, whether it was used or not.
#![cfg(target_os = "linux")]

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
    let taken = memory(MOST) - before;
    drop(filled);
    assert!(taken < 1024, "{taken} KiB for lists that are not there");
}
