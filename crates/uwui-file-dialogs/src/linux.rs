//! Linux: the desktop's own window, through its portal
//! ([`org.freedesktop.portal.FileChooser`](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.FileChooser.html)),
//! which serves a program in a sandbox too.

mod uri;

use std::collections::HashMap;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use uwui_dbus::{Body, ConnectionError, Kind, Message, NO_REPLY_EXPECTED, ObjectPath, Variant};
use uwui_system::linux::{Bus, Conversation, PORTAL};
use uwui_system::{System, WindowName};

use crate::answer::Chosen;
use crate::{Asked, Beginning, FileDialogError, Promise, Under};

const PATH: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// The errors that say that the desktop has no such window: nothing serves the portal, or what does shows none. The bus's own,
/// `dbus-daemon`'s and `dbus-broker`'s, are for a portal that is not there; [`SPAWN`] begins those for one that does not start.
const UNAVAILABLE: [&str; 6] = [
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.UnknownInterface",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.TimedOut",
];
const SPAWN: &str = "org.freedesktop.DBus.Error.Spawn.";

pub(crate) fn show(
    system: &System,
    beginning: Beginning,
    asked: Asked,
    under: Under,
    mut promise: Promise,
) {
    let token = match token() {
        Ok(token) => token,
        Err(error) => {
            promise.tell(Err(FileDialogError::Refused(Box::new(error))));
            return;
        }
    };
    system.converse(Open {
        beginning,
        asked,
        under,
        token,
        call: 0,
        request: None,
        promise,
    });
}

/// What names the request, and nobody else can guess: another program could not wait for its answer.
fn token() -> Result<String, getrandom::Error> {
    let mut bits = [0; 16];
    getrandom::fill(&mut bits)?;
    Ok(format!("uwui_{:032x}", u128::from_ne_bytes(bits)))
}

fn send(
    bus: &mut Bus,
    beginning: &Beginning,
    asked: &Asked,
    under: &Under,
    token: &str,
) -> Result<u32, ConnectionError> {
    bus.meet_the_portals()?;
    // Before the call: a fast answer would come before it is listened for. It is sent to this program alone.
    bus.listen(&format!(
        "type='signal',sender='{PORTAL}',interface='{REQUEST}',member='Response',\
         path_namespace='{PATH}/request'"
    ))?;
    let mut options = HashMap::from([("handle_token".to_owned(), Variant::new(token))]);
    match asked {
        Asked::File => {}
        Asked::Files => {
            options.insert("multiple".to_owned(), Variant::new(true));
        }
        Asked::Folder => {
            options.insert("directory".to_owned(), Variant::new(true));
        }
        Asked::Save(name) => {
            if let Some(name) = name {
                options.insert("current_name".to_owned(), Variant::new(name.as_str()));
            }
        }
    }
    if let Some(folder) = beginning.folder.as_deref().and_then(ended) {
        options.insert("current_folder".to_owned(), Variant::new(folder));
    }
    let method = match asked {
        Asked::Save(_) => "SaveFile",
        _ => "OpenFile",
    };
    // Without a name, the portal places the window alone.
    let window = match under {
        Some((_, Some(WindowName::Portal(name)))) => name.as_str(),
        _ => "",
    };
    let title = beginning.title.as_deref().unwrap_or_default();
    let body = Body::new((window, title, options))?;
    bus.send(&Message::method_call(PORTAL, PATH, CHOOSER, method, body))
}

/// The bytes of `folder` as the portal takes them, a zero after them; none where they hold one, or lead nowhere certain.
fn ended(folder: &Path) -> Option<Vec<u8>> {
    let bytes = folder.as_os_str().as_bytes();
    (folder.is_absolute() && !bytes.contains(&0)).then(|| [bytes, b"\0"].concat())
}

/// A window that shows, or is about to.
struct Open {
    beginning: Beginning,
    asked: Asked,
    under: Under,
    token: String,
    /// The call that asked for it, once begun: 0 is no call's.
    call: u32,
    /// The object by which its answer comes, once the portal named it.
    request: Option<ObjectPath>,
    promise: Promise,
}

impl Open {
    /// Whether `path` is the object by which the answer comes: the one that the portal named, or before it did, the one that
    /// the specification gives it.
    fn is_request(&self, path: &str, bus: &Bus) -> bool {
        if let Some(request) = &self.request {
            return request.as_str() == path;
        }
        bus.unique_name().is_some_and(|name| {
            let sender = name.trim_start_matches(':').replace('.', "_");
            path == format!("{PATH}/request/{sender}/{}", self.token)
        })
    }
}

