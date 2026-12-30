//! A connection to a bus: a Unix socket, SASL's EXTERNAL authentication, `Hello`, then messages both ways.

use std::collections::VecDeque;
use std::io::{self, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;

use rustix::io::Errno;
use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendFlags,
    SocketAddrUnix, SocketFlags, SocketType, recvmsg,
};
use thiserror::Error;

use crate::address::{Address, Socket};
use crate::descriptors::{Arrived, MAX_DESCRIPTORS, MAX_PASSED};
use crate::message::{Body, Frame, Kind, Message, MessageError};
use crate::{BUS_INTERFACE, BUS_NAME, BUS_PATH};

/// The most bytes that wait to be written: 8 MiB, two of the longest messages.
pub const MAX_UNSENT: usize = 8 << 20;

/// What [`Connection::read`] reads before it gives what came, so that a bus never holds its owner's loop: 1 MiB, where
/// each message, each byte of its header, whose fields are read one by one, and each file descriptor count for more
/// than the bytes that came, about what they cost beside them.
pub(crate) const READ_BUDGET: usize = 1 << 20;
const MESSAGE_COST: usize = 1 << 10;
const HEADER_BYTE_COST: usize = 8;
const DESCRIPTOR_COST: usize = READ_BUDGET / MAX_DESCRIPTORS;

/// The longest line of the authentication.
pub(crate) const MAX_AUTH_LINE: usize = 512;

/// How much is read from the socket at a time, and the most memory that an idle connection keeps for its reads, and
/// for its writes.
pub(crate) const CHUNK: usize = 16 * 1024;

/// Whether a connection takes the file descriptors that messages bring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::exhaustive_enums, reason = "a connection takes them or not")]
pub enum Descriptors {
    /// None: the system closes them as they come, and their message is given without them. The bus is not told, since
    /// one, dbus-broker, disconnects who cannot take those of a signal that it asked for.
    Refused,
    /// 64 at most with a message, each closed unless its message's owner takes it.
    Accepted,
}

