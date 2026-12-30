//! What the fuzz targets run on the bytes that they are given (`fuzz/`): the readings of what a bus sends, and what must
//! hold of them. The tests run them too, on the targets' seeds, so that they do not rot between two runs.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::net::UnixStream;

use crate::message::FRAME_PREFIX;
use crate::{Connection, Descriptor, Descriptors, Message, ObjectPath, Variant};

/// Reads `bytes` as one message: as they are; then with the two lengths of its header made theirs, so that most reach
/// the reading of the header and of the body, not that of the frame alone.
///
/// # Panics
///
/// When a message that was read, then written, is read otherwise.
pub fn message(bytes: &[u8]) {
    read(bytes);
    if let Some(framed) = framed(bytes) {
        read(&framed);
    }
}

/// `bytes` with a header whose lengths name them all, as their byte order writes them; none when they are too few for a
/// header.
fn framed(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut framed = bytes.to_vec();
    let fixed = bytes.get(..FRAME_PREFIX)?;
    let big_endian = fixed[0] == b'B';
    let word = [fixed[12], fixed[13], fixed[14], fixed[15]];
    let named = if big_endian {
        u32::from_be_bytes(word)
    } else {
        u32::from_le_bytes(word)
    };
    let fields = named as usize % (bytes.len() - FRAME_PREFIX + 1);
    let body_start = (FRAME_PREFIX + fields).next_multiple_of(8);
    framed.resize(framed.len().max(body_start), 0);
    let body = framed.len() - body_start;
    for (at, length) in [(4, body), (12, fields)] {
        let length = u32::try_from(length).ok()?;
        framed[at..at + 4].copy_from_slice(&if big_endian {
            length.to_be_bytes()
        } else {
            length.to_le_bytes()
        });
    }
    Some(framed)
}

/// Reads `bytes` as a message, its body as types of each kind; what was read and may be sent comes back with the same
/// header.
fn read(bytes: &[u8]) {
    let Ok(message) = Message::decode(bytes) else {
        return;
    };
    let _ = message.body::<(bool,)>();
    let _ = message.body::<(u32,)>();
    let _ = message.body::<(Vec<u8>,)>();
    let _ = message.body::<(Vec<u32>,)>();
    let _ = message.body::<((i32, i32, i32, i32),)>();
    let _ = message.body::<(String, String, String)>();
    let _ = message.body::<(Vec<(String, ObjectPath)>,)>();
    let _ = message.body::<(HashMap<String, Variant>,)>();
    let _ = message.body::<(Descriptor, bool)>();
    if let Ok((variant,)) = message.body::<(Variant,)>() {
        let body =
            crate::Body::new((variant.clone(),)).expect("a variant that was read is written");
        let again = Message::signal("/a", "a.b", "c", body);
        let again = Message::decode(&again.encode(1).expect("written")).expect("read again");
        // Not compared as they are: a number may be no number, which equals nothing.
        let (again,) = again.body::<(Variant,)>().expect("the same variant");
        assert_eq!(format!("{again:?}"), format!("{variant:?}"));
    }
    let _ = message.error_text();
    if let Ok(encoded) = message.encode(message.serial) {
        let again = Message::decode(&encoded).expect("a message that was written is read");
        assert_eq!(header(&again), header(&message));
    }
}

/// A message's header.
fn header(message: &Message) -> impl PartialEq + std::fmt::Debug + '_ {
    (
        (message.kind, message.flags, message.serial),
        (&message.path, &message.interface, &message.member),
        (&message.error_name, message.reply_serial),
        (&message.destination, &message.sender),
        message.signature(),
    )
}

/// Reads `bytes` as what a bus sends on a connection, its answers to the authentication first: whole, then in pieces
/// whose size the first byte gives, 64 at most, or a fuzzer would spend its time in the system's calls.
///
/// # Panics
///
/// When the two readings differ: in their messages, or in whether the connection goes on.
pub fn stream(bytes: &[u8]) {
    let Some((&size, sent)) = bytes.split_first() else {
        return;
    };
    let whole = received(sent, sent.len().max(1));
    let pieces = received(sent, (usize::from(size) + 1).max(sent.len() / 64));
    assert_eq!(whole, pieces);
}

/// The most written at once: less than a socket holds, so that no write waits for its reader.
const MAX_PIECE: usize = 64 * 1024;

/// What a connection gives of `sent`, written `size` bytes at a time, each read before the next: its messages, the name
/// that it was given, and whether it failed.
fn received(sent: &[u8], size: usize) -> (Vec<String>, Option<String>, bool) {
    let (ours, mut bus) = UnixStream::pair().expect("a pair of sockets");
    let mut connection = Connection::over(ours, Descriptors::Accepted).expect("a connection");
    let mut messages = Vec::new();
    for piece in sent.chunks(size.min(MAX_PIECE)) {
        bus.write_all(piece).expect("the socket takes a piece");
        // The messages that came before a failure, then the failure.
        while let Ok(read) = connection.read() {
            if read.is_empty() {
                break;
            }
            messages.extend(read.iter().map(|message| format!("{message:?}")));
        }
        if connection.failure().is_some() {
            break;
        }
    }
    let name = connection.unique_name().map(str::to_owned);
    (messages, name, connection.failure().is_some())
}
