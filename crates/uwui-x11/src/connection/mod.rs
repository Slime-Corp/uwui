//! What gives the messages an order: a connection, over any stream.
//!
//! It does no input or output of its own. Its caller gives it the bytes that come,
//! [`receive`](Connection::receive), takes the [messages](Connection::next_message) that they make, and puts on
//! the stream those [to send](Connection::to_send). So no call waits, and nothing happens between two calls: a
//! program sleeps on the stream until bytes come, or until it takes some where there are any to send.
//!
//! ```no_run
//! use std::io::{ErrorKind, Read, Write};
//! use std::net::TcpStream;
//!
//! use uwui_x11::connection::{Connection, Limits, Message, Opening, Progress};
//! use uwui_x11::protocol::{xfixes, xproto};
//!
//! # fn wait_for(_: &TcpStream, _to_write: bool) {}
//! /// Sends what the stream takes, and gives what has come: nothing where nothing has.
//! fn exchange(stream: &mut TcpStream, to_send: &[u8]) -> std::io::Result<(usize, Vec<u8>)> {
//!     let sent = match stream.write(to_send) {
//!         Err(error) if error.kind() == ErrorKind::WouldBlock => 0,
//!         sent => sent?,
//!     };
//!     let mut bytes = vec![0; 4096];
//!     let count = match stream.read(&mut bytes) {
//!         Err(error) if error.kind() == ErrorKind::WouldBlock => 0,
//!         Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
//!         count => count?,
//!     };
//!     bytes.truncate(count);
//!     Ok((sent, bytes))
//! }
//!
//! // Or a `UnixStream`, to `/tmp/.X11-unix/X9`.
//! let mut stream = TcpStream::connect("localhost:6009")?;
//! stream.set_nonblocking(true)?;
//!
//! let mut opening = Opening::new(b"", b"", &[&xfixes::EXTENSION], Limits::default())?;
//! let (mut connection, setup) = loop {
//!     // Sleeps until bytes come, or until the stream takes some, where there are any to send.
//!     wait_for(&stream, !opening.to_send().is_empty());
//!     let (sent, bytes) = exchange(&mut stream, opening.to_send())?;
//!     opening.sent(sent);
//!     opening.receive(&bytes)?;
//!     match opening.advance()? {
//!         Progress::Waiting(still) => opening = still,
//!         Progress::Open(connection, setup) => break (connection, setup),
//!     }
//! };
//!
//! let asked = connection.ask(&xproto::InternAtom { only_if_exists: false, name: b"WM_S0" })?;
//! loop {
//!     while let Some(message) = connection.next_message()? {
//!         match message {
//!             Message::Answer(answer) => {
//!                 if let Some(reply) = answer.to(asked) {
//!                     println!("WM_S0 is {}", reply?.atom);
//!                 }
//!             }
//!             Message::Failure(failure) => println!("{failure:?}"),
//!             Message::TooLong(request) => println!("the answer to {request} is lost"),
//!             Message::Happened(happened) => println!("{:?}", happened.event),
//!         }
//!     }
//!     wait_for(&stream, !connection.to_send().is_empty());
//!     let (sent, bytes) = exchange(&mut stream, connection.to_send())?;
//!     connection.sent(sent);
//!     connection.receive(&bytes)?;
//! }
//! # #[allow(unreachable_code)]
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What the server says is not trusted
//!
//! A server that lies ends in an error, [`Broken`], after which the connection gives no message and takes no request: an
//! answer that was not asked, one left out, a number out of order, an event longer than the [`Limits`]. An answer that is
//! longer may be true, and is [passed over](Message::TooLong), with all that comes in the length that it says. A server that says nothing more cannot be told from one
//! that is slow: a caller that wants to give up after a time looks at a clock itself, and one that reads the stream
//! sees its end.

mod error;
mod ids;
mod message;
mod opening;
mod queue;

use std::collections::VecDeque;
use std::ops::Range;

use crate::protocol::xproto::{GetInputFocus, Setup};
use crate::protocol::{EXTENSIONS, Event, xc_misc};
use crate::wire::{
    Extension, Malformed, Order, Question, Read, Reader, Request, Server, Unwritable, write_request,
};
pub use error::{Broken, Limits, NoId, Unread, Unsent};
use ids::{Ids, More};
pub use message::{Answer, Asked, Failure, Happened, Message, RequestNumber};
pub use opening::{NotOpened, Opening, Progress};
use queue::{NotAdded, Queue};

