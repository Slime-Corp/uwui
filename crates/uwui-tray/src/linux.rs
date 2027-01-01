//! Linux: the icon as an object of the program's on the bus of the session, which the desktop's bars read
//! ([`org.kde.StatusNotifierItem`](https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/)), and its menu as another
//! (`com.canonical.dbusmenu`, [`menu`]).
//!
//! The program tells the one that keeps the list of the icons, the *watcher*, of a name on the bus; each bar reads the list, then the
//! icon. To take the icon away is to give that name back. A watcher says that a bar shows the icons even where none does: the icon shows
//! once somebody who is still there read its image.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll};

use uwui_dbus::{
    BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, ConnectionError, Kind, Message, NO_REPLY_EXPECTED,
    ObjectPath, Variant,
};
use uwui_system::linux::{Bus, Conversation};
use uwui_system::{ActivationToken, Image, System, WayBack};

use crate::shown::{ITSELF, Numbered, Shown};
use crate::{Icon, Press};

mod menu;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";

const ITEM: &str = "org.kde.StatusNotifierItem";
/// Where a bar looks for the icon of a name that it is told of.
const PATH: &str = "/StatusNotifierItem";

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
const UNKNOWN_PROPERTY: &str = "org.freedesktop.DBus.Error.UnknownProperty";
const READ_ONLY: &str = "org.freedesktop.DBus.Error.PropertyReadOnly";
const INVALID: &str = "org.freedesktop.DBus.Error.InvalidArgs";

/// How many of those who read the icon are followed: more bars than a desktop has, and few enough for the rules that the bus keeps for
/// each. One more counts for none, so that the program shows itself rather than run unseen.
const READERS: usize = 8;

/// What a call is answered: an error's name and why, where it is refused.
type Answered = Result<Body, (&'static str, &'static str)>;

/// An image as the bars take it: its sides, then its rows from the top, each pixel its opacity, red, green and blue.
type Pixmap = (i32, i32, Vec<u8>);

pub(crate) struct Desk {
    system: System,
    program: String,
    shared: Rc<Shared>,
}

/// What the program and its conversation with the bars share.
struct Shared {
    shown: RefCell<Shown>,
    way_back: WayBack,
    /// What shows is not what the bars were told of last.
    changed: Cell<bool>,
    /// Whether a conversation is there.
    talks: Cell<bool>,
    /// The program shows no more.
    closed: Cell<bool>,
}

impl Desk {
    pub(crate) fn new(system: &System, program: String) -> Self {
        Self {
            system: system.clone(),
            program,
            shared: Rc::new(Shared {
                shown: RefCell::default(),
                way_back: system.way_back(),
                changed: Cell::new(false),
                talks: Cell::new(false),
                closed: Cell::new(false),
            }),
        }
    }

    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    pub(crate) fn show(&self, icon: Icon) {
        self.shared.shown.borrow_mut().show(icon);
        self.shared.changed.set(true);
        if !self.shared.talks.replace(true) {
            // Without a bus, it goes at once.
            self.system.converse(Talk {
                name: name(),
                id: self.system.identity().to_string(),
                program: self.program.clone(),
                shared: Rc::clone(&self.shared),
                naming: Naming::Free,
                watcher: None,
                registering: None,
                registered: false,
                readers: Vec::new(),
                token: ActivationToken::none(),
                revision: 1,
            });
        }
    }

    pub(crate) fn hide(&self) {
        self.shared.shown.borrow_mut().hide();
        self.shared.changed.set(true);
        self.shared.way_back.close();
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.shared.way_back.is_open()
    }

    pub(crate) fn poll_pressed(&self, context: &mut Context<'_>) -> Poll<Press> {
        self.shared.shown.borrow_mut().poll_pressed(context)
    }
}

impl Drop for Desk {
    /// At the next read, the icon goes.
    fn drop(&mut self) {
        self.shared.closed.set(true);
        self.shared.way_back.close();
    }
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Desk")
            .field("program", &self.program)
            .finish_non_exhaustive()
    }
}

/// A name for an icon, which no other of this session has, as the bars expect it.
fn name() -> String {
    static ICONS: AtomicU32 = AtomicU32::new(1);
    let icon = ICONS.fetch_add(1, Ordering::Relaxed);
    format!("{ITEM}-{}-{icon}", std::process::id())
}

