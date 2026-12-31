//! Linux: the desktop's server of notifications
//! ([`org.freedesktop.Notifications`](https://specifications.freedesktop.org/notification/latest-single/)).
//!
//! It numbers what it shows, and tells every program of each press and of each end. So the program listens only while one of its own
//! shows, and one call at a time is under way for each name: what is asked meanwhile waits for the number.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use uwui_dbus::{Body, ConnectionError, Kind, Message, NO_REPLY_EXPECTED, Variant};
use uwui_system::linux::{Bus, Conversation, is_missing};
use uwui_system::{ActivationToken, Identity, Promise, System};

use crate::{Asked, NotificationError, Press, Shown};

const SERVER: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

const RULE: &str = "type='signal',sender='org.freedesktop.Notifications',\
     path='/org/freedesktop/Notifications',interface='org.freedesktop.Notifications'";

/// The key of the press of a notification itself, in the specification. Those of its buttons are their places.
const ITSELF: &str = "default";

/// How many notifications wait for the person before the oldest is withdrawn: what Windows keeps of a program's.
const MOST: usize = 20;

pub(crate) struct Desk {
    system: System,
    program: String,
    shared: Rc<Shared>,
}

/// What the program and its conversation with the server share.
#[derive(Default)]
struct Shared {
    /// What the program asked, until the conversation takes it.
    asks: RefCell<VecDeque<Ask>>,
    /// The presses that the program did not take yet, the last [`MOST`].
    presses: RefCell<VecDeque<Press>>,
    waker: RefCell<Option<Waker>>,
    /// Whether a conversation is there, to take what is asked.
    talks: Cell<bool>,
    /// The program shows no more.
    closed: Cell<bool>,
}

enum Ask {
    Show {
        name: String,
        asked: Asked,
        promise: Promise<Shown>,
    },
    Withdraw(String),
}

impl Desk {
    pub(crate) fn new(system: &System, program: String) -> Self {
        Self {
            system: system.clone(),
            program,
            shared: Rc::default(),
        }
    }

    pub(crate) fn show(&self, name: String, asked: Asked, promise: Promise<Shown>) {
        self.shared.forget_presses(&name);
        self.shared.asks.borrow_mut().push_back(Ask::Show {
            name,
            asked,
            promise,
        });
        if !self.shared.talks.replace(true) {
            // Without a bus, it goes at once with what it was asked.
            self.system.converse(Talk {
                identity: self.system.identity().clone(),
                program: self.program.clone(),
                shared: Rc::clone(&self.shared),
                server: Server::Unknown,
                notifications: Vec::new(),
                listens: false,
            });
        }
    }

    pub(crate) fn withdraw(&self, name: &str) {
        self.shared.forget_presses(name);
        // Without a conversation, none shows.
        if self.shared.talks.get() {
            let ask = Ask::Withdraw(name.to_owned());
            self.shared.asks.borrow_mut().push_back(ask);
        }
    }

    pub(crate) fn poll_pressed(&self, context: &mut Context<'_>) -> Poll<Press> {
        if let Some(press) = self.shared.presses.borrow_mut().pop_front() {
            return Poll::Ready(press);
        }
        *self.shared.waker.borrow_mut() = Some(context.waker().clone());
        Poll::Pending
    }
}

impl Drop for Desk {
    /// At the next read, what shows is withdrawn.
    fn drop(&mut self) {
        self.shared.closed.set(true);
    }
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Desk")
            .field("program", &self.program)
            .finish_non_exhaustive()
    }
}

impl Shared {
    /// What was pressed under `name` is no longer what shows there, or shows no more.
    fn forget_presses(&self, name: &str) {
        let mut presses = self.presses.borrow_mut();
        presses.retain(|press| press.notification != name);
    }

    /// Whether the program asked something of the notification `name` that the server was not told yet.
    fn asks_about(&self, name: &str) -> bool {
        self.asks.borrow().iter().any(|ask| match ask {
            Ask::Show { name: other, .. } | Ask::Withdraw(other) => other == name,
        })
    }

