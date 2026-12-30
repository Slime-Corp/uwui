use std::os::fd::AsFd;
use std::os::unix::net::UnixListener;

use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};

use super::*;
use crate::connection::{CHUNK, MAX_AUTH_LINE, READ_BUDGET};
use crate::{Address, BUS_INTERFACE, BUS_NAME, BUS_PATH, ConnectionError, Kind};

#[test]
fn a_message_split_across_reads_is_given_once_whole() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    for chunk in signal_bytes(5, 100).chunks(7) {
        assert!(connection.read().expect("a read").is_empty());
        bus.write(chunk);
    }
    let messages = read_messages(&mut connection, 1);
    assert_eq!(messages[0].serial, 5);
    assert_eq!(messages[0].body::<(Vec<u8>,)>().unwrap().0.len(), 100);
}

/// A malformed message whose frame is whole is dropped, as is one of a kind to come, and the next one comes; a frame
/// that cannot be followed ends the connection, once what came before it was given.
#[test]
fn a_malformed_message_is_dropped_and_the_stream_followed() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    let mut malformed = signal_bytes(5, 10);
    malformed[3] = 2;
    let mut unknown = signal_bytes(6, 10);
    unknown[1] = 9;
    bus.write(&[malformed, unknown, signal_bytes(7, 10)].concat());
    let messages = read_messages(&mut connection, 1);
    assert_eq!(
        messages
            .iter()
            .map(|message| message.serial)
            .collect::<Vec<_>>(),
        [7]
    );

    let mut lost = signal_bytes(9, 10);
    lost[0] = b'x';
    bus.write(&[signal_bytes(8, 10), lost].concat());
    assert_eq!(read_messages(&mut connection, 1)[0].serial, 8);
    assert!(matches!(
        connection.read(),
        Err(ConnectionError::Message(_))
    ));
    assert!(connection.failure().is_some() && !connection.wants_write());
}

#[test]
fn a_message_longer_than_a_read_is_carried_over_whole() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    let size = READ_BUDGET + READ_BUDGET / 2;
    let bytes = signal_bytes(8, size);
    let writer = std::thread::spawn(move || {
        bus.write(&bytes);
        bus
    });
    let messages = read_messages(&mut connection, 1);
    assert_eq!(messages[0].body::<(Vec<u8>,)>().unwrap().0.len(), size);
    // The memory that it took is not kept.
    assert_eq!(connection.kept().0, 0);
    drop(writer.join().expect("the writer"));
}

/// While the bus reads nothing, what would wait past 8 MiB is refused, and the connection goes on.
#[test]
fn what_waits_to_be_written_is_bounded() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    let body = Body::new((vec![0_u8; 3 << 20],)).unwrap();
    let message = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "Ping", body);
    assert!(connection.send(&message).is_ok());
    assert!(connection.send(&message).is_ok());
    assert!(matches!(
        connection.send(&message),
        Err(ConnectionError::Full)
    ));
    assert!(connection.failure().is_none() && connection.wants_write());
    // Written whole as the bus reads, and its memory let go.
    let reader = std::thread::spawn(move || {
        let mut read = vec![0; 6 << 20];
        bus.stream.read_exact(&mut read).expect("what waited");
        bus
    });
    let until = Instant::now() + PATIENCE;
    while connection.wants_write() {
        connection.flush().expect("a write");
        assert!(Instant::now() < until, "it is not written");
        std::thread::yield_now();
    }
    assert_eq!(connection.kept().1, 0);
    drop(reader.join().expect("the reader"));
}

#[test]
fn a_refused_authentication_fails_the_connection() {
    for (answer, descriptors) in [
        (&b"REJECTED EXTERNAL\r\n"[..], Descriptors::Refused),
        (b"OK 0a\r\nREJECTED\r\n", Descriptors::Accepted),
    ] {
        let (mut connection, mut bus) = FakeBus::pair(descriptors);
        bus.write(answer);
        let failure = failure(&mut connection);
        assert!(
            matches!(&failure, ConnectionError::Refused(line) if line.starts_with("REJECTED")),
            "{failure}"
        );
    }
}

/// A bus that refuses `Hello`, as one that has too many connections does, says why.
#[test]
fn a_refused_hello_fails_the_connection() {
    let (mut connection, mut bus) = FakeBus::pair(Descriptors::Refused);
    bus.write(b"OK 0a\r\nAGREE_UNIX_FD\r\n");
    let mut hello = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "Hello", Body::empty());
    hello.serial = 1;
    let refusal = Message::error(
        &hello,
        "org.freedesktop.DBus.Error.LimitsExceeded",
        "too many",
    );
    assert_eq!(refusal.kind, Kind::Error);
    bus.write(&refusal.encode(1).unwrap());
    let failure = failure(&mut connection).to_string();
    assert!(failure.contains("too many"), "{failure}");

    // One that has no text is a refusal too.
    let (mut connection, mut bus) = FakeBus::pair(Descriptors::Refused);
    bus.write(b"OK 0a\r\nAGREE_UNIX_FD\r\n");
    bus.write(&Message::error(&hello, "a.b.Full", "\0").encode(1).unwrap());
    let failure = crate::tests::failure(&mut connection);
    assert!(
        matches!(&failure, ConnectionError::Refused(why) if why == "a.b.Full"),
        "{failure}"
    );
}

