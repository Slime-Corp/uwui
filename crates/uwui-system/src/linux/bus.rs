//! The bus as a conversation sees it: what it sends, and whom it may believe.

use std::task::Waker;

use uwui_dbus::{
    BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Connection, ConnectionError, Kind, Message,
    NO_REPLY_EXPECTED, Variant,
};

use crate::Identity;

/// The name under which a desktop's portals answer.
pub const PORTAL: &str = "org.freedesktop.portal.Desktop";

/// The errors that say that nothing serves what was asked. The bus's own, `dbus-daemon`'s and `dbus-broker`'s, are for a service
/// that is not there; [`SPAWN`] begins those for one that does not start.
const MISSING: [&str; 6] = [
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.UnknownInterface",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.TimedOut",
];
const SPAWN: &str = "org.freedesktop.DBus.Error.Spawn.";

/// Whether `error`, the answer to a call, says that the desktop has no such service, or one that does not do what was asked.
#[must_use]
pub fn is_missing(error: &Message) -> bool {
    let name = error.error_name.as_deref().unwrap_or_default();
    MISSING.contains(&name) || name.starts_with(SPAWN)
}

/// The program's connection to the bus, with who holds the names that it follows.
///
/// Any program of the session may send this one a reply or a signal. So the bus alone is believed about who holds a name, and
/// that holder alone about what it serves.
#[derive(Debug)]
pub struct Bus {
    connection: Connection,
    identity: Identity,
    services: Vec<Service>,
    /// The rules of the signals asked already, each with how many times it was.
    rules: Vec<(String, usize)>,
    /// The call that told the portals the program's identity: none where those that hold their name now were not told.
    registered: Option<u32>,
    /// Woken as the read ends.
    wakers: Vec<Waker>,
}

#[derive(Debug)]
struct Service {
    name: &'static str,
    /// The unique name of who holds it, as the bus said.
    holder: Option<String>,
    /// The call that asks who holds it.
    asked: u32,
}

impl Bus {
    pub(super) fn new(connection: Connection, identity: &Identity) -> Self {
        Self {
            connection,
            identity: identity.clone(),
            services: Vec::new(),
            rules: Vec::new(),
            registered: None,
            wakers: Vec::new(),
        }
    }

    /// Queues `message`, which is written as the conversation's turn ends: its serial, by which
    /// [`answers`](Bus::answers) knows the reply.
    ///
    /// # Errors
    ///
    /// When it cannot be sent, as [`Connection::send`] says.
    pub fn send(&mut self, message: &Message) -> Result<u32, ConnectionError> {
        self.connection.send(message)
    }

    /// Follows who holds the name `service`, for as long as the program runs. It comes before the first call to it.
    ///
    /// # Errors
    ///
    /// When the bus cannot be asked, as [`Connection::send`] says.
    pub fn follow(&mut self, service: &'static str) -> Result<(), ConnectionError> {
        if self.services.iter().any(|each| each.name == service) {
            return Ok(());
        }
        self.listen(&format!(
            "type='signal',sender='{BUS_NAME}',path='{BUS_PATH}',interface='{BUS_INTERFACE}',\
             member='NameOwnerChanged',arg0='{service}'"
        ))?;
        let asked = self.send(&to_bus("GetNameOwner", Body::new((service,))?))?;
        self.services.push(Service {
            name: service,
            holder: None,
            asked,
        });
        Ok(())
    }

    /// Asks the bus for the signals of `rule`, once, until [`unlisten`](Bus::unlisten) or for as long as the program runs.
    ///
    /// # Errors
    ///
    /// When the bus cannot be asked, as [`Connection::send`] says.
    pub fn listen(&mut self, rule: &str) -> Result<(), ConnectionError> {
        if let Some((_, times)) = self.rules.iter_mut().find(|(each, _)| each == rule) {
            *times += 1;
            return Ok(());
        }
        let mut call = to_bus("AddMatch", Body::new((rule,))?);
        // An answer would only wake the program: the rules are uwui's own, and good.
        call.flags |= NO_REPLY_EXPECTED;
        self.send(&call)?;
        self.rules.push((rule.to_owned(), 1));
        Ok(())
    }

    /// Takes back one [`listen`](Bus::listen) of `rule`: the bus sends its signals no more once each is, since those that others
    /// cause would wake the program for nothing.
    ///
    /// # Errors
    ///
    /// When the bus cannot be told, as [`Connection::send`] says.
    pub fn unlisten(&mut self, rule: &str) -> Result<(), ConnectionError> {
        let Some(place) = self.rules.iter().position(|(each, _)| each == rule) else {
            return Ok(());
        };
        if self.rules[place].1 > 1 {
            self.rules[place].1 -= 1;
            return Ok(());
        }
        let mut call = to_bus("RemoveMatch", Body::new((rule,))?);
        call.flags |= NO_REPLY_EXPECTED;
        self.send(&call)?;
        self.rules.swap_remove(place);
        Ok(())
    }

