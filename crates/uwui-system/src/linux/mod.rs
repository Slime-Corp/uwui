//! Linux: the bus of the person's session, which the crates of uwui's that tie a program to its system share.
//!
//! A program has one connection, joined at the first need. What one of these crates asks of the desktop is a
//! [`Conversation`]: it begins once there is a bus, then hears every message until it ends.

mod bus;
#[cfg(test)]
mod tests;

use std::fmt;
use std::os::fd::{AsFd, OwnedFd};
use std::rc::Rc;
use std::sync::Arc;
use std::task::Waker;
use std::time::{Duration, Instant};

use uwui_dbus::{Address, Connection, ConnectionError, Descriptors, Kind, Message};

pub use bus::{Bus, PORTAL, is_missing};

use crate::{Identity, System};

/// How long after the bus was too busy to take a connection the first new try comes; each next one waits twice as long.
const FIRST_WAIT: Duration = Duration::from_millis(10);

/// How many times a busy bus is tried again, some 1.3 s in all. What was asked is then refused: to go on would be to wake for
/// nothing.
const TRIES: u32 = 7;

/// What a crate asks of the desktop, until it is answered.
///
/// It is dropped once over, when the bus goes, or, without having begun, when there is none. Whoever waits for its answer is
/// told as it is dropped, and never before: the tie is then free to be asked something else.
pub trait Conversation {
    /// Sends the question on `bus`, once, before anything else is called.
    ///
    /// # Errors
    ///
    /// When it cannot be sent, as [`Bus::send`] says: the conversation is then over.
    fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError>;

    /// Takes `message`, which came on `bus`, for it or not, but a call to an object that it does not [serve](Self::serves): whether
    /// the conversation is over.
    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool;

    /// The program that held the name `service`, which it [follows](Bus::follow), left the bus, or gave the name up:
    /// whether the conversation is over.
    fn left(&mut self, service: &str, bus: &mut Bus) -> bool;

    /// Whether the conversation is over by the program's own doing, as the window that it is about closed, which it then tells
    /// the desktop on `bus`; none while it waits for one too busy, and did not begin. Asked before it begins, and at each
    /// [`System::read`].
    fn is_given_up(&mut self, bus: Option<&mut Bus>) -> bool {
        let _ = bus;
        false
    }

    /// Whether it serves the object at `path` to other programs. A call to an object that no conversation serves is answered by an
    /// error, so that who makes it does not wait for nothing.
    fn serves(&self, path: &str) -> bool {
        let _ = path;
        false
    }

    /// Whether the program gave it something to say on the bus, or gave it up: the loop's next turn is then due at once.
    fn has_to_speak(&self) -> bool {
        false
    }

    /// Says it, at [`System::speak`].
    fn speak(&mut self, bus: &mut Bus) {
        let _ = bus;
    }
}

/// The program's one connection to the bus of the person's session.
pub(crate) struct Session {
    identity: Identity,
    /// Another bus than the session's.
    address: Option<Address>,
    state: State,
    /// Who is to be told that something came on a bus that has gone since.
    wakers: Vec<Waker>,
}

enum State {
    /// Nothing was asked yet, or the bus went: the next question joins it.
    Apart,
    /// The bus was too busy: when it is tried again, how many times it was, and what waits for it.
    Busy {
        address: Address,
        at: Instant,
        tried: u32,
        waiting: Vec<Box<dyn Conversation>>,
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
            absent: false,
            back: crate::way_back::WaysBack::default(),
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

    /// How long from now to the next turn of the loop, its [`System::read`] and its [`System::speak`], that the socket would not ask;
    /// none most of the time. It stays at zero while the program has something to say: a loop that never has it speak would turn
    /// without rest.
    #[must_use]
    pub fn due(&self) -> Option<Duration> {
        match &self.0.session.borrow().state {
            State::Busy { at, .. } => Some(at.saturating_duration_since(Instant::now())),
            State::Joined(joined) => {
                let mut conversations = joined.conversations.iter();
                conversations
                    .any(|each| each.has_to_speak())
                    .then_some(Duration::ZERO)
            }
            State::Apart => None,
        }
    }

    /// Reads what came since the last call, and gives it to whoever awaits it; and ends what the program gave up. The program's
    /// loop calls it as the socket is ready, as the time due comes, and as one of its windows closes; at another time, it finds
    /// nothing.
    pub fn read(&self) {
        self.turn(Session::read);
    }

    /// Has the session do `what`.
    fn turn(&self, what: impl FnOnce(&mut Session) -> Over) {
        // What ended is dropped once the session is free: whoever learns so may ask something else.
        let (over, wakers) = {
            let mut session = self.0.session.borrow_mut();
            let over = what(&mut session);
            (over, session.wakers())
        };
        drop(over);
        wakers.into_iter().for_each(Waker::wake);
    }

    /// Says what the program has to say to others, as that it took what one of them gave. The program's loop calls it at each turn,
    /// once its own work of the turn is done, before it draws, and only where it goes on: a program that ends has taken nothing.
    pub fn speak(&self) {
        self.turn(|session| {
            if let State::Joined(joined) = &mut session.state {
                joined.speak();
            }
            session.settle(Over::new())
        });
    }

    /// Asks something of the desktop: `conversation` begins at once, or once a bus too busy takes the connection. Without a
    /// bus, or without a system ([`System::absent`]), it is dropped.
    pub fn converse(&self, conversation: impl Conversation + 'static) {
        if self.is_absent() {
            return;
        }
        let conversation = Box::new(conversation);
        self.turn(|session| session.converse(conversation));
    }
}

/// The conversations that ended with a call: dropped by whoever called, once the session is free.
type Over = Vec<Box<dyn Conversation>>;

impl Session {
    pub(crate) fn new(identity: &Identity, address: Option<Address>) -> Self {
        Self {
            identity: identity.clone(),
            address,
            state: State::Apart,
            wakers: Vec::new(),
        }
    }

