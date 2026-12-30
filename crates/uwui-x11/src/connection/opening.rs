use std::collections::VecDeque;
use std::fmt;

use super::{Broken, Connection, Limits, Message, RequestNumber, Unread, Unsent};
use crate::protocol::xproto::{self, Setup, SetupAuthenticate, SetupFailed, SetupRequest};
use crate::protocol::{bigreq, composite, res, sync, xc_misc, xfixes};
use crate::wire::{Extension, Malformed, Numbers, Question, Read, Reader, Unwritable, Write, fit};

/// A connection that opens: the server says what it is, then which extensions it has.
///
/// It takes three round trips. Like a [`Connection`], it does no input or output of its own.
#[derive(Debug)]
pub struct Opening {
    connection: Connection,
    wanted: Vec<&'static Extension>,
    /// What the server said of itself, once it did.
    setup: Option<Vec<u8>>,
    /// The questions without an answer, in order, all of one kind: the numbers of the extensions, then their
    /// versions.
    asked: VecDeque<(&'static Extension, RequestNumber)>,
    knows_numbers: bool,
}

/// Where an [`Opening`] stands.
#[derive(Debug)]
#[allow(clippy::exhaustive_enums, reason = "it is open, or not yet")]
pub enum Progress {
    /// It has something to send, or waits for what the server says.
    Waiting(Opening),
    /// It is done. The bytes are what the server said of itself, a [`Setup`], which a [`Reader`] reads: its
    /// screens, their roots and their visuals.
    Open(Connection, Vec<u8>),
}

/// A connection that did not open.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotOpened {
    /// The server refused, for this reason, in the server's words: most often, the name and the data that prove who
    /// connects are not those that it knows.
    Refused(Vec<u8>),
    /// The server asks for more proof of who connects, by this message, which this crate does not know how to
    /// give.
    MoreAsked(Vec<u8>),
    /// The server sent what cannot be.
    Broken(Broken),
    /// A request could not be made: the [`Limits`] are too low for an opening, or the server says that it takes
    /// none so long.
    Unsent(Unsent),
}

impl fmt::Display for NotOpened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said = |bytes| {
            String::from_utf8_lossy(bytes)
                .trim_end()
                .escape_debug()
                .to_string()
        };
        match self {
            Self::Refused(reason) => write!(formatter, "the server refused: {}", said(reason)),
            Self::MoreAsked(what) => write!(formatter, "the server asks for more: {}", said(what)),
            Self::Broken(why) => why.fmt(formatter),
            Self::Unsent(why) => why.fmt(formatter),
        }
    }
}

impl std::error::Error for NotOpened {}

impl From<Broken> for NotOpened {
    fn from(why: Broken) -> Self {
        Self::Broken(why)
    }
}

impl From<Malformed> for NotOpened {
    fn from(why: Malformed) -> Self {
        Self::Broken(why.into())
    }
}

impl From<Unsent> for NotOpened {
    fn from(why: Unsent) -> Self {
        Self::Unsent(why)
    }
}

/// Those that a connection uses itself: for longer requests, and for more ids.
const OWN: [&Extension; 2] = [&bigreq::EXTENSION, &xc_misc::EXTENSION];