impl Conversation for Open {
    fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        let sent = send(bus, &self.beginning, &self.asked, &self.under, &self.token);
        // What is said if nothing answers: the bus went, or the portal did.
        self.promise.tell(Err(match &sent {
            Ok(_) => FileDialogError::Gone,
            Err(error) => FileDialogError::Refused(Box::new(error.clone())),
        }));
        self.call = sent?;
        Ok(())
    }

    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
        if bus.answers(PORTAL, self.call, message) {
            let refused = match message.kind {
                Kind::Error => refusal(message),
                _ => match message.body::<(ObjectPath,)>() {
                    Ok((request,)) => {
                        self.request = Some(request);
                        return false;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the portal names no request for the window that chooses files");
                        FileDialogError::Unreadable
                    }
                },
            };
            self.promise.tell(Err(refused));
            return true;
        }
        let answers = message.kind == Kind::Signal
            && message.interface.as_deref() == Some(REQUEST)
            && message.member.as_deref() == Some("Response")
            && message
                .path
                .as_deref()
                .is_some_and(|path| self.is_request(path, bus))
            && bus.is_from(PORTAL, message);
        if answers {
            self.promise.tell(response(message));
        }
        answers
    }

    /// A question on its way as another portal takes the place of the first ends too, though the second may show its window:
    /// nothing tells which of them got it, and the first would never answer.
    fn left(&mut self, service: &str, _: &mut Bus) -> bool {
        service == PORTAL
    }

    /// The program's window closed: this one goes with it, once the portal named the request, without which it may not know yet
    /// what to close.
    fn is_given_up(&mut self, bus: Option<&mut Bus>) -> bool {
        let closed = matches!(&self.under, Some((parent, _)) if parent.is_closed());
        if !closed || (self.call != 0 && self.request.is_none()) {
            return false;
        }
        if let (Some(request), Some(bus)) = (&self.request, bus)
            && let Err(error) = close(bus, request)
        {
            tracing::warn!(%error, "the window that chooses files stays, though the program's closed");
        }
        self.promise.tell(Ok(None));
        true
    }
}

/// Asks the portal to close the window of `request`.
fn close(bus: &mut Bus, request: &ObjectPath) -> Result<(), ConnectionError> {
    let mut call = Message::method_call(PORTAL, request.as_str(), REQUEST, "Close", Body::empty());
    // An answer would only wake the program.
    call.flags |= NO_REPLY_EXPECTED;
    bus.send(&call).map(drop)
}

/// What an error in the place of the window says.
fn refusal(error: &Message) -> FileDialogError {
    let name = error.error_name.as_deref().unwrap_or_default();
    if UNAVAILABLE.contains(&name) || name.starts_with(SPAWN) {
        tracing::debug!(name, "the desktop has no window that chooses files");
        return FileDialogError::Unavailable;
    }
    // The portal left before it named the request.
    if name == "org.freedesktop.DBus.Error.NoReply" {
        return FileDialogError::Gone;
    }
    FileDialogError::Refused(error.error_text().into())
}

/// What the portal says that the person chose.
fn response(message: &Message) -> Chosen {
    let (code, mut results) = match message.body::<(u32, HashMap<String, Variant>)>() {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(%error, "the answer of the window that chooses files does not read");
            return Err(FileDialogError::Unreadable);
        }
    };
    match code {
        0 => {}
        1 => return Ok(None),
        // Ended in another way than by its button: GTK's portal says so when the person closes the window by Escape, and any does
        // when the window itself failed, which nothing tells apart.
        code => {
            tracing::debug!(
                code,
                "the window that chooses files closed without a choice"
            );
            return Ok(None);
        }
    }
    let files: Option<Vec<PathBuf>> = results
        .remove("uris")
        .and_then(Variant::into_inner::<Vec<String>>)
        .and_then(|uris| uris.iter().map(|uri| uri::path(uri)).collect());
    match files {
        Some(files) => Ok(Some(files)),
        None => {
            // Not the names themselves, which are the person's.
            tracing::warn!("the window that chooses files names what is no file of this computer");
            Err(FileDialogError::Unreadable)
        }
    }
}

#[cfg(test)]
mod tests;
