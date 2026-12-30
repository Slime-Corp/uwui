use super::messages::call_with_children;
use crate::{BUS_NAME, Body, Message, MessageError};

/// `prefix` filled with `filler` to `length` bytes.
fn of_length(prefix: &str, filler: char, length: usize) -> String {
    let filled = std::iter::repeat_n(filler, length - prefix.len());
    prefix.chars().chain(filled).collect()
}

fn with(names: &[&str], longest: String) -> Vec<String> {
    names
        .iter()
        .map(|&name| name.to_owned())
        .chain([longest])
        .collect()
}

/// Bus names at the edges of the rules, each valid: a unique name's elements may begin with a digit.
pub(super) fn valid_bus_names() -> Vec<String> {
    let names = [
        ":1.4", ":a-b.c_d", ":1.2.3", "a.b", "_a.-b", "A-1.B_2", BUS_NAME,
    ];
    let mut names = with(&names, of_length(":1.", '1', 255));
    names.push(of_length("a.", 'b', 255));
    names
}

/// Interfaces' names at the edges of the rules, each valid; errors' names follow the same.
pub(super) fn valid_interfaces() -> Vec<String> {
    with(&["a.b", "_a._1", "A9.Z"], of_length("a.", 'b', 255))
}

pub(super) fn valid_members() -> Vec<String> {
    with(&["c", "_", "A9_z"], of_length("m", 'm', 255))
}

fn call(destination: &str, path: &str, interface: &str, member: &str) -> Message {
    Message::method_call(destination, path, interface, member, Body::empty())
}

/// Asserts that `message` is refused, by an error that names `field`.
fn assert_refused(message: &Message, field: &str) {
    match message.encode(1) {
        Err(MessageError::Malformed(why)) => assert!(why.contains(field), "{field}: {why}"),
        other => panic!("{field}: {other:?}"),
    }
}

/// What a bus disconnects its sender for is never written; each name at the edge of its rules is.
#[test]
fn a_header_that_a_bus_disconnects_for_is_never_written() {
    let mut received = call_with_children();
    received.serial = 7;
    let with_sender = |sender: &str| {
        let mut message = call(BUS_NAME, "/a", "a.b", "c");
        message.sender = Some(sender.to_owned());
        message
    };
    for name in valid_bus_names() {
        assert!(call(&name, "/a", "a.b", "c").encode(1).is_ok(), "{name}");
        assert!(with_sender(&name).encode(1).is_ok(), "{name}");
    }
    let invalid = [
        "",
        "x",
        "not a name",
        ":",
        ":1",
        ":.1",
        ":1.",
        ":1..2",
        ".a.b",
        "a.b.",
        "a..b",
        "1a.b",
        "a.1b",
        "a.é",
        "a/b.c",
        "a.b\0",
    ];
    for name in with(&invalid, of_length("a.", 'b', 256)) {
        assert_refused(&call(&name, "/a", "a.b", "c"), "destination");
        assert_refused(&with_sender(&name), "sender");
    }
    for name in valid_interfaces() {
        assert!(call(BUS_NAME, "/a", &name, "c").encode(1).is_ok(), "{name}");
        assert!(
            Message::error(&received, &name, "text").encode(1).is_ok(),
            "{name}"
        );
    }
    let invalid = [
        "", "a", "a.", ".a", "a..b", "1a.b", "a.1b", "a-b.c", "a b.c", "a.é", ":1.4",
    ];
    for name in with(&invalid, of_length("a.", 'b', 256)) {
        assert_refused(&call(BUS_NAME, "/a", &name, "c"), "interface");
        assert_refused(&Message::error(&received, &name, "text"), "error name");
    }
    assert_refused(
        &call(BUS_NAME, "/a", "org.freedesktop.DBus.Local", "c"),
        "interface",
    );
    for name in valid_members() {
        assert!(
            call(BUS_NAME, "/a", "a.b", &name).encode(1).is_ok(),
            "{name}"
        );
    }
    for name in with(
        &["", "1a", "a.b", "a-b", "a b", "é"],
        of_length("m", 'm', 256),
    ) {
        assert_refused(&call(BUS_NAME, "/a", "a.b", &name), "member");
    }
    for path in ["/", "/a", "/a_9/B", &"/ab".repeat(400)] {
        assert!(call(BUS_NAME, path, "a.b", "c").encode(1).is_ok(), "{path}");
    }
    let invalid = [
        "",
        "a",
        "/a/",
        "//",
        "/a//b",
        "/a-b",
        "/a.b",
        "/é",
        "/a b",
        "/org/freedesktop/DBus/Local",
    ];
    for path in invalid {
        assert_refused(&call(BUS_NAME, path, "a.b", "c"), "path");
    }
}

#[test]
fn a_kind_without_its_fields_is_never_written() {
    let mut received = call_with_children();
    received.serial = 7;
    let mut messages = [
        call(BUS_NAME, "/a", "a.b", "c"),
        call(BUS_NAME, "/a", "a.b", "c"),
        Message::signal("/a", "a.b", "c", Body::empty()),
        Message::error(&received, "a.b", "text"),
        Message::method_return(&received, Body::empty()),
    ];
    messages[0].path = None;
    messages[1].member = None;
    messages[2].interface = None;
    messages[3].error_name = None;
    messages[4].reply_serial = None;
    for message in &messages {
        assert_refused(message, "fields");
    }
    // The reply to a message that was never sent, whose serial is still 0.
    let unsent = call(BUS_NAME, "/a", "a.b", "c");
    assert_refused(
        &Message::method_return(&unsent, Body::empty()),
        "reply serial",
    );
}
