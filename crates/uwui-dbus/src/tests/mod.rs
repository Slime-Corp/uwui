//! The client tested: its messages and their values, a connection against a bus that the test plays, then against a real
//! `dbus-daemon`, and hostile input.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use crate::message::{FRAME_PREFIX, Frame};
use crate::{Body, Connection, ConnectionError, Descriptors, Message};

mod addresses;
mod bus;
mod descriptors;
mod hostile;
mod messages;
mod names;
mod streams;
mod values;

/// How long a test waits for what must come.
const PATIENCE: Duration = Duration::from_secs(20);

/// The test's end of a socket, which plays the bus.
struct FakeBus {
    stream: UnixStream,
}

impl FakeBus {
    /// A connection and the bus's end of its socket.
    fn pair(descriptors: Descriptors) -> (Connection, FakeBus) {
        let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");
        theirs.set_read_timeout(Some(PATIENCE)).expect("a timeout");
        let connection = Connection::over(ours, descriptors).expect("a connection");
        (connection, FakeBus { stream: theirs })
    }

    /// A connection that runs, named `:1.7`, and its bus.
    fn running(descriptors: Descriptors) -> (Connection, FakeBus) {
        let (mut connection, mut bus) = FakeBus::pair(descriptors);
        bus.accept(&mut connection);
        (connection, bus)
    }

    /// The next `count` bytes that the connection writes.
    fn read_bytes(&mut self, connection: &mut Connection, count: usize) -> Vec<u8> {
        connection.flush().expect("a write");
        let mut bytes = vec![0; count];
        self.stream.read_exact(&mut bytes).expect("its bytes");
        bytes
    }

    fn read_line(&mut self, connection: &mut Connection) -> String {
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            line.extend(self.read_bytes(connection, 1));
        }
        String::from_utf8(line).expect("a line of text")
    }

    fn write(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).expect("a write");
    }

    /// Answers the authentication and `Hello`.
    fn accept(&mut self, connection: &mut Connection) {
        let line = self.read_line(connection);
        assert!(line.starts_with("\0AUTH EXTERNAL "), "{line:?}");
        self.write(b"OK 0123456789abcdef0123456789abcdef\r\n");
        assert_eq!(self.read_line(connection), "NEGOTIATE_UNIX_FD\r\n");
        self.write(b"AGREE_UNIX_FD\r\n");
        assert_eq!(self.read_line(connection), "BEGIN\r\n");
        let hello = self.take_message(connection);
        assert_eq!(hello.member.as_deref(), Some("Hello"));
        let reply = Message::method_return(&hello, Body::new((":1.7",)).unwrap());
        self.write(&reply.encode(1).unwrap());
        assert!(connection.read().expect("a read").is_empty());
        assert_eq!(connection.unique_name(), Some(":1.7"));
    }

    /// The next whole message that the connection sends.
    fn take_message(&mut self, connection: &mut Connection) -> Message {
        let mut bytes = self.read_bytes(connection, FRAME_PREFIX);
        let length = frame_length(&bytes).unwrap().unwrap();
        bytes.extend(self.read_bytes(connection, length - FRAME_PREFIX));
        Message::decode(&bytes).expect("a message of the connection's")
    }
}

/// The length of the whole message that `prefix` begins, once enough of it came.
fn frame_length(prefix: &[u8]) -> Result<Option<usize>, crate::MessageError> {
    Ok(Frame::read(prefix)?.map(|frame| frame.length))
}

/// A signal numbered `serial`, whose body is a text of `size` bytes.
fn signal_bytes(serial: u32, size: usize) -> Vec<u8> {
    let body = Body::new((vec![b'x'; size],)).unwrap();
    let signal = Message::signal("/a", "org.uwui.Test", "Changed", body);
    signal.encode(serial).unwrap()
}

/// Reads until `count` messages came.
fn read_messages(connection: &mut Connection, count: usize) -> Vec<Message> {
    let mut messages = Vec::new();
    let until = Instant::now() + PATIENCE;
    while messages.len() < count {
        messages.extend(connection.read().expect("a read"));
        assert!(Instant::now() < until, "{} of {count} came", messages.len());
        std::thread::yield_now();
    }
    messages
}

/// The failure that the connection meets as it reads.
fn failure(connection: &mut Connection) -> ConnectionError {
    let until = Instant::now() + PATIENCE;
    loop {
        match connection.read() {
            Err(error) => return error,
            Ok(_) => assert!(Instant::now() < until, "the failure did not come"),
        }
    }
}
