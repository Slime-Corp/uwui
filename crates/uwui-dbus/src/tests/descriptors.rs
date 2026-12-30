use std::fs::File;
use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};

use super::streams::beginning_of_a_long_signal;
use super::*;
use crate::connection::CHUNK;
use crate::descriptors::{MAX_DESCRIPTORS, MAX_PASSED};
use crate::wire::{self, Field};
use crate::{ConnectionError, Descriptor};

/// A signal numbered `serial`, which announces `announced` descriptors and names the last of them.
pub(super) fn naming(serial: u32, announced: u32) -> Vec<u8> {
    let body = Body::raw("h", announced.saturating_sub(1).to_le_bytes().to_vec());
    Message::signal("/a", "org.uwui.Test", "Given", body)
        .encode_with(
            serial,
            &[
                (wire::PATH, Field::Path("/a")),
                (wire::INTERFACE, Field::Text("org.uwui.Test")),
                (wire::MEMBER, Field::Text("Given")),
                (wire::SIGNATURE, Field::Signature("h")),
                (wire::UNIX_FDS, Field::Number(announced)),
            ],
        )
        .unwrap()
}

/// Sends `bytes` at once, with `descriptors` beside them.
pub(super) fn send_with(socket: impl AsFd, bytes: &[u8], descriptors: &[BorrowedFd<'_>]) {
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(MAX_PASSED))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    assert!(control.push(SendAncillaryMessage::ScmRights(descriptors)));
    let sent = sendmsg(
        socket,
        &[IoSlice::new(bytes)],
        &mut control,
        SendFlags::empty(),
    );
    assert_eq!(sent, Ok(bytes.len()));
}

/// The end of a pipe to give, and what tells whether every copy of it is closed: the pipe's other end.
pub(super) struct Pipe {
    pub(super) given: OwnedFd,
    pub(super) other: std::io::PipeReader,
}

impl Pipe {
    pub(super) fn new() -> Pipe {
        let (other, given) = std::io::pipe().expect("a pipe");
        Pipe {
            given: given.into(),
            other,
        }
    }

    /// Sends it `count` times beside `bytes`, and keeps none.
    fn send(self, bus: &FakeBus, bytes: &[u8], count: usize) -> std::io::PipeReader {
        send_with(&bus.stream, bytes, &vec![self.given.as_fd(); count]);
        self.other
    }
}

/// Whether nobody holds the pipe's other end any more: its reading then ends at once, where it would wait.
fn is_closed(pipe: &std::io::PipeReader) -> bool {
    is_closed_within(pipe, Duration::ZERO)
}

/// Whether it is closed soon. Not at once: a program that another test starts holds a copy of every descriptor of this
/// process, for the moment between its birth and its first instruction.
pub(super) fn becomes_closed(pipe: &std::io::PipeReader) -> bool {
    is_closed_within(pipe, PATIENCE)
}

fn is_closed_within(pipe: &std::io::PipeReader, time: Duration) -> bool {
    let mut watched = [rustix::event::PollFd::new(
        pipe,
        rustix::event::PollFlags::IN,
    )];
    let time = time.try_into().expect("a short time");
    rustix::event::poll(&mut watched, Some(&time)).expect("a poll");
    watched[0].revents().contains(rustix::event::PollFlags::HUP)
}

/// What the connection gives of the messages: each one's serial, and how many descriptors it has.
fn given(connection: &mut Connection, count: usize) -> Vec<(u32, usize)> {
    read_messages(connection, count)
        .into_iter()
        .map(|message| (message.serial, message.into_descriptors().len()))
        .collect()
}