/// The program's conversation with the watcher and the bars, from the first icon on.
struct Talk {
    /// The icon's name on the bus.
    name: String,
    /// The program's name, for the system and for a person.
    id: String,
    program: String,
    shared: Rc<Shared>,
    naming: Naming,
    /// Who keeps the list of the icons, by its own name on the bus.
    watcher: Option<String>,
    /// The call that has it know this icon.
    registering: Option<u32>,
    registered: bool,
    /// Who read the icon's image.
    readers: Vec<Reader>,
    /// What came just before a press.
    token: ActivationToken,
    /// The number of the menu's state.
    revision: u32,
}

/// One who read the icon's image.
struct Reader {
    /// Its own name on the bus.
    name: String,
    /// The call that asks the bus whether it is still there: it may have left before its end was listened to, and none would tell.
    asked: Option<u32>,
}

/// Whether the icon's name is the program's.
#[derive(Clone, Copy, PartialEq)]
enum Naming {
    Free,
    /// Asked of the bus by this call.
    Asked(u32),
    Held,
    /// The bus refused it.
    Refused,
}

impl Talk {
    /// Brings the bus to what the program shows.
    fn go_on(&mut self, bus: &mut Bus) {
        if self.shared.shown.borrow().icon().is_none() {
            self.leave(bus);
            return;
        }
        let done = match self.naming {
            Naming::Free => self.ask_for_the_name(bus),
            Naming::Held => self.register(bus),
            Naming::Asked(_) | Naming::Refused => Ok(()),
        };
        if let Err(error) = done {
            tracing::warn!(%error, "the desktop's bar is not told of the program's icon");
        }
        self.tell_the_way_back();
    }

    fn ask_for_the_name(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        // To fail at once rather than wait behind another program.
        const DO_NOT_QUEUE: u32 = 4;
        let body = Body::new((self.name.as_str(), DO_NOT_QUEUE))?;
        self.naming = Naming::Asked(bus.send(&to_bus("RequestName", body))?);
        Ok(())
    }

    /// Has the watcher that is there now know the icon.
    fn register(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        let watcher = bus.holder(WATCHER);
        if self.watcher.as_deref() != watcher {
            // What the former one knew went with it.
            self.watcher = watcher.map(str::to_owned);
            self.registered = false;
            self.registering = None;
            if let Some(watcher) = &self.watcher {
                let body = Body::new((self.name.as_str(),))?;
                let member = "RegisterStatusNotifierItem";
                let call = Message::method_call(watcher, WATCHER_PATH, WATCHER, member, body);
                self.registering = Some(bus.send(&call)?);
            }
        }
        Ok(())
    }

    /// Takes the icon away from every bar.
    fn leave(&mut self, bus: &mut Bus) {
        if self.naming != Naming::Free && self.naming != Naming::Refused {
            // One asked and not given yet is given back too: the bus takes the calls in their order.
            let released = Body::new((self.name.as_str(),)).map_err(ConnectionError::from);
            let released = released.and_then(|body| {
                let mut call = to_bus("ReleaseName", body);
                // An answer would only wake the program.
                call.flags |= NO_REPLY_EXPECTED;
                bus.send(&call)
            });
            if let Err(error) = released {
                tracing::warn!(%error, "the program's icon may stay, though the program took it away");
            }
            self.naming = Naming::Free;
        }
        self.watcher = None;
        self.registering = None;
        self.registered = false;
        self.token = ActivationToken::none();
        for reader in std::mem::take(&mut self.readers) {
            unfollow(bus, &reader.name);
        }
    }

    /// Says whether a bar shows the icon, which leads a person back to the program.
    fn tell_the_way_back(&self) {
        if self.registered && self.readers.iter().any(|each| each.asked.is_none()) {
            self.shared.way_back.open();
        } else {
            self.shared.way_back.lose();
        }
    }

    /// The bus's answer to the claim of the icon's name.
    fn hear_name(&mut self, answer: &Message) {
        /// The name is the program's, now or already.
        const HELD: [u32; 2] = [1, 4];
        self.naming = match answer.body::<(u32,)>() {
            Ok((given,)) if answer.kind == Kind::MethodReturn && HELD.contains(&given) => {
                Naming::Held
            }
            _ => {
                let name = answer.error_name.as_deref();
                tracing::warn!(name, "the bus gives no name to the program's icon");
                Naming::Refused
            }
        };
    }

