//! What uwui-x11 does otherwise than x11rb, on purpose.

use uwui_x11::wire::{Malformed, Read, Reader};
use x11rb_protocol::x11_utils::TryParse;

use crate::{ours, theirs};

/// x11rb refuses a setup whose last padding is not there, though nothing it says is missing.
#[test]
fn the_last_padding_may_be_left_out() {
    let mut setup = [0; 41];
    // A vendor of one byte, no format and no screen.
    setup[24..26].copy_from_slice(&1_u16.to_ne_bytes());
    setup[40] = b'v';
    let ours = ours::xproto::Setup::read(&mut Reader::new(&setup)).unwrap();
    assert_eq!(ours.vendor, b"v");
    assert!(theirs::xproto::Setup::try_parse(&setup).is_err());
}

/// x11rb looks in each reply whether it is one and whole. uwui-x11 looks once, where packets are cut out of
/// what the server sends: a type reads what is its own.
#[test]
fn a_reply_reads_its_own_members_alone() {
    let mut reply = [0; 32];
    reply[8..12].copy_from_slice(&7_u32.to_ne_bytes());
    let ours = ours::xproto::InternAtomReply::read(&mut Reader::new(&reply));
    assert_eq!(ours, Ok(ours::xproto::InternAtomReply { atom: 7 }));
    assert!(theirs::xproto::InternAtomReply::try_parse(&reply).is_err());
    let cut = ours::xproto::InternAtomReply::read(&mut Reader::new(&reply[..11]));
    assert_eq!(cut, Err(Malformed));
}