#[test]
fn a_descriptor_comes_with_its_own_message() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    let (one, other) = (Pipe::new(), Pipe::new());
    // All of them wait before the first read: one without any, then two with their own.
    bus.write(&signal_bytes(2, 3));
    let one = one.send(&bus, &naming(3, 1), 1);
    bus.write(&signal_bytes(4, 3));
    let other = other.send(&bus, &naming(5, 2), 2);
    let mut messages = read_messages(&mut connection, 4);
    let last = messages.pop().unwrap();
    assert_eq!(
        (last.serial, last.body::<(Descriptor,)>().unwrap().0.index()),
        (5, 1)
    );
    assert_eq!(last.into_descriptors().len(), 2);
    assert!(becomes_closed(&other), "those that nobody keeps are closed");
    drop(messages.pop());
    let first = messages.pop().unwrap();
    assert_eq!(first.body::<(Descriptor,)>().unwrap().0.index(), 0);
    assert!(!is_closed(&one));
    // It is what was sent: written into, the other end reads it.
    let descriptor = first.into_descriptors().pop().expect("the descriptor");
    let flags = rustix::io::fcntl_getfd(&descriptor).unwrap();
    assert!(
        flags.contains(rustix::io::FdFlags::CLOEXEC),
        "no program started inherits it"
    );
    File::from(descriptor).write_all(b"x").expect("written");
    let mut read = String::new();
    { one }.read_to_string(&mut read).expect("read to its end");
    assert_eq!(read, "x");
}

/// A message whose bytes come in pieces keeps the descriptors that came with its first.
#[test]
fn a_descriptor_waits_for_the_end_of_its_message() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    let bytes = naming(2, 1);
    let pipe = Pipe::new().send(&bus, &bytes[..20], 1);
    assert!(connection.read().unwrap().is_empty());
    bus.write(&bytes[20..]);
    assert_eq!(given(&mut connection, 1), [(2, 1)]);
    assert!(becomes_closed(&pipe));
    // One that never ends lets go of its own with the connection.
    let pipe = Pipe::new().send(&bus, &bytes[..20], 1);
    assert!(connection.read().unwrap().is_empty() && !is_closed(&pipe));
    drop(bus);
    assert!(matches!(failure(&mut connection), ConnectionError::Closed));
    assert!(becomes_closed(&pipe));
}

/// The place of a descriptor counts from the connection's first byte, whatever was read and let go before its message:
/// longer lines and a longer message here.
#[test]
fn a_descriptor_keeps_its_place_after_longer_bytes() {
    let (mut connection, mut bus) = FakeBus::pair(Descriptors::Accepted);
    bus.write(format!("OK {}\r\nAGREE_UNIX_FD\r\n", "a".repeat(400)).as_bytes());
    let bytes = naming(2, 1);
    Pipe::new().send(&bus, &bytes[..20], 1);
    assert!(connection.read().unwrap().is_empty());
    bus.write(&bytes[20..]);
    assert_eq!(given(&mut connection, 1), [(2, 1)]);

    bus.write(&signal_bytes(3, 400));
    let bytes = naming(4, 1);
    Pipe::new().send(&bus, &bytes[..20], 1);
    assert_eq!(given(&mut connection, 1), [(3, 0)]);
    bus.write(&bytes[20..]);
    assert_eq!(given(&mut connection, 1), [(4, 1)]);
}

/// The descriptors of a message too long to be held come beside bytes that are let go: they are closed, and the next
/// message has its own.
#[test]
fn a_message_too_long_lets_go_of_its_descriptors() {
    const SIZE: usize = 5 << 20;
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    let mut beginning = beginning_of_a_long_signal(2, SIZE);
    beginning.extend([b'x'; 100]);
    let long = Pipe::new().send(&bus, &beginning, 1);
    assert_eq!(given(&mut connection, 1), [(2, 0)]);
    assert!(becomes_closed(&long));
    // One beside a later piece is closed too, though no message took it.
    let late = Pipe::new().send(&bus, &[b'x'; 100], 1);
    assert!(connection.read().expect("a read").is_empty());
    assert!(becomes_closed(&late));
    for piece in vec![b'x'; SIZE - 300].chunks(CHUNK) {
        bus.write(piece);
        assert!(connection.read().expect("a read").is_empty());
    }
    // The last piece and the next message in one, which one read takes: they are that message's.
    let both = [&[b'x'; 100][..], &naming(3, 1)].concat();
    Pipe::new().send(&bus, &both, 1);
    bus.write(&naming(4, 1));
    assert_eq!(given(&mut connection, 2), [(3, 1), (4, 0)]);
}

