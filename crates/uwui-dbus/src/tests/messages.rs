use super::frame_length;
use crate::message::{FRAME_PREFIX, MAX_HEADER};
use crate::wire::{self, Field};
use crate::{
    BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Kind, MAX_MESSAGE, Message, MessageError, ObjectPath,
};

pub(super) fn call_with_children() -> Message {
    let child = |path| (":1.4", ObjectPath::new(path).unwrap());
    let children = vec![
        child("/org/a11y/accessible/1"),
        child("/org/a11y/accessible/2"),
    ];
    let mut call = Message::method_call(
        ":1.4",
        "/org/a11y/accessible/root",
        "org.a11y.atspi.Accessible",
        "GetChildren",
        Body::new((children,)).unwrap(),
    );
    call.sender = Some(":1.9".to_owned());
    call
}

#[test]
fn a_message_comes_back_whole_from_its_bytes() {
    let bytes = call_with_children().encode(7).expect("written");
    assert_eq!(frame_length(&bytes), Ok(Some(bytes.len())));
    let call = Message::decode(&bytes).expect("read");
    assert_eq!(
        (call.kind, call.serial, call.expects_reply()),
        (Kind::MethodCall, 7, true)
    );
    assert_eq!(call.path.as_deref(), Some("/org/a11y/accessible/root"));
    assert_eq!(call.interface.as_deref(), Some("org.a11y.atspi.Accessible"));
    assert_eq!(call.member.as_deref(), Some("GetChildren"));
    assert_eq!(call.destination.as_deref(), Some(":1.4"));
    assert_eq!(call.sender.as_deref(), Some(":1.9"));
    let (children,) = call
        .body::<(Vec<(String, ObjectPath)>,)>()
        .expect("its body");
    assert_eq!(children.len(), 2);
    assert_eq!(children[1].1.as_str(), "/org/a11y/accessible/2");

    let reply = Message::method_return(&call, Body::new(((1, -2, 30, 40),)).unwrap());
    let reply = Message::decode(&reply.encode(8).unwrap()).expect("a reply");
    assert_eq!(
        (reply.kind, reply.reply_serial),
        (Kind::MethodReturn, Some(7))
    );
    assert_eq!(reply.destination.as_deref(), Some(":1.9"));
    assert_eq!(
        reply.body::<((i32, i32, i32, i32),)>(),
        Ok(((1, -2, 30, 40),))
    );

    let error = Message::error(&call, "a.b.Unknown", "no such method");
    let error = Message::decode(&error.encode(9).unwrap()).expect("an error");
    assert_eq!((error.kind, error.expects_reply()), (Kind::Error, false));
    assert_eq!(error.error_text(), "a.b.Unknown: no such method");
    let mute = Message::error(&call, "a.b.Unknown", "\0");
    assert_eq!(mute.error_text(), "a.b.Unknown");

    let body = Body::new((":1.4", ":1.4", "")).unwrap();
    let signal = Message::signal(BUS_PATH, BUS_INTERFACE, "NameOwnerChanged", body);
    let signal = Message::decode(&signal.encode(10).unwrap()).expect("a signal");
    assert_eq!(signal.kind, Kind::Signal);
    assert_eq!(signal.body::<(String, String, String)>().unwrap().2, "");

    let hello = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "Hello", Body::empty());
    let hello = Message::decode(&hello.encode(1).unwrap()).expect("no argument");
    assert_eq!(hello.signature(), "");
}

