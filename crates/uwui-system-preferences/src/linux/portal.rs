//! The conversation with the desktop's settings portal
//! ([`org.freedesktop.portal.Settings`](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html)).
//!
//! One write asks all: to hear each setting's changes and who holds the portal's name, then the settings themselves, which
//! starts the portal where it does not run. Any program of the session may send this one a signal or a reply, so the bus
//! alone is believed about who holds the name, and that holder alone about the settings.

use std::collections::{HashMap, HashSet};

use uwui_dbus::{
    BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Connection, ConnectionError, Kind, Message,
    MessageError, NO_REPLY_EXPECTED, Variant,
};

use super::settings::{Setting, Settings};
use crate::SystemPreferences;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.Settings";

/// The bus's error for a name that nobody holds and that nothing serves.
const NO_SUCH_SERVICE: &str = "org.freedesktop.DBus.Error.ServiceUnknown";

/// What `ReadAll` gives: each namespace's settings.
type All = HashMap<String, HashMap<String, Variant>>;

#[derive(Debug)]
pub(super) struct Portal {
    /// The unique name of who holds the portal's, as the bus said.
    holder: Option<String>,
    /// The serial of the call that asks who holds it.
    who: u32,
    /// The call for every setting that is not answered yet.
    asked: Option<Asked>,
    /// Whether the settings are whole: a change told before the first answer says nothing of the others.
    answered: bool,
    /// Whether the holder's last answer gave no settings.
    unread: bool,
    settings: Settings,
}

#[derive(Debug)]
struct Asked {
    serial: u32,
    /// The settings that changed since: a change told is never older than the answer.
    changed: HashSet<Setting>,
}

impl Portal {
    /// Asks everything of the portal on `bus`, whose answers [`Portal::hear`] takes.
    pub(super) fn ask(bus: &mut Connection) -> Result<Self, ConnectionError> {
        let holds = format!(
            "type='signal',sender='{BUS_NAME}',path='{BUS_PATH}',interface='{BUS_INTERFACE}',\
             member='NameOwnerChanged',arg0='{PORTAL}'"
        );
        listen(bus, &holds)?;
        // One rule for each: a desktop's namespace holds settings that nothing here reads, whose changes would wake the
        // program.
        for setting in Setting::ALL {
            let (namespace, key) = setting.names();
            let rule = format!(
                "type='signal',sender='{PORTAL}',path='{PATH}',interface='{INTERFACE}',\
                 member='SettingChanged',arg0='{namespace}',arg1='{key}'"
            );
            listen(bus, &rule)?;
        }
        let who = bus.send(&to_bus("GetNameOwner", Body::new((PORTAL,))?))?;
        Ok(Self {
            holder: None,
            who,
            asked: Some(ask_all(bus)?),
            answered: false,
            unread: false,
            settings: Settings::default(),
        })
    }

    /// What the desktop says, as far as it was heard.
    pub(super) fn said(&self) -> SystemPreferences {
        self.settings.said()
    }

    /// Takes `message`, and asks the settings again on `bus` where another program now holds the portal's name: whether the
    /// desktop said something.
    pub(super) fn hear(&mut self, message: Message, bus: &mut Connection) -> bool {
        let Some(sender) = message.sender.as_deref() else {
            return false;
        };
        let from_bus = sender == BUS_NAME;
        let from_holder = self.holder.as_deref() == Some(sender);
        match message.kind {
            Kind::Signal if from_bus => {
                self.hear_holder(&message, bus);
                false
            }
            Kind::Signal if from_holder => self.hear_change(&message, bus),
            Kind::MethodReturn if from_bus && message.reply_serial == Some(self.who) => {
                if let (None, Ok((holder,))) = (&self.holder, message.body::<(String,)>()) {
                    self.holder = Some(holder);
                }
                false
            }
            Kind::MethodReturn | Kind::Error if from_bus || from_holder => {
                match self.asked.take() {
                    Some(asked) if message.reply_serial == Some(asked.serial) => {
                        self.hear_all(&message, &asked, from_bus)
                    }
                    other => {
                        self.asked = other;
                        false
                    }
                }
            }
            _ => false,
        }
    }