/// Nor does one that comes beside a line of the authentication reach a message.
#[test]
fn a_descriptor_beside_the_authentication_is_closed() {
    let (mut connection, mut bus) = FakeBus::pair(Descriptors::Accepted);
    let one = Pipe::new().send(&bus, b"OK 0a\r\n", 1);
    assert!(connection.read().unwrap().is_empty());
    assert!(becomes_closed(&one));
    let other = Pipe::new().send(&bus, b"AGREE_UNIX_FD\r\n", 1);
    bus.write(&naming(2, 1));
    assert_eq!(given(&mut connection, 1), [(2, 0)]);
    assert!(becomes_closed(&other));

    // A line that does not end holds no more of them than a message.
    let (mut connection, bus) = FakeBus::pair(Descriptors::Accepted);
    for _ in 0..2 {
        Pipe::new().send(&bus, b"O", 200);
    }
    assert!(matches!(
        failure(&mut connection),
        ConnectionError::Message(_)
    ));
}

/// Descriptors that their message does not announce, those of a message that is refused, and those of one that brings
/// too many are closed, and none reaches the next message.
#[test]
fn a_descriptor_that_nobody_takes_is_closed() {
    let (mut connection, bus) = FakeBus::running(Descriptors::Accepted);
    let unannounced = Pipe::new().send(&bus, &signal_bytes(2, 3), 1);
    let mut malformed = naming(3, 1);
    malformed[3] = 2;
    let refused = Pipe::new().send(&bus, &malformed, 1);
    let many = Pipe::new().send(&bus, &naming(4, 65), MAX_DESCRIPTORS + 1);
    let most = Pipe::new().send(&bus, &naming(5, 253), MAX_PASSED);
    let kept = Pipe::new().send(&bus, &naming(6, 1), 1);
    let messages = read_messages(&mut connection, 4);
    for closed in [&unannounced, &refused, &many, &most] {
        assert!(becomes_closed(closed));
    }
    assert!(!is_closed(&kept));
    // The message comes all the same, and says what it lacks when it is read.
    assert!(messages[1].body::<(Descriptor,)>().is_err());
    let given: Vec<_> = messages
        .into_iter()
        .map(|message| (message.serial, message.into_descriptors().len()))
        .collect();
    assert_eq!(given, [(2, 0), (4, 0), (5, 0), (6, 1)]);
}

/// Those of a refused message are closed at once, not once another comes, which gets its own.
#[test]
fn a_refused_message_s_descriptor_is_closed_at_once() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    let mut refused = naming(2, 1);
    refused[3] = 2;
    let refused = Pipe::new().send(&bus, &refused, 1);
    assert!(connection.read().unwrap().is_empty());
    assert!(becomes_closed(&refused));
    let own = Pipe::new().send(&bus, &naming(3, 1), 1);
    let message = read_messages(&mut connection, 1).remove(0);
    assert_eq!(message.serial, 3);
    assert!(!is_closed(&own));

    // One in two pieces, whose end comes with the next message.
    let mut bytes = naming(4, 1);
    bytes[3] = 2;
    let refused = Pipe::new().send(&bus, &bytes[..20], 1);
    assert!(connection.read().unwrap().is_empty());
    bus.write(&bytes[20..]);
    Pipe::new().send(&bus, &naming(5, 1), 1);
    assert_eq!(given(&mut connection, 1), [(5, 1)]);
    assert!(becomes_closed(&refused));
}

/// A message that announces more than came gets none, and does not take those of the next.
#[test]
fn a_message_takes_no_descriptor_that_came_after_it() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    bus.write(&naming(2, 1));
    let first = read_messages(&mut connection, 1).remove(0);
    assert!(first.body::<(Descriptor,)>().is_err());
    let few = Pipe::new().send(&bus, &naming(3, 2), 1);
    let own = Pipe::new().send(&bus, &naming(4, 1), 1);
    assert_eq!(given(&mut connection, 2), [(3, 0), (4, 1)]);
    assert!(becomes_closed(&few) && becomes_closed(&own));
    // Its end and the next message come in the same read.
    bus.write(&naming(5, 1));
    let own = Pipe::new().send(&bus, &naming(6, 1), 1);
    assert_eq!(given(&mut connection, 2), [(5, 0), (6, 1)]);
    assert!(becomes_closed(&own));
}