    /// No conversation is left: what it was asked is refused with it.
    fn end(&self) {
        self.talks.set(false);
        drop(self.asks.take());
    }
}

/// The program's conversation with the server, from the first notification on.
struct Talk {
    identity: Identity,
    program: String,
    shared: Rc<Shared>,
    server: Server,
    /// Those that show or are about to, the oldest first.
    notifications: Vec<Live>,
    /// Whether the bus sends it the server's signals.
    listens: bool,
}

/// What the server can do, asked before the first notification and again of another server.
enum Server {
    Unknown,
    /// Asked by this call.
    Asked(u32),
    Known(Abilities),
}

#[derive(Clone, Copy)]
struct Abilities {
    /// It shows buttons. One that does not may stop the person by a window for each.
    buttons: bool,
    /// It reads the text as markup.
    markup: bool,
}

/// A notification of the program's.
struct Live {
    name: String,
    /// What the server calls it, once it answered.
    number: Option<u32>,
    /// The call that shows it, under way, and who awaits it.
    call: Option<(u32, Promise<Shown>)>,
    /// What is to follow that call, or the server's first answer.
    next: Option<Next>,
    /// What the program calls its buttons.
    buttons: Vec<String>,
    /// What came just before its press.
    token: ActivationToken,
}

enum Next {
    Show(Asked, Promise<Shown>),
    Withdraw,
}

impl Talk {
    /// Takes what the program asked, and says what can be said now.
    fn take(&mut self, bus: &mut Bus) {
        // Not held as it is said: who is refused may ask again.
        loop {
            let ask = self.shared.asks.borrow_mut().pop_front();
            match ask {
                Some(Ask::Show {
                    name,
                    asked,
                    promise,
                }) => {
                    self.notifications.retain(|each| !each.is_over());
                    // The one replaced counts as new.
                    let held = self.notifications.iter().position(|each| each.name == name);
                    // Those withdrawn before the server numbered them are held too, until it does.
                    if held.is_none() && self.notifications.len() >= 2 * MOST {
                        let refused = "the desktop's server answers no more";
                        let refused = NotificationError::Refused(refused.into());
                        wake(promise.keep(Err(refused)), bus);
                        continue;
                    }
                    let mut live = held
                        .map_or_else(|| Live::new(name), |held| self.notifications.remove(held));
                    if let Some(Next::Show(_, earlier)) =
                        live.next.replace(Next::Show(asked, promise))
                    {
                        // This one shows in its place.
                        wake(earlier.keep(Ok(())), bus);
                    }
                    self.notifications.push(live);
                    let stays = |each: &&mut Live| !matches!(each.next, Some(Next::Withdraw));
                    let mut staying = self.notifications.iter_mut().filter(stays);
                    if let Some(oldest) = staying.next()
                        && staying.count() == MOST
                    {
                        oldest.withdraw(bus);
                    }
                    self.notifications.retain(|each| !each.is_over());
                }
                Some(Ask::Withdraw(name)) => {
                    let held = self.notifications.iter_mut().find(|each| each.name == name);
                    if let Some(live) = held {
                        live.withdraw(bus);
                    }
                }
                None => break,
            }
        }
        self.go_on(bus);
    }

    /// Says what waited for an answer that came, and listens only while something shows.
    fn go_on(&mut self, bus: &mut Bus) {
        self.notifications.retain(|each| !each.is_over());
        let listens = !self.notifications.is_empty();
        if listens != self.listens {
            let told = if listens {
                bus.listen(RULE)
            } else {
                bus.unlisten(RULE)
            };
            if let Err(error) = told {
                tracing::warn!(%error, "the bus does not take what the program listens to");
            }
            self.listens = listens;
        }
        match self.server {
            Server::Unknown if listens => match call(bus, "GetCapabilities", Body::empty(), 0) {
                Ok(serial) => self.server = Server::Asked(serial),
                Err(error) => self.fail(bus, || NotificationError::Refused(error.clone().into())),
            },
            Server::Known(abilities) => {
                for live in &mut self.notifications {
                    if live.call.is_none()
                        && let Some(Next::Show(..)) = live.next
                        && let Some(Next::Show(asked, promise)) = live.next.take()
                    {
                        live.show(
                            bus,
                            asked,
                            promise,
                            abilities,
                            &self.identity,
                            &self.program,
                        );
                    }
                }
                self.notifications.retain(|each| !each.is_over());
            }
            _ => {}
        }
    }