/// What the bus sent before it went is given, its reason among it, even to who writes first.
#[test]
fn what_came_before_the_end_is_given_after_a_failed_write() {
    let (mut connection, mut bus) = FakeBus::pair(Descriptors::Refused);
    bus.write(b"REJECTED EXTERNAL\r\n");
    drop(bus);
    while connection.wants_write() {
        connection.flush().expect("the end is told by a read");
        std::thread::yield_now();
    }
    let failure = failure(&mut connection);
    assert!(matches!(failure, ConnectionError::Refused(_)), "{failure}");

    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    bus.write(&signal_bytes(5, 10));
    drop(bus);
    let ping = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "GetId", Body::empty());
    // A program that another test starts holds the other end for a moment: the write fails once it does not.
    let until = Instant::now() + PATIENCE;
    while connection.send(&ping).is_ok() {
        connection.flush().expect("the end is told by a read");
        assert!(Instant::now() < until, "the end was not seen");
    }
    assert!(!connection.wants_write());
    assert_eq!(read_messages(&mut connection, 1)[0].serial, 5);
    assert!(matches!(
        crate::tests::failure(&mut connection),
        ConnectionError::Closed
    ));
}

/// A bus that takes no more, while its socket stays open, is told as gone with the last of what it sent before, or at
/// once: nothing else would wake its owner.
#[test]
fn a_bus_that_reads_no_more_is_told() {
    let ping = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "GetId", Body::empty());
    let mut long = Message::signal("/a", "a.b", "c", Body::empty());
    long.path = Some(format!("/{}", "a".repeat(63 << 10)));
    let long = long.encode(5).unwrap();
    // Two long headers use up what one read takes.
    for (signal, sent) in [
        (&long, 0),
        (&signal_bytes(5, 10), 1),
        (&long, 2),
        (&long, 3),
    ] {
        let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
        bus.write(&signal.repeat(sent));
        bus.stream.shutdown(std::net::Shutdown::Read).unwrap();
        connection.send(&ping).unwrap();
        assert_eq!(connection.flush().is_ok(), sent > 0);
        let mut given = 0;
        while connection.failure().is_none() {
            let messages = connection.read().expect("what it sent");
            assert!(!messages.is_empty(), "the end is not told");
            given += messages.len();
        }
        assert_eq!(given, sent);
        assert!(matches!(
            connection.failure(),
            Some(ConnectionError::Closed)
        ));
    }
}

/// The first bytes of a signal whose body would be a list of `size` bytes.
pub(super) fn beginning_of_a_long_signal(serial: u32, size: usize) -> Vec<u8> {
    let mut bytes = signal_bytes(serial, 0);
    let list_at = bytes.len() - 4;
    let size = u32::try_from(size).unwrap();
    bytes[4..8].copy_from_slice(&(size + 4).to_le_bytes());
    bytes[list_at..].copy_from_slice(&size.to_le_bytes());
    bytes
}

/// A message longer than what is held is told by its header, its body let go as it comes, and the next one follows. Any
/// program of the session may send one: it must not cut this one off.
#[test]
fn a_message_too_long_is_told_and_the_stream_followed() {
    const SIZE: usize = 20 << 20;
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    let writer = std::thread::spawn(move || {
        bus.write(&beginning_of_a_long_signal(5, SIZE));
        for _ in 0..SIZE >> 20 {
            bus.write(&vec![b'x'; 1 << 20]);
        }
        bus.write(&signal_bytes(6, 3));
        bus
    });
    let long = read_messages(&mut connection, 1).remove(0);
    assert_eq!((long.serial, long.member.as_deref()), (5, Some("Changed")));
    assert!(matches!(
        long.body::<(Vec<u8>,)>(),
        Err(crate::MessageError::TooLong(length)) if length > SIZE
    ));
    assert!(long.encode(1).is_err());
    assert_eq!(read_messages(&mut connection, 1)[0].serial, 6);
    let (reads, _) = connection.kept();
    assert!(reads <= CHUNK, "{reads}");
    let mut bus = writer.join().expect("the writer");

    // A header that is itself too long goes whole.
    let mut long = beginning_of_a_long_signal(7, SIZE);
    long[12..16].copy_from_slice(&u32::try_from(SIZE).unwrap().to_le_bytes());
    long[4..8].copy_from_slice(&0_u32.to_le_bytes());
    let length = frame_length(&long).unwrap().unwrap();
    long.resize(length, 0);
    let writer = std::thread::spawn(move || {
        bus.write(&long);
        bus.write(&signal_bytes(8, 3));
        bus
    });
    assert_eq!(read_messages(&mut connection, 1)[0].serial, 8);
    drop(writer.join().expect("the writer"));

    // Past the specification's bound, there is no stream to follow.
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    bus.write(&beginning_of_a_long_signal(9, 128 << 20));
    assert!(matches!(
        failure(&mut connection),
        ConnectionError::Message(_)
    ));
}