    fn converse(&mut self, conversation: Box<dyn Conversation>) -> Over {
        match &mut self.state {
            State::Joined(joined) => {
                let over = joined.begin(vec![conversation]);
                self.settle(over)
            }
            State::Busy { waiting, .. } => {
                waiting.push(conversation);
                Over::new()
            }
            State::Apart => {
                let address = match &self.address {
                    Some(address) => Ok(address.clone()),
                    None => Address::session(),
                };
                match address {
                    Ok(address) => self.join(address, 0, vec![conversation]),
                    Err(error) => {
                        tracing::debug!(%error, "no session's bus to ask the desktop through");
                        vec![conversation]
                    }
                }
            }
        }
    }

    /// Joins the bus at `address`, tried `tried` times before, and begins what waits for it.
    fn join(&mut self, address: Address, tried: u32, waiting: Vec<Box<dyn Conversation>>) -> Over {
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
                let over = joined.begin(waiting);
                self.state = State::Joined(Box::new(joined));
                self.settle(over)
            }
            Err(ConnectionError::Busy) if tried < TRIES => {
                self.state = State::Busy {
                    address,
                    at: Instant::now() + FIRST_WAIT * 2_u32.pow(tried),
                    tried: tried + 1,
                    waiting,
                };
                Over::new()
            }
            Err(error) => {
                tracing::warn!(%error, "the session's bus takes no connection: the desktop is not asked");
                self.state = State::Apart;
                waiting
            }
        }
    }

    fn read(&mut self) -> Over {
        let mut over = Over::new();
        if let State::Busy { waiting, .. } = &mut self.state {
            // Whether or not the next try is due, which may find the bus as busy.
            over.extend(waiting.extract_if(.., |each| each.is_given_up(None)));
            if waiting.is_empty() {
                self.state = State::Apart;
            }
        }
        over.extend(self.exchange());
        over
    }

    /// Reads what came, or tries the bus again where that is due: the conversations that ended.
    fn exchange(&mut self) -> Over {
        match &mut self.state {
            State::Apart => Over::new(),
            State::Busy { at, .. } if *at > Instant::now() => Over::new(),
            State::Busy { .. } => {
                let State::Busy {
                    address,
                    tried,
                    waiting,
                    ..
                } = std::mem::replace(&mut self.state, State::Apart)
                else {
                    return Over::new();
                };
                self.join(address, tried, waiting)
            }
            State::Joined(joined) => {
                let over = joined.exchange();
                self.settle(over)
            }
        }
    }

    /// Who is told that something came, once the session is free.
    fn wakers(&mut self) -> Vec<Waker> {
        let mut wakers = std::mem::take(&mut self.wakers);
        if let State::Joined(joined) = &mut self.state {
            wakers.append(&mut joined.bus.wakers());
        }
        wakers
    }

    /// Leaves a bus that failed: what was under way there ends too, after what is `over` already.
    fn settle(&mut self, mut over: Over) -> Over {
        let State::Joined(joined) = &mut self.state else {
            return over;
        };
        if let Some(error) = joined.bus.failure() {
            tracing::warn!(%error, "the session's bus is gone");
            over.append(&mut joined.conversations);
            // What it brought before it went is theirs all the same.
            self.wakers.append(&mut joined.bus.wakers());
            self.state = State::Apart;
        }
        over
    }
}

impl Joined {
    /// Begins what waited: the conversations that could not.
    fn begin(&mut self, waiting: Vec<Box<dyn Conversation>>) -> Over {
        let mut over = Over::new();
        for mut conversation in waiting {
            if conversation.is_given_up(Some(&mut self.bus)) {
                over.push(conversation);
                continue;
            }
            match conversation.begin(&mut self.bus) {
                Ok(()) => self.conversations.push(conversation),
                Err(error) => {
                    tracing::warn!(%error, "the desktop cannot be asked");
                    over.push(conversation);
                }
            }
        }
        self.bus.flush();
        over
    }

    /// Reads what came, and writes what is answered: the conversations that ended.
    fn exchange(&mut self) -> Over {
        let mut over = Over::new();
        for message in self.bus.take() {
            let left = self.bus.hear(&message);
            if message.kind == Kind::MethodCall {
                let path = message.path.as_deref().unwrap_or_default();
                // To the one that serves it alone: another would answer that it has no such method.
                let Some(place) = self.conversations.iter().position(|each| each.serves(path))
                else {
                    self.bus.refuse(&message);
                    continue;
                };
                if self.conversations[place].hear(&message, &mut self.bus) {
                    over.push(self.conversations.remove(place));
                }
                continue;
            }
            let bus = &mut self.bus;
            over.extend(self.conversations.extract_if(.., |conversation| {
                let ends = left.is_some_and(|service| conversation.left(service, bus));
                ends || conversation.hear(&message, bus)
            }));
        }
        let bus = &mut self.bus;
        over.extend((self.conversations).extract_if(.., |each| each.is_given_up(Some(&mut *bus))));
        self.bus.flush();
        over
    }

    fn speak(&mut self) {
        let mut spoke = false;
        for conversation in &mut self.conversations {
            if conversation.has_to_speak() {
                conversation.speak(&mut self.bus);
                spoke = true;
            }
        }
        // At rest, nothing is written.
        if spoke {
            self.bus.flush();
        }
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