    fn hear_registered(&mut self, answer: &Message) {
        self.registering = None;
        self.registered = answer.kind == Kind::MethodReturn;
        if !self.registered {
            let name = answer.error_name.as_deref();
            tracing::warn!(name, "the desktop's bar does not take the program's icon");
        }
    }

    /// The bus says that somebody left: one who read the icon, perhaps.
    fn hear_gone(&mut self, signal: &Message, bus: &mut Bus) {
        let Ok((name, _, next)) = signal.body::<(String, String, String)>() else {
            return;
        };
        if next.is_empty()
            && let Some(place) = self.readers.iter().position(|each| each.name == name)
        {
            self.readers.swap_remove(place);
            unfollow(bus, &name);
        }
    }

    /// The bus's answer about the reader at `place`: whether it is still there.
    fn hear_reader(&mut self, place: usize, answer: &Message, bus: &mut Bus) {
        if matches!(answer.body(), Ok((true,))) {
            self.readers[place].asked = None;
        } else {
            let reader = self.readers.swap_remove(place);
            unfollow(bus, &reader.name);
        }
    }

    /// `reader` is given the icon's image: a bar, most often.
    fn follow(&mut self, reader: &str, bus: &mut Bus) {
        if self.readers.len() == READERS || self.readers.iter().any(|each| each.name == reader) {
            return;
        }
        // Before the answer that it waits for, so that the bus tells of its end however soon it comes.
        if let Err(error) = bus.listen(&end_of(reader)) {
            tracing::debug!(%error, "the end of a bar will not be known");
            return;
        }
        let asked = Body::new((reader,)).map_err(ConnectionError::from);
        match asked.and_then(|body| bus.send(&to_bus("NameHasOwner", body))) {
            Ok(call) => self.readers.push(Reader {
                name: reader.to_owned(),
                asked: Some(call),
            }),
            Err(error) => {
                tracing::debug!(%error, "nothing says whether a bar is still there");
                unfollow(bus, reader);
            }
        }
    }

    /// Answers `call`, made to the icon or to its menu.
    fn hear_call(&mut self, call: &Message, bus: &mut Bus) {
        let shared = Rc::clone(&self.shared);
        let shown = shared.shown.borrow();
        let Some(icon) = shown.icon() else {
            return;
        };
        let on_menu = call.path.as_deref() == Some(menu::PATH);
        let interface = call.interface.as_deref();
        let member = call.member.as_deref().unwrap_or_default();
        let mut pressed = None;
        let answered = match (interface, member) {
            (Some(PROPERTIES), _) => self.properties(call, icon, on_menu, bus),
            (Some(INTROSPECTABLE), "Introspect") => {
                let described = if on_menu { menu::DESCRIBED } else { DESCRIBED };
                answer((described,))
            }
            (Some(menu::MENU) | None, _) if on_menu => {
                menu::answer(call, icon, self.revision, &mut pressed)
            }
            (Some(ITEM) | None, _) if !on_menu => match member {
                "Activate" => {
                    pressed = Some(ITSELF);
                    Ok(Body::empty())
                }
                "ProvideXdgActivationToken" => match call.body::<(String,)>() {
                    Ok((token,)) => {
                        self.token = ActivationToken::new(token);
                        Ok(Body::empty())
                    }
                    Err(_) => Err((INVALID, "the token does not read")),
                },
                // A bar shows the menu by itself; the other button and the wheel do nothing.
                "ContextMenu" | "SecondaryActivate" | "Scroll" => Ok(Body::empty()),
                _ => Err((UNKNOWN_METHOD, "the icon has no such method")),
            },
            _ => Err((UNKNOWN_METHOD, "the program has no such method")),
        };
        drop(shown);
        reply(bus, call, answered);
        if let Some(number) = pressed {
            let token = std::mem::take(&mut self.token);
            let waker = shared.shown.borrow_mut().press(number, token);
            if let Some(waker) = waker {
                bus.wake_after(waker);
            }
        }
    }