impl Opening {
    /// Begins a connection that will use the extensions `wanted`, of this crate's
    /// [`EXTENSIONS`](crate::protocol::EXTENSIONS), beside the two that it always asks for: BIG-REQUESTS, for longer
    /// requests, and XC-MISC, for more ids.
    ///
    /// `proof_name` and `proof` say who connects, as `MIT-MAGIC-COOKIE-1` and the cookie that the server was
    /// started with. Both are empty for a server that asks for none.
    ///
    /// # Errors
    ///
    /// Where one of these two is longer than 65,535 bytes.
    pub fn new(
        proof_name: &[u8],
        proof: &[u8],
        wanted: &[&'static Extension],
        limits: Limits,
    ) -> Result<Self, Unwritable> {
        let mut connection = Connection::new(limits);
        let request = SetupRequest {
            byte_order: if cfg!(target_endian = "big") {
                b'B'
            } else {
                b'l'
            },
            protocol_major_version: 11,
            protocol_minor_version: 0,
            authorization_protocol_name: proof_name,
            authorization_protocol_data: proof,
        };
        let mut bytes = Vec::new();
        request.write(&mut bytes)?;
        connection.unsent.add(&bytes);
        let mut all = OWN.to_vec();
        for extension in wanted {
            if !all.contains(extension) {
                all.push(extension);
            }
        }
        Ok(Self {
            connection,
            wanted: all,
            setup: None,
            asked: VecDeque::new(),
            knows_numbers: false,
        })
    }

    /// As [`Connection::to_send`].
    #[must_use]
    pub fn to_send(&self) -> &[u8] {
        self.connection.to_send()
    }

    /// As [`Connection::sent`].
    pub fn sent(&mut self, count: usize) {
        self.connection.sent(count);
    }

    /// As [`Connection::receive`]. [`advance`](Self::advance) makes room.
    ///
    /// # Errors
    ///
    /// Where as many as [`Limits::received`] wait to be read. None of `bytes` was taken.
    pub fn receive(&mut self, bytes: &[u8]) -> Result<(), Unread> {
        self.connection.receive(bytes)
    }

    /// Goes as far as the bytes that came allow.
    ///
    /// An event that comes meanwhile is passed over: this client asked for none yet.
    ///
    /// # Errors
    ///
    /// Where the connection cannot be opened. The stream is of no more use.
    pub fn advance(mut self) -> Result<Progress, NotOpened> {
        if self.setup.is_none() {
            let Some(setup) = self.read_setup()? else {
                return Ok(Progress::Waiting(self));
            };
            self.connection
                .set_up(&Setup::read(&mut Reader::new(&setup))?)?;
            self.setup = Some(setup);
            for extension in self.wanted.clone() {
                let name = extension.name.as_bytes();
                let asked = self.connection.ask(&xproto::QueryExtension { name })?;
                self.asked.push_back((extension, asked.number()));
            }
        }
        self.read_answers()?;
        if self.asked.is_empty() && !self.knows_numbers {
            self.knows_numbers = true;
            for extension in self.wanted.clone() {
                if self.connection.server.extension(extension).is_some() {
                    let number = ask_version(&mut self.connection, extension)?;
                    self.asked.push_back((extension, number));
                }
            }
            self.read_answers()?;
        }
        Ok(match self.setup {
            Some(setup) if self.asked.is_empty() => Progress::Open(self.connection, setup),
            _ => Progress::Waiting(self),
        })
    }

    /// The first message of a server, which has a form of its own. None: not all of it is there.
    fn read_setup(&mut self) -> Result<Option<Vec<u8>>, NotOpened> {
        let bytes = self.connection.received.held();
        let Some(&[status, _, _, _, _, _, low, high]) = bytes.first_chunk() else {
            return Ok(None);
        };
        // 256 KiB at the most.
        let length = 8 + usize::from(u16::from_ne_bytes([low, high])) * 4;
        if length > self.connection.limits.received {
            return Err(Broken::TooLong.into());
        }
        let Some(message) = bytes.get(..length) else {
            return Ok(None);
        };
        let reader = &mut Reader::new(message);
        match status {
            0 => Err(NotOpened::Refused(
                SetupFailed::read(reader)?.reason.to_vec(),
            )),
            1 => {
                let setup = message.to_vec();
                self.connection.received.pass(length);
                Ok(Some(setup))
            }
            2 => Err(NotOpened::MoreAsked(
                SetupAuthenticate::read(reader)?.reason.to_vec(),
            )),
            _ => Err(Broken::Malformed.into()),
        }
    }

    /// Reads the answers that came to the questions of this step.
    fn read_answers(&mut self) -> Result<(), NotOpened> {
        while let Some(&(extension, number)) = self.asked.front() {
            let said = match self.connection.next_message()? {
                None => return Ok(()),
                Some(Message::Answer(answer)) if self.knows_numbers => {
                    Some(read_version(extension, answer.packet)?)
                }
                Some(Message::Answer(answer)) => Some(read_numbers(answer.packet)?),
                Some(Message::Failure(failure)) if failure.request == number => None,
                // All are short.
                Some(Message::TooLong(_)) => return Err(Broken::TooLong.into()),
                Some(_) => continue,
            };
            self.asked.pop_front();
            let version = &mut self.connection.versions[extension.place];
            let server = &mut self.connection.server;
            match said {
                Some(Said::Numbers(numbers)) => server.set_extension(extension, numbers)?,
                // Some servers say their own, whatever they were asked.
                Some(Said::Version(said)) => *version = Some(said.min(extension.version)),
                Some(Said::Longest(longest)) => {
                    server.take_longer_requests(&longest);
                    // It has one version, which it does not say.
                    *version = Some(extension.version);
                }
                // One that the server cannot tell the version of is not used.
                None => server.set_extension(extension, None)?,
            }
        }
        Ok(())
    }
}

/// What a server answers of an extension.
enum Said {
    Numbers(Option<Numbers>),
    Version((u32, u32)),
    Longest(bigreq::EnableReply),
}

fn read_numbers(packet: &[u8]) -> Result<Said, Malformed> {
    let reply = xproto::QueryExtensionReply::read(&mut Reader::new(packet))?;
    Ok(Said::Numbers(reply.present.then_some(Numbers {
        major_opcode: reply.major_opcode,
        first_event: reply.first_event,
        first_error: reply.first_error,
    })))
}

/// Asks the server to speak the version of `extension` that this crate has the messages of. Most extensions ask
/// it before anything else.
fn ask_version(
    connection: &mut Connection,
    extension: &'static Extension,
) -> Result<RequestNumber, Unsent> {
    fn ask<Q: Question>(connection: &mut Connection, of: &Q) -> Result<RequestNumber, Unsent> {
        connection.ask(of).map(|asked| asked.number())
    }
    let (major, minor) = extension.version;
    match *extension {
        composite::EXTENSION => ask(
            connection,
            &composite::QueryVersion {
                client_major_version: major,
                client_minor_version: minor,
            },
        ),
        res::EXTENSION => ask(
            connection,
            &res::QueryVersion {
                client_major: fit(major, "client_major")?,
                client_minor: fit(minor, "client_minor")?,
            },
        ),
        sync::EXTENSION => ask(
            connection,
            &sync::Initialize {
                desired_major_version: fit(major, "desired_major_version")?,
                desired_minor_version: fit(minor, "desired_minor_version")?,
            },
        ),
        xc_misc::EXTENSION => ask(
            connection,
            &xc_misc::GetVersion {
                client_major_version: fit(major, "client_major_version")?,
                client_minor_version: fit(minor, "client_minor_version")?,
            },
        ),
        xfixes::EXTENSION => ask(
            connection,
            &xfixes::QueryVersion {
                client_major_version: major,
                client_minor_version: minor,
            },
        ),
        _ => ask(connection, &bigreq::Enable),
    }
}

/// The answer to [`ask_version`].
fn read_version(extension: &'static Extension, packet: &[u8]) -> Result<Said, Malformed> {
    let reader = &mut Reader::new(packet);
    Ok(Said::Version(match *extension {
        composite::EXTENSION => {
            let reply = composite::QueryVersionReply::read(reader)?;
            (reply.major_version, reply.minor_version)
        }
        res::EXTENSION => {
            let reply = res::QueryVersionReply::read(reader)?;
            (reply.server_major.into(), reply.server_minor.into())
        }
        sync::EXTENSION => {
            let reply = sync::InitializeReply::read(reader)?;
            (reply.major_version.into(), reply.minor_version.into())
        }
        xc_misc::EXTENSION => {
            let reply = xc_misc::GetVersionReply::read(reader)?;
            (
                reply.server_major_version.into(),
                reply.server_minor_version.into(),
            )
        }
        xfixes::EXTENSION => {
            let reply = xfixes::QueryVersionReply::read(reader)?;
            (reply.major_version, reply.minor_version)
        }
        _ => return Ok(Said::Longest(Read::read(reader)?)),
    }))
}