/// Why a connection failed, or refused a message.
#[derive(Clone, Debug, Error)]
#[non_exhaustive]
pub enum ConnectionError {
    /// The socket could not be made, reached, read or written.
    #[error("the bus's socket failed")]
    Io(#[source] Arc<io::Error>),
    /// The bus has too many connections to answer yet, and Linux says nothing when it has room again: connect once more
    /// a little later, after 10 ms for instance.
    #[error("the bus has too many connections to answer: connect again a little later")]
    Busy,
    /// The bus closed the connection.
    #[error("the bus closed the connection")]
    Closed,
    /// The bus refused the connection, saying why.
    #[error("the bus refused the connection: {0}")]
    Refused(String),
    /// A message that cannot be sent, or one that leaves what the bus sends impossible to follow.
    #[error(transparent)]
    Message(#[from] MessageError),
    /// More than [`MAX_UNSENT`] bytes would wait to be written. The connection goes on.
    #[error("more than {MAX_UNSENT} bytes would wait for the bus to read them")]
    Full,
}

impl From<Errno> for ConnectionError {
    fn from(error: Errno) -> ConnectionError {
        ConnectionError::Io(Arc::new(error.into()))
    }
}

/// Where a connection is.
#[derive(Debug)]
enum Stage {
    /// The bus's answer to the authentication is awaited.
    Authenticating,
    /// Its answer about the file descriptors is.
    Negotiating,
    /// Messages come.
    Running,
    Failed(ConnectionError),
}

/// A connection to a bus, which never waits and runs no thread.
///
/// Its owner watches its socket, [`AsFd::as_fd`], in its own loop, for reading always, and for writing while
/// [`wants_write`](Connection::wants_write). It then calls [`read`](Connection::read), which gives the messages that
/// came, and [`flush`](Connection::flush). Nothing happens between: a bus that is quiet costs nothing.
///
/// A message may be sent at once: it waits in order behind the authentication and `Hello`. A connection that fails
/// stays so, and every later call says why.
#[derive(Debug)]
pub struct Connection {
    socket: OwnedFd,
    descriptors: Descriptors,
    stage: Stage,
    /// What came and is not yet a whole line or message.
    unread: Vec<u8>,
    /// How many bytes of a message too long to be held are still to come: they are let go as they do.
    passing: usize,
    /// How many bytes came before `unread`, since the connection's first.
    consumed: u64,
    arrived: Arrived,
    unsent: VecDeque<u8>,
    /// Whether the bus takes nothing more, while what it sent before may still be read.
    hung_up: bool,
    next_serial: u32,
    hello_serial: u32,
    unique_name: Option<String>,
}

impl Connection {
    /// Connects to the bus at `address`, without waiting, to the first of its sockets that answers.
    ///
    /// # Errors
    ///
    /// When none does; [`ConnectionError::Busy`] when one would, later.
    pub fn connect(
        address: &Address,
        descriptors: Descriptors,
    ) -> Result<Connection, ConnectionError> {
        let mut failed = ConnectionError::Closed;
        for socket in &address.sockets {
            match reach(socket) {
                Ok(socket) => return Connection::over(socket, descriptors),
                Err(_) if matches!(failed, ConnectionError::Busy) => {}
                // Linux's answer for a Unix socket whose queue of connections is full: nothing is under way.
                Err(Errno::AGAIN) => failed = ConnectionError::Busy,
                Err(error) => failed = error.into(),
            }
        }
        Err(failed)
    }

    /// A connection over `socket`, a Unix socket already connected to a bus.
    ///
    /// # Errors
    ///
    /// None today: what the socket refuses is told by the first call that uses it.
    pub fn over(
        socket: impl Into<OwnedFd>,
        descriptors: Descriptors,
    ) -> Result<Connection, ConnectionError> {
        let mut connection = Connection {
            socket: socket.into(),
            descriptors,
            stage: Stage::Authenticating,
            unread: Vec::new(),
            passing: 0,
            consumed: 0,
            arrived: Arrived::default(),
            unsent: VecDeque::new(),
            hung_up: false,
            next_serial: 1,
            hello_serial: 0,
            unique_name: None,
        };
        // SASL's EXTERNAL: the bus reads the user from the socket itself, as the first byte, a zero, comes; the line
        // names the same user, its number in hexadecimal digits of its decimal ones. What follows does not wait for the
        // bus's answers, as systemd's client does not, and dbus-daemon and dbus-broker both take it: waiting would cost
        // one wake of the loop for each.
        let user = rustix::process::geteuid().as_raw().to_string();
        let user: String = user.bytes().map(|byte| format!("{byte:02x}")).collect();
        let lines = format!("\0AUTH EXTERNAL {user}\r\nNEGOTIATE_UNIX_FD\r\nBEGIN\r\n");
        connection.unsent.extend(lines.into_bytes());
        let hello = Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, "Hello", Body::empty());
        connection.hello_serial = connection.send(&hello)?;
        Ok(connection)
    }

    /// The name that the bus gave this connection, `:1.42`, once it answered.
    pub fn unique_name(&self) -> Option<&str> {
        self.unique_name.as_deref()
    }

    /// Why it failed, if it did.
    pub fn failure(&self) -> Option<&ConnectionError> {
        match &self.stage {
            Stage::Failed(error) => Some(error),
            _ => None,
        }
    }

    /// Whether bytes wait to be written: its owner then watches the socket for writing, and calls
    /// [`flush`](Connection::flush).
    pub fn wants_write(&self) -> bool {
        !self.unsent.is_empty() && self.failure().is_none()
    }

    /// Sends `message`: gives it the next serial, which is returned for its reply to be known, and queues it.
    /// [`flush`](Connection::flush) writes it.
    ///
    /// # Errors
    ///
    /// When a bus would disconnect this program for it ([`Message::encode`]), or when too much waits already
    /// ([`ConnectionError::Full`]): the connection goes on. When the connection failed before.
    pub fn send(&mut self, message: &Message) -> Result<u32, ConnectionError> {
        self.check()?;
        if self.hung_up {
            return Err(ConnectionError::Closed);
        }
        let serial = self.next_serial;
        let bytes = message.encode(serial)?;
        if self.unsent.len() + bytes.len() > MAX_UNSENT {
            return Err(ConnectionError::Full);
        }
        // From 1 to the last and round again, past 0, which is never one.
        self.next_serial = serial.checked_add(1).unwrap_or(1);
        self.unsent.extend(bytes);
        Ok(serial)
    }

    /// Writes what waits, as much as the socket takes now. When the bus takes nothing more but what it sent before is
    /// still to be read, its reasons among it, [`read`](Connection::read) gives that, then says that the bus is gone.
    ///
    /// # Errors
    ///
    /// When the connection failed, now or before.
    pub fn flush(&mut self) -> Result<(), ConnectionError> {
        self.check()?;
        while !self.unsent.is_empty() {
            let (front, _) = self.unsent.as_slices();
            // No signal for a bus that is gone: the error says it.
            let flags = SendFlags::DONTWAIT | SendFlags::NOSIGNAL;
            match rustix::net::send(&self.socket, front, flags) {
                Ok(written) => drop(self.unsent.drain(..written)),
                Err(Errno::AGAIN) => return Ok(()),
                Err(Errno::INTR) => {}
                Err(Errno::PIPE | Errno::CONNRESET) => {
                    self.hung_up = true;
                    self.unsent = VecDeque::new();
                    // Were nothing to read, nothing would call `read`: a bus may take no more and keep its socket open.
                    if !self.has_more_to_read() {
                        return Err(self.fail(ConnectionError::Closed));
                    }
                }
                Err(error) => return Err(self.fail(error.into())),
            }
        }
        if self.unsent.capacity() > CHUNK {
            self.unsent = VecDeque::new();
        }
        Ok(())
    }

    /// Reads what came, and gives the messages that are whole, in order; the answer to `Hello` is kept. It reads some 1
    /// MiB at most, and less when it brings many messages, long headers or many file descriptors: the socket stays ready
    /// for reading when more waits.
    ///
    /// A malformed message is left out, and logged. One that is given without what it should hold tells whoever waits
    /// for a reply that it came: one longer than [`MAX_MESSAGE`](crate::MAX_MESSAGE), whose arguments are an error to
    /// read, and one whose file descriptors did not all come, because this process may open no more for instance, or
    /// are more than 64, which has none.
    ///
    /// # Errors
    ///
    /// When the connection failed, now or before. Messages that came before it failed are given first: the next call
    /// says it, and [`failure`](Connection::failure) at once. Look there after each call, since the socket of a
    /// connection that failed may stay silent.
    pub fn read(&mut self) -> Result<Vec<Message>, ConnectionError> {
        self.check()?;
        let mut messages = Vec::new();
        let mut budget = READ_BUDGET;
        while budget > 0 {
            let cost = match self.receive() {
                Ok((0, _)) => Err(ConnectionError::Closed),
                Ok((length, descriptors)) => match self.take_all(&mut messages) {
                    Ok(_) if self.arrived.overflows() => Err(MessageError::malformed(
                        "more file descriptors than one message may bring",
                    )
                    .into()),
                    taken => taken.map(|cost| length + cost + descriptors * DESCRIPTOR_COST),
                },
                Err(Errno::AGAIN) => break,
                Err(Errno::INTR) => Ok(0),
                Err(Errno::CONNRESET) => Err(ConnectionError::Closed),
                Err(error) => Err(error.into()),
            };
            match cost {
                Ok(cost) => budget = budget.saturating_sub(cost),
                Err(error) => {
                    self.fail(error);
                    break;
                }
            }
        }
        // All that a bus sent before it hung up was given: were this left to the next call, nothing would bring it.
        if self.hung_up && self.failure().is_none() && !self.has_more_to_read() {
            self.fail(ConnectionError::Closed);
        }
        if self.unread.is_empty() && self.unread.capacity() > CHUNK {
            self.unread = Vec::new();
        }
        match self.failure() {
            Some(error) if messages.is_empty() => Err(error.clone()),
            _ => Ok(messages),
        }
    }

    /// Adds to `unread` what one read of the socket gives, and to `arrived` the descriptors that came beside: how many
    /// bytes, none at the stream's end, and how many descriptors.
    fn receive(&mut self) -> Result<(usize, usize), Errno> {
        let length = self.unread.len();
        self.unread.resize(length + CHUNK, 0);
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(MAX_PASSED))];
        // Without room for them, Linux closes what a peer sends unasked.
        let mut control = match self.descriptors {
            Descriptors::Refused => RecvAncillaryBuffer::default(),
            Descriptors::Accepted => RecvAncillaryBuffer::new(&mut space),
        };
        let received = recvmsg(
            &self.socket,
            &mut [IoSliceMut::new(&mut self.unread[length..])],
            &mut control,
            RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC,
        );
        let count = received.as_ref().map_or(0, |received| received.bytes);
        self.unread.truncate(length + count);
        // The system closed some of them, or all: they count for one.
        let mut descriptors = usize::from(received?.flags.contains(ReturnFlags::CTRUNC));
        let end = self.consumed + (length + count) as u64;
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(came) = message {
                for descriptor in came {
                    self.arrived.add(end, descriptor);
                    descriptors += 1;
                }
            }
        }
        Ok((count, descriptors))
    }

    /// Whether the socket is ready for reading: bytes wait there, or its end, or its failure.
    fn has_more_to_read(&self) -> bool {
        let flags = RecvFlags::DONTWAIT | RecvFlags::PEEK;
        rustix::net::recv(&self.socket, &mut [0_u8; 1][..], flags).err() != Some(Errno::AGAIN)
    }

    /// Takes from what came the lines of the authentication, then the messages, those to give added to `messages`: what
    /// they cost beside their bytes, those that are left out among them.
    fn take_all(&mut self, messages: &mut Vec<Message>) -> Result<usize, ConnectionError> {
        while !matches!(self.stage, Stage::Running) {
            let Some(line) = self.take_line()? else {
                return Ok(0);
            };
            self.stage = match self.stage {
                Stage::Authenticating if line.starts_with("OK ") => Stage::Negotiating,
                Stage::Negotiating if line == "AGREE_UNIX_FD" => Stage::Running,
                Stage::Negotiating if line.starts_with("ERROR") => {
                    tracing::debug!(answer = %line, "the bus passes no file descriptor");
                    Stage::Running
                }
                _ => return Err(ConnectionError::Refused(line)),
            };
        }
        let mut start = 0;
        let mut cost = 0;
        let result = loop {
            let passed = self.passing.min(self.unread.len() - start);
            start += passed;
            self.passing -= passed;
            let rest = &self.unread[start..];
            let frame = match Frame::read(rest) {
                Ok(Some(frame)) if frame.held() <= rest.len() => frame,
                Ok(_) => break Ok(cost),
                Err(error) => break Err(error.into()),
            };
            let read = Message::decode_held(&rest[..frame.held()]);
            start += frame.held();
            self.passing = frame.length - frame.held();
            cost += MESSAGE_COST + frame.header() * HEADER_BYTE_COST;
            let end = self.consumed + start as u64;
            if let Err(error) = self.take_message(read, end, messages) {
                break Err(error);
            }
        };
        // What is left begins one message, of which no more is awaited than what is held of it.
        self.let_go(start);
        result
    }

    /// The first line of what came, once whole.
    fn take_line(&mut self) -> Result<Option<String>, ConnectionError> {
        // A line past the bound is refused whether its end came with it or not.
        let end = self
            .unread
            .windows(2)
            .take(MAX_AUTH_LINE)
            .position(|pair| pair == b"\r\n");
        let Some(end) = end else {
            if self.unread.len() > MAX_AUTH_LINE {
                return Err(ConnectionError::Refused(
                    "it answers the authentication by a line that has no end".to_owned(),
                ));
            }
            return Ok(None);
        };
        let line = String::from_utf8_lossy(&self.unread[..end]).into_owned();
        self.let_go(end + 2);
        Ok(Some(line))
    }

    /// Lets go of the first `count` bytes of what came, read or passed, and closes the descriptors that came beside
    /// them and that no message took.
    fn let_go(&mut self, count: usize) {
        self.unread.drain(..count);
        self.consumed += count as u64;
        self.arrived.take(self.consumed, 0);
    }

    /// Adds to `messages` the message `read`, which ends before the byte `end` of the stream, with its descriptors;
    /// keeps the answer to `Hello`.
    fn take_message(
        &mut self,
        read: Result<(Message, u32), MessageError>,
        end: u64,
        messages: &mut Vec<Message>,
    ) -> Result<(), ConnectionError> {
        let (mut message, announced) = match read {
            Ok(read) => read,
            Err(error) => {
                // Closes those that came with it, or the next message in this read would count them as its own.
                self.arrived.take(end, 0);
                if !matches!(error, MessageError::UnknownKind(_)) {
                    tracing::warn!(%error, "a message from the bus is dropped");
                }
                return Ok(());
            }
        };
        if self.descriptors == Descriptors::Accepted {
            let announced = usize::try_from(announced).unwrap_or(usize::MAX);
            match self.arrived.take(end, announced) {
                Some(descriptors) => message.give_descriptors(descriptors),
                None => tracing::warn!(
                    announced,
                    sender = message.sender.as_deref(),
                    "a message from the bus comes without its file descriptors: too many, or not all came"
                ),
            }
        }
        if self.unique_name.is_none() && message.reply_serial == Some(self.hello_serial) {
            if message.kind == Kind::Error {
                return Err(ConnectionError::Refused(message.error_text()));
            }
            let (name,) = message.body::<(String,)>()?;
            self.unique_name = Some(name);
            return Ok(());
        }
        messages.push(message);
        Ok(())
    }

    /// The bytes of memory that it keeps for its reads, and for its writes.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> (usize, usize) {
        (self.unread.capacity(), self.unsent.capacity())
    }

    /// Whether it goes on.
    fn check(&self) -> Result<(), ConnectionError> {
        self.failure().map_or(Ok(()), |error| Err(error.clone()))
    }

    /// Ends the connection for `error`, which it gives back, and lets go of what it held.
    fn fail(&mut self, error: ConnectionError) -> ConnectionError {
        self.stage = Stage::Failed(error.clone());
        self.arrived = Arrived::default();
        self.unread = Vec::new();
        self.unsent = VecDeque::new();
        error
    }
}

impl AsFd for Connection {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }
}

/// A socket connected to `socket`: a Unix socket connects at once or not at all.
fn reach(socket: &Socket) -> Result<OwnedFd, Errno> {
    let address = match socket {
        Socket::Path(path) => SocketAddrUnix::new(path)?,
        Socket::Abstract(name) => SocketAddrUnix::new_abstract_name(name)?,
    };
    let socket = rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        None,
    )?;
    rustix::net::connect(&socket, &address)?;
    Ok(socket)
}