    fn properties(
        &mut self,
        call: &Message,
        icon: &Numbered,
        on_menu: bool,
        bus: &mut Bus,
    ) -> Answered {
        const UNREADABLE: (&str, &str) = (INVALID, "its arguments do not read");
        let all = |of: &str, images: bool| match of {
            ITEM if !on_menu => self.described(icon, images),
            menu::MENU if on_menu => menu::properties(),
            _ => HashMap::new(),
        };
        let (answered, reads) = match call.member.as_deref() {
            Some("GetAll") => {
                let (of,) = call.body::<(String,)>().map_err(|_| UNREADABLE)?;
                let all = all(&of, true);
                let reads = all.contains_key(PIXMAP);
                (answer((all,))?, reads)
            }
            Some("Get") => {
                let (of, name) = call.body::<(String, String)>().map_err(|_| UNREADABLE)?;
                let reads = name == PIXMAP;
                let one = all(&of, reads).remove(&name);
                let one = one.ok_or((UNKNOWN_PROPERTY, "no such property"))?;
                (answer((one,))?, reads)
            }
            Some("Set") => return Err((READ_ONLY, "the program alone changes them")),
            _ => return Err((UNKNOWN_METHOD, "the program has no such method")),
        };
        if reads && let Some(reader) = &call.sender {
            self.follow(reader, bus);
        }
        Ok(answered)
    }

    /// The icon's properties, those that a bar may ask for though the program has nothing to say there included. Its `images`, which are
    /// long to write, where they are wanted alone.
    fn described(&self, icon: &Numbered, images: bool) -> HashMap<String, Variant> {
        let images = icon.images.iter().filter(|_| images);
        let images: Vec<Pixmap> = images.map(pixmap).collect();
        let none = Vec::<Pixmap>::new;
        let tooltip = ("", none(), icon.tooltip.as_str(), "");
        let menu = ObjectPath::new(menu::PATH);
        let mut all: HashMap<_, _> = [
            ("Category", Variant::new("ApplicationStatus")),
            ("Id", Variant::new(self.id.as_str())),
            ("Title", Variant::new(self.program.as_str())),
            ("Status", Variant::new("Active")),
            ("WindowId", Variant::new(0_i32)),
            ("IconName", Variant::new("")),
            (PIXMAP, Variant::new(images)),
            ("OverlayIconName", Variant::new("")),
            ("OverlayIconPixmap", Variant::new(none())),
            ("AttentionIconName", Variant::new("")),
            ("AttentionIconPixmap", Variant::new(none())),
            ("AttentionMovieName", Variant::new("")),
            ("ToolTip", Variant::new(tooltip)),
            ("ItemIsMenu", Variant::new(false)),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into();
        if let Ok(menu) = menu {
            all.insert("Menu".to_owned(), Variant::new(menu));
        }
        all
    }

    /// Tells the bars that the icon is another.
    fn tell_the_change(&mut self, bus: &mut Bus) {
        self.revision = self.revision.wrapping_add(1).max(1);
        let signal = |member| Message::signal(PATH, ITEM, member, Body::empty());
        let told = menu::changed(self.revision).and_then(|menu| {
            for signal in [signal("NewIcon"), signal("NewToolTip"), menu] {
                bus.send(&signal)?;
            }
            Ok(())
        });
        if let Err(error) = told {
            tracing::warn!(%error, "the desktop's bar may show a former icon of the program's");
        }
    }
}

const PIXMAP: &str = "IconPixmap";

impl Conversation for Talk {
    fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        bus.follow(WATCHER)?;
        self.shared.changed.set(false);
        self.go_on(bus);
        Ok(())
    }

    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
        let from_bus = message.sender.as_deref() == Some(BUS_NAME);
        match message.kind {
            Kind::MethodCall => self.hear_call(message, bus),
            Kind::MethodReturn | Kind::Error => {
                let named = matches!(self.naming, Naming::Asked(call) if message.reply_serial == Some(call));
                if named && from_bus {
                    self.hear_name(message);
                } else if let Some(call) = self.registering
                    && message.reply_serial == Some(call)
                    && (message.sender == self.watcher || (from_bus && message.kind == Kind::Error))
                {
                    self.hear_registered(message);
                } else if from_bus
                    && let Some(call) = message.reply_serial
                    && let Some(place) =
                        (self.readers.iter()).position(|each| each.asked == Some(call))
                {
                    self.hear_reader(place, message, bus);
                }
            }
            Kind::Signal => {
                if from_bus && message.member.as_deref() == Some("NameOwnerChanged") {
                    self.hear_gone(message, bus);
                }
            }
            _ => return false,
        }
        // Who keeps the list may be another since this message.
        self.go_on(bus);
        false
    }

    /// Another one is told of the icon as it comes.
    fn left(&mut self, _: &str, _: &mut Bus) -> bool {
        false
    }

    fn is_given_up(&mut self, bus: Option<&mut Bus>) -> bool {
        if !self.shared.closed.get() {
            return false;
        }
        if let Some(bus) = bus {
            self.leave(bus);
        }
        true
    }

    fn serves(&self, path: &str) -> bool {
        (path == PATH || path == menu::PATH)
            && !self.shared.closed.get()
            && self.shared.shown.borrow().icon().is_some()
    }

    fn has_to_speak(&self) -> bool {
        self.shared.changed.get() || self.shared.closed.get()
    }

    fn speak(&mut self, bus: &mut Bus) {
        if self.shared.closed.get() || !self.shared.changed.replace(false) {
            return;
        }
        if self.registered && self.shared.shown.borrow().icon().is_some() {
            self.tell_the_change(bus);
        }
        self.go_on(bus);
    }
}