/// Who asked a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asker {
    Caller,
    /// The connection, so that numbers stay plain: see [`Connection::keep_numbers_plain`].
    Numbers,
    /// The connection, for more ids.
    Ids,
}

/// A connection to a server, open.
///
/// [`Opening`] makes one; the [module](self) shows how one is used.
#[derive(Debug)]
pub struct Connection {
    server: Server,
    versions: [Option<(u32, u32)>; EXTENSIONS.len()],
    limits: Limits,
    received: Queue,
    /// The bytes of the last message given, which go as the next is asked.
    given: usize,
    /// The bytes still to come of an answer that is too long, which are dropped as they do.
    dropped: u64,
    unsent: Queue,
    /// The questions without an answer, by their numbers, in order.
    questions: VecDeque<(u64, Asker)>,
    /// The number of the last request that was made.
    made: u64,
    /// The number of the last question.
    asked: u64,
    /// The number that the last message had.
    reached: u64,
    ids: Option<Ids>,
    broken: Option<Broken>,
}

/// A message, its place among the bytes that came.
enum Met {
    Answer(u64, Range<usize>),
    Failure(Failure),
    TooLong(u64),
    Happened(Happened),
}

impl Connection {
    /// One that was not set up: no request is made of it before.
    fn new(limits: Limits) -> Self {
        Self {
            server: Server::default(),
            versions: Default::default(),
            limits,
            received: Queue::default(),
            given: 0,
            dropped: 0,
            unsent: Queue::default(),
            questions: VecDeque::new(),
            made: 0,
            asked: 0,
            reached: 0,
            ids: None,
            broken: None,
        }
    }

    /// Keeps what the server says of itself.
    fn set_up(&mut self, setup: &Setup<'_>) -> Result<(), Malformed> {
        self.server
            .set_longest_request(setup.maximum_request_length);
        self.ids = Some(Ids::new(setup)?);
        Ok(())
    }

    /// Makes a request that has no answer.
    ///
    /// One that fails is told by a [`Message::Failure`] of its number, before any message of a later number: once
    /// such a message came, as the answer to a [`GetInputFocus`] asked right after, it did not fail.
    ///
    /// # Errors
    ///
    /// Where the request was not made. In a row of them, those before it were: a caller that needs all or none looks first at
    /// how much [`to_send`](Self::to_send) holds.
    pub fn send<O: Order>(&mut self, order: &O) -> Result<RequestNumber, Unsent> {
        self.keep_numbers_plain()?;
        self.write(order)
    }

    /// Makes a request that has an answer, a [`Message::Answer`], or a [`Message::Failure`] or a [`Message::TooLong`] in
    /// its place.
    ///
    /// # Errors
    ///
    /// Where the request was not made.
    pub fn ask<Q: Question>(&mut self, question: &Q) -> Result<Asked<Q::Lasting>, Unsent> {
        self.ask_for(question, Asker::Caller).map(Asked::new)
    }

    fn ask_for<Q: Question>(
        &mut self,
        question: &Q,
        asker: Asker,
    ) -> Result<RequestNumber, Unsent> {
        if self.questions.len() >= self.limits.questions {
            return Err(self.broken.map_or(Unsent::Full, Unsent::Broken));
        }
        let number = self.write(question)?;
        self.questions.push_back((number.0, asker));
        self.asked = number.0;
        Ok(number)
    }

    fn write<R: Request>(&mut self, request: &R) -> Result<RequestNumber, Unsent> {
        if let Some(broken) = self.broken {
            return Err(Unsent::Broken(broken));
        }
        let write = |to: &mut Vec<u8>| write_request(request, &self.server, to);
        let written = self.unsent.write(self.limits.unsent, write);
        written.map_err(|why| match why {
            NotAdded::Failed(why) => Unsent::Unwritable(why),
            NotAdded::TooLong => Unsent::Unwritable(Unwritable::TooLong),
            NotAdded::Full => Unsent::Full,
        })?;
        self.made += 1;
        Ok(RequestNumber(self.made))
    }

    /// Asks a question that has no use but its answer, before an order that would leave too many without one.
    ///
    /// A message says the last 16 bits of its number alone. As a question is always answered, no message is then
    /// 65,536 or more after the one before it, and its whole number is known.
    fn keep_numbers_plain(&mut self) -> Result<(), Unsent> {
        // The order takes the next number, and a question must still fit after it.
        let next_question = self.made + 2;
        if next_question - self.asked > u64::from(u16::MAX) {
            self.ask_for(&GetInputFocus, Asker::Numbers)?;
        }
        Ok(())
    }