    /// Follows the portals ([`PORTAL`]), and tells them which program asks, which they take before any other call alone: it
    /// comes before each call to them.
    ///
    /// # Errors
    ///
    /// When they cannot be told, as [`Connection::send`] says.
    pub fn meet_the_portals(&mut self) -> Result<(), ConnectionError> {
        self.follow(PORTAL)?;
        if self.registered.is_some() {
            return Ok(());
        }
        let options: std::collections::HashMap<String, Variant> = Default::default();
        let call = Message::method_call(
            PORTAL,
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.host.portal.Registry",
            "Register",
            Body::new((self.identity.as_str(), options))?,
        );
        // Older portals have no such thing, and those of a sandbox know the program already: their refusal changes nothing. The
        // bus's says that no portal was there to be told.
        self.registered = Some(self.send(&call)?);
        Ok(())
    }

    /// The unique name of who holds the name `service`, once the bus said it. A call to it reaches that one or nobody, where one to
    /// the service reaches whoever holds it by then.
    #[must_use]
    pub fn holder(&self, service: &str) -> Option<&str> {
        let service = self.services.iter().find(|each| each.name == service)?;
        service.holder.as_deref()
    }

    /// Whether `message` comes from who holds the name `service`.
    #[must_use]
    pub fn is_from(&self, service: &str, message: &Message) -> bool {
        self.services.iter().any(|each| {
            each.name == service && each.holder.is_some() && each.holder == message.sender
        })
    }

    /// Whether `message` answers the call `serial` to `service`: a reply of who holds that name, or an error of the bus, which
    /// answers for a service that is not there.
    #[must_use]
    pub fn answers(&self, service: &str, serial: u32, message: &Message) -> bool {
        message.reply_serial == Some(serial)
            && match message.kind {
                Kind::MethodReturn => self.is_from(service, message),
                Kind::Error => is_from_bus(message) || self.is_from(service, message),
                _ => false,
            }
    }

    /// Wakes `waker` once the call under way of the tie's ends, when the tie is free: a conversation that goes on tells so whoever
    /// waits for it that something came.
    pub fn wake_after(&mut self, waker: Waker) {
        self.wakers.push(waker);
    }

    pub(super) fn wakers(&mut self) -> Vec<Waker> {
        std::mem::take(&mut self.wakers)
    }

    /// Answers `call`, which is to an object that the program does not have.
    pub(super) fn refuse(&mut self, call: &Message) {
        if call.flags & NO_REPLY_EXPECTED != 0 {
            return;
        }
        let name = "org.freedesktop.DBus.Error.UnknownObject";
        let error = Message::error(call, name, "the program has no such object");
        if let Err(error) = self.send(&error) {
            tracing::debug!(%error, "a call to the program is not answered");
        }
    }

    /// The name that the bus gave this program, `:1.42`, once it answered anything.
    #[must_use]
    pub fn unique_name(&self) -> Option<&str> {
        self.connection.unique_name()
    }

    /// Learns from `message` who holds a name: the one whose holder left it.
    pub(super) fn hear(&mut self, message: &Message) -> Option<&'static str> {
        if !is_from_bus(message) {
            return None;
        }
        if message.kind == Kind::Error && message.reply_serial == self.registered {
            self.registered = None;
            return None;
        }
        if message.kind == Kind::MethodReturn {
            let service = self
                .services
                .iter_mut()
                .find(|each| message.reply_serial == Some(each.asked))?;
            service.holder = message.body::<(String,)>().ok().map(|(holder,)| holder);
            return None;
        }
        if message.kind != Kind::Signal || message.member.as_deref() != Some("NameOwnerChanged") {
            return None;
        }
        let (name, old, new) = message.body::<(String, String, String)>().ok()?;
        let service = self.services.iter_mut().find(|each| each.name == name)?;
        service.holder = (!new.is_empty()).then_some(new);
        // A service that the bus starts for a call takes a name that nobody held: that call, and what came before it, reach it.
        if old.is_empty() {
            return None;
        }
        if service.name == PORTAL {
            self.registered = None;
        }
        Some(service.name)
    }

    /// What came. A failure is the connection's own ([`Bus::failure`]).
    pub(super) fn take(&mut self) -> Vec<Message> {
        self.connection.read().unwrap_or_default()
    }

    pub(super) fn flush(&mut self) {
        // As above.
        let _ = self.connection.flush();
    }

    pub(super) fn failure(&self) -> Option<&ConnectionError> {
        self.connection.failure()
    }

    pub(super) fn wants_write(&self) -> bool {
        self.connection.wants_write()
    }
}

fn is_from_bus(message: &Message) -> bool {
    message.sender.as_deref() == Some(BUS_NAME)
}

fn to_bus(member: &str, body: Body) -> Message {
    Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, member, body)
}