/// The bytes that `dbus-daemon` 1.16 sends for a reply to `NameHasOwner`, big-endian as an old machine would write
/// them.
#[test]
fn a_big_endian_message_is_read() {
    let mut bytes = vec![b'B', 2, 0, 1];
    for word in [4_u32, 3, 15] {
        bytes.extend(word.to_be_bytes());
    }
    // The reply's serial, 9, then the body's signature, `u`.
    bytes.extend([5, 1, b'u', 0, 0, 0, 0, 9]);
    bytes.extend([8, 1, b'g', 0, 1, b'u', 0]);
    bytes.push(0);
    bytes.extend(42_u32.to_be_bytes());
    let message = Message::decode(&bytes).expect("a big-endian reply");
    assert_eq!(message.reply_serial, Some(9));
    assert_eq!(message.body::<(u32,)>(), Ok((42,)));
    // It is read, never sent on.
    assert!(message.encode(1).is_err());
}

#[test]
fn a_message_that_breaks_its_frame_or_its_fixed_part_is_refused() {
    let bytes = call_with_children().encode(5).unwrap();
    let malformed =
        |bytes: &[u8]| matches!(Message::decode(bytes), Err(MessageError::Malformed(_)));
    let changed = |at: usize, by: &[u8]| {
        let mut bytes = bytes.clone();
        bytes[at..at + by.len()].copy_from_slice(by);
        bytes
    };
    assert_eq!(frame_length(&bytes[..FRAME_PREFIX - 1]), Ok(None));
    assert!(malformed(&bytes[..FRAME_PREFIX - 1]));
    assert!(malformed(&bytes[..bytes.len() - 1]));
    assert!(malformed(&[&bytes[..], &[0]].concat()));
    assert!(malformed(&changed(0, b"x")), "a byte order");
    assert!(malformed(&changed(3, &[2])), "a version");
    assert!(malformed(&changed(8, &[0; 4])), "a serial of 0");
    assert_eq!(
        Message::decode(&changed(1, &[9])).unwrap_err(),
        MessageError::UnknownKind(9)
    );
    for at in [4, 12] {
        let huge = changed(at, &u32::MAX.to_le_bytes());
        assert!(
            matches!(frame_length(&huge), Err(MessageError::TooLong(_))),
            "{at}"
        );
        assert!(Message::decode(&huge).is_err());
    }
    // The padding before the body.
    let fields = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let header_end = FRAME_PREFIX + fields;
    assert!(
        !header_end.is_multiple_of(8),
        "this header has padding to break"
    );
    assert!(malformed(&changed(header_end, &[1])));
    // A signature that does not parse.
    let at = bytes
        .windows(6)
        .position(|window| window == b"\x05a(so)")
        .expect("the signature");
    assert!(malformed(&changed(at + 5, b"]")));
}

