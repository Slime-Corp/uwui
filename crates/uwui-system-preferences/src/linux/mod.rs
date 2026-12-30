//! Linux: the desktop's settings portal, over the bus of the person's session.

mod portal;
mod settings;
#[cfg(test)]
mod tests;

use std::os::fd::{AsFd, BorrowedFd};
use std::time::{Duration, Instant};

use uwui_dbus::{Address, Connection, ConnectionError, Descriptors};

use crate::SystemPreferences;
use portal::Portal;

/// How long after the bus was too busy to take a connection the first new try comes; each next one waits twice as long.
const FIRST_WAIT: Duration = Duration::from_millis(10);

/// How many times a busy bus is tried again, some 1.3 s in all. A bus that stays full is then left alone: to go on would be
/// to wake for nothing.
const TRIES: u32 = 7;

#[derive(Debug)]
pub(crate) struct Platform {
    state: State,
}

#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "a program has one, which stays where it is"
)]
enum State {
    /// The bus was too busy: when it is tried again, and how many times it was.
    Busy {
        address: Address,
        at: Instant,
        tried: u32,
    },
    Connected {
        bus: Connection,
        portal: Portal,
    },
    /// There is no bus to ask, told once.
    Silent,
    /// Nothing more comes.
    Over,
}

impl Platform {
    pub(crate) fn start(_known: &SystemPreferences) -> Self {
        match Address::session() {
            Ok(address) => Self::on(address),
            Err(error) => {
                tracing::debug!(%error, "no session's bus to ask the preferences of");
                Self {
                    state: State::Silent,
                }
            }
        }
    }

    /// Asks the portal of the bus at `address`.
    pub(crate) fn on(address: Address) -> Self {
        Self {
            state: connect(address, 0),
        }
    }

    /// What the desktop says, when it says something since the last call.
    pub(crate) fn read(&mut self) -> Option<SystemPreferences> {
        if let State::Busy { address, at, tried } = &self.state
            && *at <= Instant::now()
        {
            self.state = connect(address.clone(), *tried);
        }
        match &mut self.state {
            State::Busy { .. } | State::Over => None,
            State::Silent => {
                self.state = State::Over;
                Some(SystemPreferences::default())
            }
            State::Connected { bus, portal } => {
                let said = exchange(bus, portal);
                if let Some(error) = bus.failure() {
                    // The session ends, or its bus: what was known stays.
                    tracing::debug!(%error, "the session's bus is gone: no change of the preferences is told any more");
                    self.state = State::Over;
                }
                said
            }
        }
    }

    pub(crate) fn due(&self) -> Option<Duration> {
        match &self.state {
            State::Busy { at, .. } => Some(at.saturating_duration_since(Instant::now())),
            State::Silent => Some(Duration::ZERO),
            State::Connected { .. } | State::Over => None,
        }
    }

    pub(crate) fn watched(&self) -> Option<(BorrowedFd<'_>, bool)> {
        match &self.state {
            State::Connected { bus, .. } => Some((bus.as_fd(), bus.wants_write())),
            _ => None,
        }
    }
}

/// Connects to the bus at `address`, tried `tried` times before, and asks its portal.
fn connect(address: Address, tried: u32) -> State {
    let connected = Connection::connect(&address, Descriptors::Refused).and_then(|mut bus| {
        let portal = Portal::ask(&mut bus)?;
        bus.flush()?;
        Ok((bus, portal))
    });
    match connected {
        Ok((bus, portal)) => State::Connected { bus, portal },
        Err(ConnectionError::Busy) if tried < TRIES => State::Busy {
            address,
            at: Instant::now() + FIRST_WAIT * 2_u32.pow(tried),
            tried: tried + 1,
        },
        Err(ConnectionError::Busy) => {
            tracing::warn!(
                "the session's bus stays too busy: the system's preferences are not read"
            );
            State::Over
        }
        Err(error) => {
            tracing::debug!(%error, "no session's bus to ask the preferences of");
            State::Silent
        }
    }
}

/// Reads what came on `bus`, and writes what `portal` answers it: what the desktop then says, when that may have changed.
fn exchange(bus: &mut Connection, portal: &mut Portal) -> Option<SystemPreferences> {
    let mut told = false;
    // A failure is the connection's own, which its owner looks at next.
    for message in bus.read().unwrap_or_default() {
        told |= portal.hear(message, bus);
    }
    let _ = bus.flush();
    told.then(|| portal.said())
}