/// What the system could not open for this process is not replaced by the next message's. Run again as a process of its
/// own, since it lowers how many files the whole process may open.
#[test]
fn a_descriptor_that_could_not_be_opened_is_not_replaced() {
    use rustix::process::{Resource, getrlimit, setrlimit};
    const ASKED: &str = "UWUI_DBUS_TEST_LIMIT";
    if std::env::var_os(ASKED).is_none() {
        let name = "tests::descriptors::a_descriptor_that_could_not_be_opened_is_not_replaced";
        let output = std::process::Command::new(std::env::current_exe().expect("this program"))
            .args(["--exact", name])
            .env(ASKED, "1")
            .output()
            .expect("it runs");
        let told = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && told.contains("1 passed"),
            "{told}"
        );
        return;
    }
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    let first = naming(2, 1);
    Pipe::new().send(&bus, &first[..20], 1);
    let limit = getrlimit(Resource::Nofile);
    let mut none = limit;
    none.current = Some(0);
    setrlimit(Resource::Nofile, none).expect("no file more");
    let read = connection.read();
    setrlimit(Resource::Nofile, limit).expect("files again");
    assert!(read.expect("a read").is_empty());
    bus.write(&first[20..]);
    let own = Pipe::new().send(&bus, &naming(3, 1), 1);
    assert_eq!(given(&mut connection, 2), [(2, 0), (3, 1)]);
    assert!(becomes_closed(&own));
}

/// A connection that wants none lets the system close them, and gives their message.
#[test]
fn a_connection_that_refuses_descriptors_holds_none() {
    let (mut connection, bus) = FakeBus::running(Descriptors::Refused);
    let pipe = Pipe::new().send(&bus, &naming(2, 1), 1);
    let message = read_messages(&mut connection, 1).remove(0);
    assert!(becomes_closed(&pipe));
    assert!(message.body::<(Descriptor,)>().is_err());

    // The system's work to close them counts in a read, as that of taking them.
    for serial in 3..103 {
        Pipe::new().send(&bus, &naming(serial, 1), 1);
    }
    let first = connection.read().expect("a read").len();
    assert!((1..=64).contains(&first), "{first} of 100");
    read_messages(&mut connection, 100 - first);
}

/// A bus that agrees to pass none is still a bus.
#[test]
fn a_bus_that_passes_no_descriptor_is_taken() {
    let (mut connection, mut bus) = FakeBus::pair(Descriptors::Accepted);
    bus.write(b"OK 0a\r\nERROR \"not here\"\r\n");
    bus.write(&signal_bytes(2, 3));
    assert_eq!(given(&mut connection, 1), [(2, 0)]);
}

/// What a read holds at once is bounded, and the rest waits in the socket; a flood beside one message that does not end
/// fails the connection.
#[test]
fn a_flood_of_descriptors_is_bounded() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Accepted);
    for serial in 2..8 {
        Pipe::new().send(&bus, &naming(serial, 40), 40);
    }
    let first = connection.read().expect("a read");
    assert_eq!(
        first.len(),
        2,
        "80 descriptors, past the 64 that end a read"
    );
    assert_eq!(
        given(&mut connection, 4),
        [(4, 40), (5, 40), (6, 40), (7, 40)]
    );

    // Those that are closed count as those that are given.
    for serial in 8..11 {
        Pipe::new().send(&bus, &naming(serial, 65), 65);
    }
    assert_eq!(connection.read().expect("a read").len(), 1);
    assert_eq!(given(&mut connection, 2), [(9, 0), (10, 0)]);

    let bytes = signal_bytes(11, 100);
    bus.write(&bytes[..20]);
    let floods: Vec<_> = bytes[20..22]
        .iter()
        .map(|&byte| Pipe::new().send(&bus, &[byte], 200))
        .collect();
    assert!(matches!(
        failure(&mut connection),
        ConnectionError::Message(_)
    ));
    assert!(floods.iter().all(becomes_closed));
}