impl Drop for Talk {
    /// Without a bus, or as it goes: no bar shows the icon.
    fn drop(&mut self) {
        self.shared.talks.set(false);
        self.shared.way_back.lose();
    }
}

/// `image` as the bars take it.
fn pixmap(image: &Image) -> Pixmap {
    let side = |side: u32| i32::try_from(side).unwrap_or_default();
    let pixels = image.pixels().as_chunks::<4>().0;
    let pixels = pixels
        .iter()
        .flat_map(|&[red, green, blue, opacity]| [opacity, red, green, blue])
        .collect();
    (side(image.width()), side(image.height()), pixels)
}

/// The signal by which the bus tells that `reader` left.
fn end_of(reader: &str) -> String {
    format!(
        "type='signal',sender='{BUS_NAME}',path='{BUS_PATH}',interface='{BUS_INTERFACE}',\
         member='NameOwnerChanged',arg0='{reader}'"
    )
}

fn unfollow(bus: &mut Bus, reader: &str) {
    if let Err(error) = bus.unlisten(&end_of(reader)) {
        tracing::debug!(%error, "the bus still tells of a bar that left");
    }
}

fn answer(arguments: impl uwui_dbus::Arguments + uwui_dbus::ToBus) -> Answered {
    Body::new(arguments).map_err(|error| {
        tracing::warn!(%error, "the program's icon cannot be described");
        (INVALID, "the program cannot say it")
    })
}

/// Answers `call`, where who made it waits for that.
fn reply(bus: &mut Bus, call: &Message, answered: Answered) {
    if !call.expects_reply() {
        return;
    }
    let reply = match answered {
        Ok(body) => Message::method_return(call, body),
        Err((name, why)) => Message::error(call, name, why),
    };
    if let Err(error) = bus.send(&reply) {
        tracing::debug!(%error, "a call to the program's icon is not answered");
    }
}

fn to_bus(member: &str, body: Body) -> Message {
    Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, member, body)
}

/// What the icon answers, as GNOME's extension reads it to know that the icon may be pressed.
const DESCRIBED: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="org.kde.StatusNotifierItem">
    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="WindowId" type="i" access="read"/>
    <property name="IconName" type="s" access="read"/>
    <property name="IconPixmap" type="a(iiay)" access="read"/>
    <property name="OverlayIconName" type="s" access="read"/>
    <property name="OverlayIconPixmap" type="a(iiay)" access="read"/>
    <property name="AttentionIconName" type="s" access="read"/>
    <property name="AttentionIconPixmap" type="a(iiay)" access="read"/>
    <property name="AttentionMovieName" type="s" access="read"/>
    <property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <method name="Activate"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
    <method name="SecondaryActivate"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
    <method name="ContextMenu"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
    <method name="Scroll"><arg name="delta" type="i" direction="in"/><arg name="orientation" type="s" direction="in"/></method>
    <method name="ProvideXdgActivationToken"><arg name="token" type="s" direction="in"/></method>
    <signal name="NewIcon"/>
    <signal name="NewToolTip"/>
  </interface>
</node>
"#;

#[cfg(test)]
mod tests;
