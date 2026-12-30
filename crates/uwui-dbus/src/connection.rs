//! A connection to a bus: a Unix socket, SASL's EXTERNAL authentication, `Hello`, then messages both ways.

use std::collections::VecDeque;
use std::io::{self, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;

use rustix::io::Errno;
use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendFlags, SocketAddrUnix,
    SocketFlags, SocketType, recvmsg,
};
use thiserror::Error;

use crate::address::{Address, Socket};
use crate::descriptors::{Arrived, MAX_DESCRIPTORS, MAX_PASSED};
use crate::message::{Body, Kind, Message, MessageError};
use crate::{BUS_INTERFACE, BUS_NAME, BUS_PATH};

/// The most bytes that wait to be written: 8 MiB, two of the longest messages.
pub const MAX_UNSENT: usize = 8 << 20;

/// The most bytes that [`Connection::read`] reads before it gives what came: 1 MiB, so that a bus never holds its
/// owner's loop.
pub(crate) const READ_BUDGET: usize = 1 << 20;

/// The longest line of the authentication.
pub(crate) const MAX_AUTH_LINE: usize = 512;

/// How much is read from the socket at a time, and the most memory that an idle connection keeps for its reads, and
/// for its writes.
pub(crate) const CHUNK: usize = 16 * 1024;

/// Whether a connection takes the file descriptors that messages bring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::exhaustive_enums, reason = "a connection takes them or not")]
pub enum Descriptors {
    /// None: the bus keeps from this connection the messages that bring some.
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
/// A message may be sent at once: it waits in order behind the authentication and `Hello`. A connection that fails stays
/// so, and every later call says why.
#[derive(Debug)]
pub struct Connection {
    socket: OwnedFd,
    descriptors: Descriptors,
    stage: Stage,
    /// What came and is not yet a whole line or message.
    unread: Vec<u8>,
    /// How many bytes came before `unread`, since the connection's first.
    consumed: u64,
    arrived: Arrived,
    unsent: VecDeque<u8>,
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
            consumed: 0,
            arrived: Arrived::default(),
            unsent: VecDeque::new(),
            next_serial: 1,
            hello_serial: 0,
            unique_name: None,
        };
        // SASL's EXTERNAL: the bus reads the user from the socket itself, as the first byte, a zero, comes; the line
        // names the same user, its number in hexadecimal digits of its decimal ones. What follows does not wait for the
        // bus's answers: it would only be written later, one wake of the loop for each.
        let user = rustix::process::geteuid().as_raw().to_string();
        let user: String = user.bytes().map(|byte| format!("{byte:02x}")).collect();
        let negotiate = match descriptors {
            Descriptors::Refused => "",
            Descriptors::Accepted => "NEGOTIATE_UNIX_FD\r\n",
        };
        let lines = format!("\0AUTH EXTERNAL {user}\r\n{negotiate}BEGIN\r\n");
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

