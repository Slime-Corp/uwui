//! Linux: the bus of the person's session, which the crates of uwui's that tie a program to its system share.
//!
//! A program has one connection, joined at the first need. What one of these crates asks of the desktop is a
//! [`Conversation`]: it begins with what it sends, then hears every message until it ends.

mod bus;
#[cfg(test)]
mod tests;

use std::fmt;
use std::os::fd::{AsFd, OwnedFd};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use uwui_dbus::{Address, Connection, ConnectionError, Descriptors, Message};

pub use bus::{Bus, PORTAL};

use crate::{Identity, System};

/// How long after the bus was too busy to take a connection the first new try comes; each next one waits twice as long.
const FIRST_WAIT: Duration = Duration::from_millis(10);

/// How many times a busy bus is tried again, some 1.3 s in all. What was asked is then refused: to go on would be to wake for
/// nothing.
const TRIES: u32 = 7;

/// What a crate asks of the desktop, until it is answered.
///
/// It is dropped once over, or when the bus goes. Whoever waits for its answer is best told as it is dropped: the tie is then
/// free to be asked something else.
pub trait Conversation {
    /// Takes `message`, which came on `bus`, for it or not: whether the conversation is over.
    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool;

    /// The program that held the name `service`, which it [follows](Bus::follow), left the bus, or gave the name up:
    /// whether the conversation is over.
    fn left(&mut self, service: &str, bus: &mut Bus) -> bool;
}

/// What begins a conversation, once there is a bus.
type Begin = Box<dyn FnOnce(&mut Bus) -> Result<Box<dyn Conversation>, ConnectionError>>;

/// The program's one connection to the bus of the person's session.
pub(crate) struct Session {
    identity: Identity,
    /// Another bus than the session's.
    address: Option<Address>,
    state: State,
}

enum State {
    /// Nothing was asked yet, or the bus went: the next question joins it.
    Apart,
    /// The bus was too busy: when it is tried again, how many times it was, and what waits for it.
    Busy {
        address: Address,
        at: Instant,
        tried: u32,
        waiting: Vec<Begin>,
    },
    Joined(Box<Joined>),
}

struct Joined {
    bus: Bus,
    /// The bus's socket, held apart so that a loop may watch it without holding the session.
    socket: Rc<OwnedFd>,
    conversations: Vec<Box<dyn Conversation>>,
}

impl System {
    /// The tie of the program that `identity` names, through the bus at `address` in place of the session's: for a test, whose
    /// bus is its own.
    #[must_use]
    pub fn on(identity: Identity, address: Address) -> Self {
        Self(Rc::new(crate::Inner {
            session: Session::new(&identity, Some(address)).into(),
            identity,
        }))
    }

    /// The socket to watch for reading and, where the second says so, for writing; none where there is nothing to watch. It
    /// changes as something is asked and from one [`System::read`] to the next.
    #[must_use]
    pub fn watched(&self) -> Option<(Rc<OwnedFd>, bool)> {
        match &self.0.session.borrow().state {
            State::Joined(joined) => Some((Rc::clone(&joined.socket), joined.bus.wants_write())),
            _ => None,
        }
    }

    /// How long from now to the next [`System::read`] that the socket would not ask; none most of the time.
    #[must_use]
    pub fn due(&self) -> Option<Duration> {
        match &self.0.session.borrow().state {
            State::Busy { at, .. } => Some(at.saturating_duration_since(Instant::now())),
            _ => None,
        }
    }

    /// Reads what came since the last call, and gives it to whoever awaits it. The program's loop calls it as the socket is
    /// ready, and as the time due comes; at another time, it finds nothing.
    pub fn read(&self) {
        // What ended is dropped once the session is free: whoever learns so may ask something else.
        let over = self.0.session.borrow_mut().read();
        drop(over);
    }

    /// Asks something of the desktop: `begin` sends it, at once, or once a bus too busy takes the connection. Without a bus,
    /// it is dropped. It may not ask anything itself.
    pub fn converse<C: Conversation + 'static>(
        &self,
        begin: impl FnOnce(&mut Bus) -> Result<C, ConnectionError> + 'static,
    ) {
        let begin: Begin = Box::new(move |bus| Ok(Box::new(begin(bus)?)));
        let over = self.0.session.borrow_mut().converse(begin);
        drop(over);
    }
}

/// What ended with the call: dropped by whoever called, once the session is free.
#[derive(Default)]
struct Over {
    _begins: Vec<Begin>,
    _conversations: Vec<Box<dyn Conversation>>,
}