    /// Ends every notification that is not known to show, by `error`.
    fn fail(&mut self, bus: &mut Bus, error: impl Fn() -> NotificationError) {
        for live in self.notifications.drain(..) {
            let next = match live.next {
                Some(Next::Show(_, promise)) => Some(promise),
                _ => None,
            };
            let call = live.call.map(|(_, promise)| promise);
            for promise in call.into_iter().chain(next) {
                wake(promise.keep(Err(error())), bus);
            }
        }
    }

    /// What the server says that it can do.
    fn hear_abilities(&mut self, answer: &Message, bus: &mut Bus) {
        self.server = Server::Unknown;
        if answer.kind == Kind::Error {
            self.fail(bus, || refusal(answer));
            return;
        }
        match answer.body::<(Vec<String>,)>() {
            Ok((all,)) => {
                let has = |ability: &str| all.iter().any(|each| each == ability);
                self.server = Server::Known(Abilities {
                    buttons: has("actions"),
                    markup: has("body-markup"),
                });
            }
            Err(error) => {
                tracing::warn!(%error, "what the server of notifications can do does not read");
                self.fail(bus, || NotificationError::Unreadable);
            }
        }
    }

    /// What the server answers to the call that shows the notification at `place`.
    fn hear_shown(&mut self, place: usize, answer: &Message, bus: &mut Bus) {
        let live = &mut self.notifications[place];
        let Some((_, promise)) = live.call.take() else {
            return;
        };
        let number = match answer.kind {
            Kind::Error => Err(refusal(answer)),
            _ => match answer.body::<(u32,)>() {
                Ok((number @ 1..,)) => Ok(number),
                _ => Err(NotificationError::Unreadable),
            },
        };
        match number {
            Ok(number) => {
                // A server that does not replace shows both.
                if live.number.is_some_and(|former| former != number) {
                    live.close(bus);
                }
                live.number = Some(number);
                // One that came since the call was for the former.
                live.token = ActivationToken::none();
                if let Some(Next::Withdraw) = live.next {
                    live.next = None;
                    live.close(bus);
                }
                wake(promise.keep(Ok(())), bus);
                // A server that gives one number twice shows the last there.
                for (other, live) in self.notifications.iter_mut().enumerate() {
                    if other != place && live.number == Some(number) {
                        live.number = None;
                    }
                }
            }
            Err(error) => {
                // The one that it was to replace may still show, and would answer for it.
                live.close(bus);
                if let Some(Next::Withdraw) = live.next {
                    live.next = None;
                }
                wake(promise.keep(Err(error)), bus);
            }
        }
    }