    /// Writes what waits, as much as the socket takes now.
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
                    return Err(self.fail(ConnectionError::Closed));
                }
                Err(error) => return Err(self.fail(error.into())),
            }
        }
        if self.unsent.capacity() > CHUNK {
            self.unsent = VecDeque::new();
        }
        Ok(())
    }

    /// Reads what came, and gives the messages that are whole, in order; the answer to `Hello` is kept. It reads 1 MiB at
    /// most, and stops once the messages that it gives hold 64 file descriptors: the socket stays ready for reading when
    /// more waits.
    ///
    /// A malformed message is left out, and logged. One whose file descriptors did not all come, because this process may
    /// open no more for instance, or which brings more than 64, is given without any: its body then fails to read where
    /// it names one, so that whoever waits for a reply hears of it.
    ///
    /// # Errors
    ///
    /// When the connection failed, now or before. Messages that came before it failed are given first: the next call
    /// says it.
    pub fn read(&mut self) -> Result<Vec<Message>, ConnectionError> {
        self.check()?;
        let mut messages = Vec::new();
        let mut budget = READ_BUDGET;
        let mut held = 0;
        while budget > 0 && held < MAX_DESCRIPTORS {
            let known = messages.len();
            let result = match self.receive() {
                Ok(0) => Err(ConnectionError::Closed),
                Ok(length) => {
                    budget = budget.saturating_sub(length);
                    self.take_all(&mut messages)
                }
                Err(Errno::AGAIN) => break,
                Err(Errno::INTR) => Ok(()),
                Err(Errno::CONNRESET) => Err(ConnectionError::Closed),
                Err(error) => Err(error.into()),
            };
            held += messages[known..]
                .iter()
                .map(Message::descriptor_count)
                .sum::<usize>();
            if let Err(error) = result {
                self.fail(error);
                break;
            }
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
    /// bytes, none at the stream's end.
    fn receive(&mut self) -> Result<usize, Errno> {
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
        received?;
        let end = self.consumed + (length + count) as u64;
        for message in control.drain() {
            if let RecvAncillaryMessage::ScmRights(descriptors) = message {
                for descriptor in descriptors {
                    self.arrived.add(end, descriptor);
                }
            }
        }
        Ok(count)
    }

    /// Takes from what came the lines of the authentication, then the whole messages, added to `messages`.
    fn take_all(&mut self, messages: &mut Vec<Message>) -> Result<(), ConnectionError> {
        while !matches!(self.stage, Stage::Running) {
            let Some(line) = self.take_line()? else {
                return Ok(());
            };
            self.stage = match (&self.stage, self.descriptors) {
                (Stage::Authenticating, _) if !line.starts_with("OK ") => {
                    return Err(ConnectionError::Refused(line));
                }
                (Stage::Authenticating, Descriptors::Accepted) => Stage::Negotiating,
                (Stage::Negotiating, _) if line.starts_with("ERROR") => {
                    tracing::debug!(answer = %line, "the bus passes no file descriptor");
                    Stage::Running
                }
                (Stage::Negotiating, _) if line != "AGREE_UNIX_FD" => {
                    return Err(ConnectionError::Refused(line));
                }
                _ => Stage::Running,
            };
        }
        let mut start = 0;
        let result = loop {
            let rest = &self.unread[start..];
            let length = match Message::frame_length(rest) {
                Ok(Some(length)) if length <= rest.len() => length,
                Ok(_) => break Ok(()),
                Err(error) => break Err(error.into()),
            };
            let read = Message::decode_announced(&rest[..length]);
            start += length;
            if let Err(error) = self.take_message(read, start, messages) {
                break Err(error);
            }
        };
        // What is left begins one message, which its frame's length bounds.
        self.unread.drain(..start);
        self.consumed += start as u64;
        if result.is_ok() && self.arrived.overflows() {
            return Err(MessageError::malformed(
                "more file descriptors than one message may bring",
            )
            .into());
        }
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
        self.unread.drain(..end + 2);
        self.consumed += end as u64 + 2;
        Ok(Some(line))
    }

    /// Adds to `messages` the message `read`, which ends before the byte `end` of what came, with its descriptors; keeps
    /// the answer to `Hello`.
    fn take_message(
        &mut self,
        read: Result<(Message, u32), MessageError>,
        end: usize,
        messages: &mut Vec<Message>,
    ) -> Result<(), ConnectionError> {
        let end = self.consumed + end as u64;
        let (mut message, announced) = match read {
            Ok(read) => read,
            Err(error) => {
                // Closes those that came with it.
                self.arrived.take(end, 0);
                if !matches!(error, MessageError::UnknownKind(_)) {
                    tracing::warn!(%error, "a message from the bus is dropped");
                }
                return Ok(());
            }
        };
        let announced = usize::try_from(announced).unwrap_or(usize::MAX);
        match self.arrived.take(end, announced) {
            Some(descriptors) => message.give_descriptors(descriptors),
            None => tracing::warn!(
                announced,
                sender = message.sender.as_deref(),
                "a message from the bus comes without its file descriptors: too many, or not all came"
            ),
        }
        if self.unique_name.is_none() && message.reply_serial == Some(self.hello_serial) {
            return match message.body::<(String,)>() {
                Ok((name,)) if message.kind == Kind::MethodReturn => {
                    self.unique_name = Some(name);
                    Ok(())
                }
                Ok(_) => Err(ConnectionError::Refused(message.error_text())),
                Err(error) => Err(error.into()),
            };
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