    /// An id for something that this client is about to make.
    ///
    /// Once all were given, which takes two million with the servers in use, the server is asked which are free, by its
    /// extension XC-MISC. It knows those that requests made before then used: one that is given here and not
    /// used by the time that this says [`NoId::Waiting`] may be given again.
    ///
    /// # Errors
    ///
    /// Where there is none to give now.
    pub fn new_id(&mut self) -> Result<u32, NoId> {
        let ids = self.ids.as_mut().ok_or(NoId::AllUsed)?;
        if let Some(id) = ids.take() {
            return Ok(id);
        }
        if let Some(broken) = self.broken {
            return Err(NoId::Unsent(Unsent::Broken(broken)));
        }
        match ids.more {
            More::Asked => return Err(NoId::Waiting),
            // The next call asks again: something may be destroyed by then.
            More::None => {
                ids.more = More::NotAsked;
                return Err(NoId::AllUsed);
            }
            More::NotAsked => {}
        }
        match self.ask_for(&xc_misc::GetXidRange, Asker::Ids) {
            Ok(_) => {}
            Err(Unsent::Unwritable(Unwritable::NoExtension(_))) => return Err(NoId::AllUsed),
            Err(why) => return Err(NoId::Unsent(why)),
        }
        if let Some(ids) = &mut self.ids {
            ids.more = More::Asked;
        }
        Err(NoId::Waiting)
    }

    /// The bytes to put on the stream, in order. None: there is nothing to wait for before writing.
    #[must_use]
    pub fn to_send(&self) -> &[u8] {
        self.unsent.held()
    }

    /// Says that the first `count` bytes [to send](Self::to_send) are on the stream.
    pub fn sent(&mut self, count: usize) {
        self.unsent.pass(count);
    }

    /// Takes bytes that came from the stream, all of them, cut anywhere: the connection holds less than
    /// [`Limits::received`] before, and as many more as its caller reads at once.
    ///
    /// Reading the stream only once [`next_message`](Self::next_message) gives none leaves room for any packet. Those that
    /// come once the connection is broken are dropped.
    ///
    /// # Errors
    ///
    /// Where as many as [`Limits::received`] wait to be read. None of `bytes` was taken.
    pub fn receive(&mut self, bytes: &[u8]) -> Result<(), Unread> {
        if self.broken.is_some() {
            return Ok(());
        }
        // The last message given is done with.
        self.received.pass(std::mem::take(&mut self.given));
        // Less than one packet is left once every message was read, which is within the limit: the rest of it
        // is always taken, however many bytes come with it.
        if self.received.held().len() >= self.limits.received {
            return Err(Unread);
        }
        // What is dropped follows all that is held.
        let dropped =
            usize::try_from(self.dropped).map_or(bytes.len(), |left| left.min(bytes.len()));
        self.dropped -= dropped as u64;
        self.received.add(&bytes[dropped..]);
        Ok(())
    }