    /// The bus says that the portal's name changed hands. A portal that comes back may say something else, as after an
    /// update of the desktop.
    fn hear_holder(&mut self, message: &Message, bus: &mut Connection) {
        if message.interface.as_deref() != Some(BUS_INTERFACE)
            || message.member.as_deref() != Some("NameOwnerChanged")
        {
            return;
        }
        let Ok((name, _, new)) = message.body::<(String, String, String)>() else {
            return;
        };
        if name != PORTAL {
            return;
        }
        let had = self.holder.take().is_some();
        if new.is_empty() {
            // Its answer comes no more; what it said stays.
            if had {
                self.asked = None;
            }
            return;
        }
        self.holder = Some(new);
        self.unread = false;
        // The first call waits in the bus for the portal that it started: that one answers it.
        if had || self.asked.is_none() {
            self.ask_again(bus);
        }
    }

    fn ask_again(&mut self, bus: &mut Connection) {
        self.asked = match ask_all(bus) {
            Ok(asked) => Some(asked),
            Err(error) => {
                tracing::warn!(%error, "the settings' portal cannot be asked again");
                None
            }
        };
    }

    /// The portal says that a setting changed.
    fn hear_change(&mut self, message: &Message, bus: &mut Connection) -> bool {
        if message.interface.as_deref() != Some(INTERFACE)
            || message.member.as_deref() != Some("SettingChanged")
        {
            return false;
        }
        let (namespace, key, value) = match message.body::<(String, String, Variant)>() {
            Ok(change) => change,
            Err(error) => {
                tracing::warn!(%error, "a change of a setting does not read");
                return false;
            }
        };
        let Some(setting) = Setting::named(&namespace, &key) else {
            return false;
        };
        if let Some(asked) = &mut self.asked {
            asked.changed.insert(setting);
        }
        self.settings.set(setting, value);
        if self.unread && self.asked.is_none() {
            // One that speaks may answer now.
            self.ask_again(bus);
        }
        self.answered
    }

    /// The answer of the portal, or of the bus in its place, to the call for every setting.
    fn hear_all(&mut self, answer: &Message, asked: &Asked, from_bus: bool) -> bool {
        let unread_before = std::mem::replace(&mut self.unread, true);
        if answer.kind == Kind::Error {
            let error = answer.error_text();
            if unread_before && self.answered {
                // What it told since its last error stays.
                tracing::debug!(%error, "the settings' portal still does not answer");
                return false;
            }
            // Nothing serves the name, or what does has no settings: the desktop says nothing.
            if !from_bus || answer.error_name.as_deref() == Some(NO_SUCH_SERVICE) {
                tracing::debug!(%error, "the desktop has no settings' portal");
                self.settings = Settings::default();
                self.answered = true;
                return true;
            }
            tracing::warn!(%error, "the settings' portal does not answer: the last values known stay");
            return false;
        }
        let read: Result<(All,), MessageError> = answer.body();
        let mut all = match read {
            Ok((all,)) => all,
            Err(error) => {
                tracing::warn!(%error, "the settings' portal's answer does not read");
                return false;
            }
        };
        for setting in Setting::ALL {
            if asked.changed.contains(&setting) {
                continue;
            }
            let (namespace, key) = setting.names();
            match all.get_mut(namespace).and_then(|keys| keys.remove(key)) {
                Some(value) => self.settings.set(setting, value),
                None => self.settings.forget(setting),
            }
        }
        self.answered = true;
        self.unread = false;
        true
    }
}

fn to_bus(member: &str, body: Body) -> Message {
    Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, member, body)
}

/// Asks the bus for the signals of `rule`.
fn listen(bus: &mut Connection, rule: &str) -> Result<(), ConnectionError> {
    let mut call = to_bus("AddMatch", Body::new((rule,))?);
    // An answer would only wake the program: the rules are this crate's own, and good.
    call.flags |= NO_REPLY_EXPECTED;
    bus.send(&call).map(drop)
}

fn ask_all(bus: &mut Connection) -> Result<Asked, ConnectionError> {
    let mut namespaces: Vec<&str> = Setting::ALL.iter().map(|each| each.names().0).collect();
    namespaces.dedup();
    let body = Body::new((namespaces,))?;
    let serial = bus.send(&Message::method_call(
        PORTAL, PATH, INTERFACE, "ReadAll", body,
    ))?;
    Ok(Asked {
        serial,
        changed: HashSet::new(),
    })
}