impl Session {
    pub(crate) fn new(identity: &Identity, address: Option<Address>) -> Self {
        Self {
            identity: identity.clone(),
            address,
            state: State::Apart,
        }
    }

    fn converse(&mut self, begin: Begin) -> Over {
        match &mut self.state {
            State::Joined(joined) => {
                joined.begin(vec![begin]);
                self.settle()
            }
            State::Busy { waiting, .. } => {
                waiting.push(begin);
                Over::default()
            }
            State::Apart => {
                let address = match &self.address {
                    Some(address) => Ok(address.clone()),
                    None => Address::session(),
                };
                match address {
                    Ok(address) => self.join(address, 0, vec![begin]),
                    Err(error) => {
                        tracing::debug!(%error, "no session's bus to ask the desktop through");
                        Over {
                            _begins: vec![begin],
                            ..Over::default()
                        }
                    }
                }
            }
        }
    }

    /// Joins the bus at `address`, tried `tried` times before, and begins what waits for it.
    fn join(&mut self, address: Address, tried: u32, waiting: Vec<Begin>) -> Over {
        let connected =
            Connection::connect(&address, Descriptors::Refused).and_then(|bus| {
                match bus.as_fd().try_clone_to_owned() {
                    Ok(socket) => Ok((Rc::new(socket), bus)),
                    Err(error) => Err(ConnectionError::Io(Arc::new(error))),
                }
            });
        match connected {
            Ok((socket, connection)) => {
                let mut joined = Joined {
                    bus: Bus::new(connection, &self.identity),
                    socket,
                    conversations: Vec::new(),
                };
                joined.begin(waiting);
                self.state = State::Joined(Box::new(joined));
                self.settle()
            }
            Err(ConnectionError::Busy) if tried < TRIES => {
                self.state = State::Busy {
                    address,
                    at: Instant::now() + FIRST_WAIT * 2_u32.pow(tried),
                    tried: tried + 1,
                    waiting,
                };
                Over::default()
            }
            Err(error) => {
                tracing::warn!(%error, "the session's bus takes no connection: the desktop is not asked");
                self.state = State::Apart;
                Over {
                    _begins: waiting,
                    ..Over::default()
                }
            }
        }
    }

    fn read(&mut self) -> Over {
        match &mut self.state {
            State::Apart => Over::default(),
            State::Busy { at, .. } if *at > Instant::now() => Over::default(),
            State::Busy { .. } => {
                let State::Busy {
                    address,
                    tried,
                    waiting,
                    ..
                } = std::mem::replace(&mut self.state, State::Apart)
                else {
                    return Over::default();
                };
                self.join(address, tried, waiting)
            }
            State::Joined(joined) => {
                let ended = joined.exchange();
                let mut over = self.settle();
                over._conversations.extend(ended);
                over
            }
        }
    }

    /// Leaves a bus that failed: what was under way ends with it.
    fn settle(&mut self) -> Over {
        let State::Joined(joined) = &mut self.state else {
            return Over::default();
        };
        let Some(error) = joined.bus.failure() else {
            return Over::default();
        };
        tracing::warn!(%error, "the session's bus is gone");
        let conversations = std::mem::take(&mut joined.conversations);
        self.state = State::Apart;
        Over {
            _conversations: conversations,
            ..Over::default()
        }
    }
}

impl Joined {
    fn begin(&mut self, waiting: Vec<Begin>) {
        for begin in waiting {
            match begin(&mut self.bus) {
                Ok(conversation) => self.conversations.push(conversation),
                Err(error) => tracing::warn!(%error, "the desktop cannot be asked"),
            }
        }
        self.bus.flush();
    }

    /// Reads what came, and writes what is answered: the conversations that ended.
    fn exchange(&mut self) -> Vec<Box<dyn Conversation>> {
        let mut over = Vec::new();
        for message in self.bus.take() {
            let left = self.bus.hear(&message);
            let bus = &mut self.bus;
            over.extend(self.conversations.extract_if(.., |conversation| {
                let ends = left.is_some_and(|service| conversation.left(service, bus));
                ends || conversation.hear(&message, bus)
            }));
        }
        self.bus.flush();
        over
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match &self.state {
            State::Apart => "apart",
            State::Busy { .. } => "busy",
            State::Joined(_) => "joined",
        };
        f.debug_struct("Session")
            .field("identity", &self.identity)
            .field("state", &state)
            .finish_non_exhaustive()
    }
}