    /// The next message among the bytes that came. None: the rest of it did not come yet.
    ///
    /// A caller that stops before none is left comes back by itself: the stream does not wake it for bytes that it gave
    /// already.
    ///
    /// # Errors
    ///
    /// Where the server sent what cannot be. Every later call says so too.
    pub fn next_message(&mut self) -> Result<Option<Message<'_>>, Broken> {
        if let Some(broken) = self.broken {
            return Err(broken);
        }
        let met = self.meet().inspect_err(|&broken| {
            self.broken = Some(broken);
            self.received = Queue::default();
            self.given = 0;
        })?;
        Ok(met.map(|met| match met {
            Met::Answer(number, place) => Message::Answer(Answer {
                request: RequestNumber(number),
                packet: &self.received.held()[place],
            }),
            Met::Failure(failure) => Message::Failure(failure),
            Met::TooLong(number) => Message::TooLong(RequestNumber(number)),
            Met::Happened(happened) => Message::Happened(happened),
        }))
    }

    /// The next message that is the caller's: those that the connection asked for itself are kept from it.
    fn meet(&mut self) -> Result<Option<Met>, Broken> {
        loop {
            self.received.pass(std::mem::take(&mut self.given));
            let held = self.received.held();
            let Some(said) = packet_length(held) else {
                return Ok(None);
            };
            // Told at once: the rest might never come.
            let is_too_long = said > self.limits.received as u64;
            let length = usize::try_from(said).map_or(held.len(), |said| said.min(held.len()));
            if !is_too_long && (length as u64) < said {
                return Ok(None);
            }
            let packet = &held[..length];
            // The one place that says what a packet is. The highest bit says that another client made up an event.
            let (first, is_from_a_client) = (packet[0], packet[0] & 0x80 != 0);
            let number = match first {
                0 | 1 => self.whole_number(packet)?,
                // The one event without a number: those two bytes are its own, or whatever the client chose.
                _ if first & 0x7f == KEYMAP_NOTIFY => self.reached,
                _ => self.whole_number(packet)?,
            };
            let question = self.questions.front().copied();
            if question.is_some_and(|(asked, _)| asked < number) {
                return Err(Broken::Unanswered);
            }
            let answered = question.filter(|&(asked, _)| asked == number && first <= 1);
            let met = match first {
                _ if is_too_long => match answered {
                    Some((_, Asker::Caller)) => Met::TooLong(number),
                    _ => return Err(Broken::TooLong),
                },
                0 => Met::Failure(Failure::read(RequestNumber(number), packet)?),
                1 if answered.is_none() => return Err(Broken::NotAsked),
                1 => Met::Answer(number, 0..length),
                _ => Met::Happened(Happened {
                    event: Event::read(packet, &self.server)?,
                    is_from_a_client,
                    request: RequestNumber(number),
                }),
            };
            self.reached = number;
            self.given = length;
            self.dropped = said - length as u64;
            let Some((_, asker)) = answered else {
                return Ok(Some(met));
            };
            self.questions.pop_front();
            match asker {
                Asker::Caller => return Ok(Some(met)),
                Asker::Numbers => {}
                Asker::Ids => {
                    // One that failed, or that does not hold what it says, gives none.
                    let free = Read::read(&mut Reader::new(&self.received.held()[..length]));
                    let none = xc_misc::GetXidRangeReply {
                        start_id: 0,
                        count: 0,
                    };
                    let free = free.ok().filter(|_| first == 1).unwrap_or(none);
                    if let Some(ids) = &mut self.ids {
                        ids.fill(&free);
                    }
                }
            }
        }
    }

    /// The whole number that a packet says the last 16 bits of, in its third and fourth bytes.
    fn whole_number(&self, packet: &[u8]) -> Result<u64, Broken> {
        let said = u16::from_ne_bytes([packet[2], packet[3]]);
        // Never 65,536 or more after the last one: see `keep_numbers_plain`.
        let after = said.wrapping_sub(self.reached as u16);
        let number = self.reached + u64::from(after);
        if number > self.made {
            return Err(Broken::OutOfOrder);
        }
        Ok(number)
    }

    /// What the server said of its extensions and of the longest request that it takes.
    #[must_use]
    pub fn server(&self) -> &Server {
        &self.server
    }

    /// The version of `extension` that the server speaks with this client, at the most the one that this crate
    /// has the messages of. None where the server does not have it, or it was neither among those wanted nor one of the two
    /// that the connection uses itself, or the server did not tell its version.
    #[must_use]
    pub fn version(&self, extension: &Extension) -> Option<(u32, u32)> {
        self.versions[extension.place]
    }

    /// The longest request, in bytes, that both the server and [`Limits::unsent`] take, its header included: 24 bytes
    /// for a [`ChangeProperty`](crate::protocol::xproto::ChangeProperty), 28 past 262,140.
    ///
    /// The most, not a good size: one request as long as [`Limits::unsent`] leaves no room for any other. What sends
    /// much data in pieces takes smaller ones.
    #[must_use]
    pub fn longest_request(&self) -> usize {
        self.server.longest_request().min(self.limits.unsent)
    }
}

const KEYMAP_NOTIFY: u8 = 11;

/// The one event that may be longer than 32 bytes, which extensions share.
const GENERIC_EVENT: u8 = 35;

const SHORTEST_PACKET: usize = 32;

/// How many bytes the packet at the start of `bytes` says that it takes. None: it did not say it yet.
fn packet_length(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < SHORTEST_PACKET {
        return None;
    }
    // An answer says how much follows its first 32 bytes, in units of 4 bytes. So does an event of the longer
    // form, whoever sent it: a server that passes on a client's writes as many bytes as the client said.
    let is_longer = bytes[0] == 1 || bytes[0] & 0x7f == GENERIC_EVENT;
    let units = u32::from_ne_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let more = if is_longer { u64::from(units) * 4 } else { 0 };
    Some(SHORTEST_PACKET as u64 + more)
}