    /// What the server tells every program.
    fn hear_signal(&mut self, signal: &Message, bus: &mut Bus) {
        let member = signal.member.as_deref().unwrap_or_default();
        let number = match member {
            "NotificationClosed" => signal
                .body::<(u32, u32)>()
                .map(|(number, _)| (number, None)),
            "ActionInvoked" | "ActivationToken" => signal
                .body::<(u32, String)>()
                .map(|(number, text)| (number, Some(text))),
            _ => return,
        };
        let Ok((number, text)) = number else {
            tracing::debug!(
                member,
                "a signal of the server of notifications does not read"
            );
            return;
        };
        // Most are other programs'.
        let mine = |each: &Live| each.number == Some(number);
        let Some(place) = self.notifications.iter().position(mine) else {
            return;
        };
        let live = &mut self.notifications[place];
        match (member, text) {
            ("ActivationToken", Some(token)) => live.token = ActivationToken::new(token),
            // Of what showed there before what the program asked since: the person did not see that.
            ("ActionInvoked", _) if live.call.is_some() || self.shared.asks_about(&live.name) => {}
            ("ActionInvoked", Some(key)) => {
                let button = if key == ITSELF {
                    None
                } else {
                    let place = key.parse::<usize>().ok();
                    let Some(name) = place.and_then(|place| live.buttons.get(place)) else {
                        tracing::debug!("a button that the notification does not have is pressed");
                        return;
                    };
                    Some(name.clone())
                };
                let press = Press {
                    notification: live.name.clone(),
                    button,
                    token: std::mem::take(&mut live.token),
                };
                // Most servers do so by themselves; one that does not would let it be pressed again.
                live.close(bus);
                let mut presses = self.shared.presses.borrow_mut();
                if presses.len() == MOST {
                    presses.pop_front();
                }
                presses.push_back(press);
                drop(presses);
                wake(self.shared.waker.take(), bus);
            }
            _ => live.number = None,
        }
    }
}

impl Live {
    fn new(name: String) -> Self {
        Self {
            name,
            number: None,
            call: None,
            next: None,
            buttons: Vec::new(),
            token: ActivationToken::none(),
        }
    }

    /// Whether it neither shows nor is about to.
    fn is_over(&self) -> bool {
        self.number.is_none() && self.call.is_none() && self.next.is_none()
    }

    /// Asks the server to show `asked`, in the place of what it shows.
    fn show(
        &mut self,
        bus: &mut Bus,
        asked: Asked,
        mut promise: Promise<Shown>,
        abilities: Abilities,
        identity: &Identity,
        program: &str,
    ) {
        let replaced = self.number.unwrap_or(0);
        let text = if abilities.markup {
            escaped(&asked.text)
        } else {
            asked.text
        };
        let mut actions = Vec::new();
        if abilities.buttons {
            // The press of the notification itself, which servers give no label.
            actions.extend([ITSELF.to_owned(), String::new()]);
            for (place, label) in asked.labels.into_iter().enumerate() {
                actions.extend([place.to_string(), label]);
            }
        }
        let mut hints =
            HashMap::from([("desktop-entry".to_owned(), Variant::new(identity.as_str()))]);
        if let Some(image) = asked.image {
            let side = |side: u32| i32::try_from(side).unwrap_or_default();
            let (width, height) = (side(image.width), side(image.height));
            // Its rows follow one another, of four channels of eight bits, the last the opacity.
            let pixels = image.pixels.to_vec();
            let image = (width, height, width * 4, true, 8, 4, pixels);
            hints.insert("image-data".to_owned(), Variant::new(image));
        }
        /// The server chooses how long it shows.
        const AS_LONG_AS_IT_WANTS: i32 = -1;
        let sent = Body::new((
            program,
            replaced,
            "",
            asked.title,
            text,
            actions,
            hints,
            AS_LONG_AS_IT_WANTS,
        ))
        .map_err(ConnectionError::from)
        .and_then(|body| call(bus, "Notify", body, 0));
        match sent {
            Ok(serial) => {
                promise.tell(Err(NotificationError::Gone));
                self.call = Some((serial, promise));
                self.buttons = asked.names;
            }
            Err(error) => {
                self.close(bus);
                let refused = NotificationError::Refused(Box::new(error));
                wake(promise.keep(Err(refused)), bus);
            }
        }
    }

    /// Takes it back: now, or once the server has numbered it.
    fn withdraw(&mut self, bus: &mut Bus) {
        let next = self.call.is_some().then_some(Next::Withdraw);
        if let Some(Next::Show(_, promise)) = std::mem::replace(&mut self.next, next) {
            wake(promise.keep(Ok(())), bus);
        }
        if self.call.is_none() {
            self.close(bus);
        }
    }