/// Small messages cost more than their bytes, and long headers too: a read gives some hundreds at most, or some of
/// these, and the next one the others.
#[test]
fn a_read_of_many_small_messages_is_bounded() {
    let (mut connection, mut bus) = FakeBus::running(Descriptors::Refused);
    // Room for all of them at once.
    rustix::net::sockopt::set_socket_send_buffer_size(&bus.stream, 1 << 20).expect("its size");
    const SENT: usize = 2000;
    bus.write(&signal_bytes(2, 0).repeat(SENT));
    let first = connection.read().expect("a read").len();
    assert!((300..1000).contains(&first), "{first} of {SENT}");
    read_messages(&mut connection, SENT - first);

    let mut long = Message::signal("/a", "a.b", "c", Body::empty());
    long.path = Some(format!("/{}", "a".repeat(60 << 10)));
    bus.write(&long.encode(3).unwrap().repeat(4));
    let first = connection.read().expect("a read").len();
    assert!((1..=2).contains(&first), "{first} of 4");
    read_messages(&mut connection, 4 - first);
}

/// The bound of a line holds alike however its bytes come.
#[test]
fn an_answer_past_its_bound_is_refused_whole_or_in_pieces() {
    let line = |length: usize| [b"OK ", vec![b'a'; length - 3].as_slice(), b"\r\n"].concat();
    for (length, taken) in [(MAX_AUTH_LINE - 1, true), (MAX_AUTH_LINE, false)] {
        for size in [1, MAX_AUTH_LINE + 2] {
            let (mut connection, mut bus) = FakeBus::pair(Descriptors::Refused);
            let read = line(length).chunks(size).try_for_each(|piece| {
                bus.write(piece);
                connection.read().map(|_| ())
            });
            assert_eq!(read.is_ok(), taken, "{length} bytes, {size} at a time");
        }
    }
}

/// A bus whose queue of connections is full says so, and is reached once it has room again.
#[test]
fn a_bus_whose_queue_is_full_is_reached_later() {
    let folder = std::env::temp_dir().join(format!("uwui-dbus-full-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).expect("a folder");
    let path = folder.join("bus");
    let listener =
        rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None).expect("a socket");
    rustix::net::bind(&listener, &SocketAddrUnix::new(&path).unwrap()).expect("bound");
    rustix::net::listen(&listener, 0).expect("listening");
    let listener = UnixListener::from(listener);

    let address = Address::unix(&path);
    let connect = || Connection::connect(&address, Descriptors::Refused);
    let mut waiting = Vec::new();
    let full = loop {
        match connect() {
            Ok(connection) => waiting.push(connection),
            Err(error) => break error,
        }
        assert!(waiting.len() < 100, "the queue never fills");
    };
    assert!(matches!(full, ConnectionError::Busy), "{full}");
    // One that nobody serves does not hide that the other is only busy.
    let list: Address = format!("{address};unix:path=/nowhere/bus").parse().unwrap();
    let error = Connection::connect(&list, Descriptors::Refused).unwrap_err();
    assert!(matches!(error, ConnectionError::Busy), "{error}");

    drop(listener.accept().expect("one is taken"));
    assert!(connect().is_ok(), "there is room again");
    std::fs::remove_dir_all(&folder).expect("removed");
    let error = connect().unwrap_err();
    assert!(matches!(error, ConnectionError::Io(_)), "{error}");
}

/// At rest, the socket has nothing to say, and there is nothing to write.
#[test]
fn a_connection_at_rest_wakes_nobody() {
    let (connection, _bus) = FakeBus::running(Descriptors::Accepted);
    assert!(!connection.wants_write());
    let mut watched = [rustix::event::PollFd::from_borrowed_fd(
        connection.as_fd(),
        rustix::event::PollFlags::IN,
    )];
    let soon = rustix::event::Timespec {
        tv_sec: 0,
        tv_nsec: 100_000_000,
    };
    assert_eq!(rustix::event::poll(&mut watched, Some(&soon)), Ok(0));
    let (reads, writes) = connection.kept();
    assert!(reads <= CHUNK && writes <= CHUNK, "{reads}, {writes}");
}