#[test]
fn a_header_s_fields_are_checked() {
    let call = Message::method_call(":1.1", "/a", "a.b", "m", Body::empty());
    let read = |fields: &[(u8, Field<'_>)]| {
        Message::decode(&call.encode_with(1, fields).expect("written as asked"))
    };
    let path = (wire::PATH, Field::Path("/a"));
    let member = (wire::MEMBER, Field::Text("m"));
    assert!(read(&[path, member]).is_ok());
    // One that the specification may add later is ignored.
    assert!(read(&[path, member, (200, Field::Number(1))]).is_ok());
    assert!(read(&[path]).is_err(), "no member");
    assert!(read(&[path, path, member]).is_err(), "a field twice");
    assert!(
        read(&[path, member, (0, Field::Number(1))]).is_err(),
        "the code 0"
    );
    assert!(
        read(&[(wire::PATH, Field::Text("/a")), member]).is_err(),
        "a path that is a text"
    );
    assert!(
        read(&[(wire::PATH, Field::Path("a")), member]).is_err(),
        "a path that is none"
    );
    assert!(
        read(&[path, (wire::MEMBER, Field::Text("a.b"))]).is_err(),
        "a member's name"
    );
    let reply = |serial| (wire::REPLY_SERIAL, Field::Number(serial));
    // What is no reply answers nothing, whatever it says.
    assert_eq!(read(&[path, member, reply(1)]).unwrap().reply_serial, None);
    let mut signal = Message::signal("/a", "a.b", "c", Body::empty());
    signal.reply_serial = Some(1);
    assert!(signal.encode(1).is_err());
    assert!(read(&[path, member, reply(0)]).is_err());
    // A body without its signature, and a signature without its body.
    assert!(read(&[path, member, (wire::SIGNATURE, Field::Signature("u"))]).is_err());
    let with_body = Message::method_call(":1.1", "/a", "a.b", "m", Body::new((1_u32,)).unwrap());
    assert!(Message::decode(&with_body.encode_with(1, &[path, member]).unwrap()).is_err());
}

/// A string whose last zero lacks, at the end of a body and of a header: zbus reads past the end there.
#[test]
fn a_string_without_its_end_is_refused() {
    let mut bytes = Message::signal("/a", "a.b", "c", Body::new(("ab",)).unwrap())
        .encode(1)
        .unwrap();
    assert_eq!(bytes.pop(), Some(0), "the string's end");
    let length = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    bytes[4..8].copy_from_slice(&(length - 1).to_le_bytes());
    let cut = Message::decode(&bytes).expect("its header is whole");
    assert!(cut.body::<(String,)>().is_err());

    // A header alone, its one field a string of 8 bytes: its end would be the 33rd byte.
    let mut bytes = vec![b'l', 4, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 16, 0, 0, 0];
    bytes.extend([wire::MEMBER, 1, b's', 0, 8, 0, 0, 0]);
    bytes.extend(b"abcdefgh");
    assert_eq!(frame_length(&bytes), Ok(Some(bytes.len())));
    assert!(Message::decode(&bytes).is_err());
}

/// A long header is refused before it is read, whichever field makes it so, and is never written.
#[test]
fn a_header_longer_than_its_bound_is_refused() {
    let with_path = |length: usize| {
        let path = format!("/{}", "a".repeat(length));
        Message::method_call(":1.1", &path, "a.b", "m", Body::empty())
    };
    let longest = with_path(MAX_HEADER - 200)
        .encode(1)
        .expect("under the bound");
    assert!(Message::decode(&longest).is_ok());
    assert!(with_path(MAX_HEADER).encode(1).is_err());

    // A field that the specification does not have, of 100,000 bytes, at the end of a header that holds.
    let mut bytes = Message::method_call(":1.1", "/a", "a.b", "m", Body::empty())
        .encode(1)
        .unwrap();
    bytes.extend([200, 2, b'a', b'y', 0, 0, 0, 0]);
    bytes.extend(100_000_u32.to_le_bytes());
    bytes.resize(bytes.len() + 100_000, 0);
    let fields = u32::try_from(bytes.len() - FRAME_PREFIX).unwrap();
    bytes[12..16].copy_from_slice(&fields.to_le_bytes());
    bytes.resize(bytes.len().next_multiple_of(8), 0);
    let refused = Message::decode(&bytes).unwrap_err().to_string();
    assert!(refused.contains("64 KiB"), "{refused}");
}

/// One longer than what is held is no message to decode: a connection alone gives its header.
#[test]
fn a_message_longer_than_the_bound_is_refused() {
    let mut bytes = Message::signal("/a", "a.b", "c", Body::raw("ay", vec![0; 4]))
        .encode(1)
        .unwrap();
    let whole = bytes.len() + MAX_MESSAGE;
    let (body, list) = (
        u32::try_from(MAX_MESSAGE + 4).unwrap(),
        u32::try_from(MAX_MESSAGE).unwrap(),
    );
    let list_at = bytes.len() - 4;
    bytes[4..8].copy_from_slice(&body.to_le_bytes());
    bytes[list_at..].copy_from_slice(&list.to_le_bytes());
    assert_eq!(
        Message::decode(&bytes[..list_at]).unwrap_err(),
        MessageError::TooLong(whole)
    );
    bytes.resize(whole, 0);
    assert_eq!(
        Message::decode(&bytes).unwrap_err(),
        MessageError::TooLong(whole)
    );
}