    /// Has the server show it no more, where it does.
    fn close(&mut self, bus: &mut Bus) {
        let Some(number) = self.number.take() else {
            return;
        };
        let closed = Body::new((number,))
            .map_err(ConnectionError::from)
            // An answer would only wake the program.
            .and_then(|body| call(bus, "CloseNotification", body, NO_REPLY_EXPECTED));
        if let Err(error) = closed {
            tracing::warn!(%error, "a notification stays, though the program withdrew it");
        }
    }
}

impl Conversation for Talk {
    fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        bus.follow(SERVER)?;
        self.take(bus);
        Ok(())
    }

    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
        match message.kind {
            Kind::Signal => {
                // From another program, it would press in the person's place.
                if message.interface.as_deref() != Some(SERVER) || !bus.is_from(SERVER, message) {
                    return false;
                }
                self.hear_signal(message, bus);
            }
            Kind::MethodReturn | Kind::Error => {
                let answers = |serial: u32| bus.answers(SERVER, serial, message);
                let place = (self.notifications.iter())
                    .position(|each| matches!(each.call, Some((serial, _)) if answers(serial)));
                if let Server::Asked(serial) = self.server
                    && answers(serial)
                {
                    self.hear_abilities(message, bus);
                } else if let Some(place) = place {
                    self.hear_shown(place, message, bus);
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        self.go_on(bus);
        false
    }

    /// What it showed went with it, and another numbers its own afresh.
    fn left(&mut self, service: &str, bus: &mut Bus) -> bool {
        if service == SERVER {
            self.server = Server::Unknown;
            self.fail(bus, || NotificationError::Gone);
            self.go_on(bus);
        }
        false
    }

    fn is_given_up(&mut self, bus: Option<&mut Bus>) -> bool {
        if !self.shared.closed.get() {
            return false;
        }
        let Some(bus) = bus else {
            return true;
        };
        for live in &mut self.notifications {
            live.withdraw(bus);
        }
        self.go_on(bus);
        // One under way is withdrawn once the server has numbered it.
        self.notifications.is_empty()
    }

    fn has_to_speak(&self) -> bool {
        !self.shared.asks.borrow().is_empty()
            || (self.shared.closed.get()
                && self.notifications.iter().all(|each| each.call.is_none()))
    }

    fn speak(&mut self, bus: &mut Bus) {
        self.take(bus);
    }
}

impl Drop for Talk {
    /// Without a bus, or as it goes: who waits is told that nothing shows.
    fn drop(&mut self) {
        self.shared.end();
    }
}

/// Calls the server, by the name of the one that holds the service where it is known: to the next one, what this one numbered would
/// be another program's.
fn call(bus: &mut Bus, member: &str, body: Body, flags: u8) -> Result<u32, ConnectionError> {
    let server = bus.holder(SERVER).unwrap_or(SERVER);
    let mut call = Message::method_call(server, PATH, SERVER, member, body);
    call.flags |= flags;
    bus.send(&call)
}

/// Wakes `waker` once the tie is free, which it may look at.
fn wake(waker: Option<Waker>, bus: &mut Bus) {
    if let Some(waker) = waker {
        bus.wake_after(waker);
    }
}

/// What an error in the place of an answer says.
fn refusal(error: &Message) -> NotificationError {
    let name = error.error_name.as_deref().unwrap_or_default();
    if is_missing(error) {
        tracing::debug!(name, "the desktop has no server of notifications");
        return NotificationError::Unavailable;
    }
    // The server left before it answered.
    if name == "org.freedesktop.DBus.Error.NoReply" {
        return NotificationError::Gone;
    }
    NotificationError::Refused(error.error_text().into())
}

/// `text` as markup that reads as it is.
fn escaped(text: &str) -> String {
    let mut markup = String::with_capacity(text.len());
    for each in text.chars() {
        match each {
            '&' => markup.push_str("&amp;"),
            '<' => markup.push_str("&lt;"),
            '>' => markup.push_str("&gt;"),
            _ => markup.push(each),
        }
    }
    markup
}

#[cfg(test)]
mod tests;
