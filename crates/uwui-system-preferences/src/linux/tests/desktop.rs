//! A desktop of the tests' own: a real `dbus-daemon`, on a socket in a folder of its own, and a settings portal that says
//! what a test gives it. Nothing of the person's session is reached.
//!
//! `uwui-desktop`'s tests take this file too: it uses `uwui-dbus` alone.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use uwui_dbus::{
    Address, BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Connection, Descriptors, Kind, Message,
    Variant,
};

pub const PORTAL: &str = "org.freedesktop.portal.Desktop";
pub const PATH: &str = "/org/freedesktop/portal/desktop";
pub const INTERFACE: &str = "org.freedesktop.portal.Settings";
pub const APPEARANCE: &str = "org.freedesktop.appearance";
pub const GNOME: &str = "org.gnome.desktop.interface";
pub const GNOME_ACCESSIBILITY: &str = "org.gnome.desktop.a11y.interface";
pub const GNOME_WINDOWS: &str = "org.gnome.desktop.wm.preferences";

/// A session's bus, with the policy of the `session.conf` that dbus installs.
pub struct Bus {
    child: Child,
    folder: PathBuf,
    pub address: Address,
}

impl Bus {
    /// Starts one, its folder named after `name`.
    pub fn start(name: &str) -> Bus {
        Bus::with_service(name, None)
    }

    /// Starts one that runs `program`, found on the path, once somebody calls who holds the name `service`.
    #[allow(
        dead_code,
        reason = "for the tests of uwui-system and uwui-file-dialogs"
    )]
    pub fn starting(name: &str, service: &str, program: &str) -> Bus {
        let path = std::env::var_os("PATH").expect("a path");
        let program = std::env::split_paths(&path)
            .map(|folder| folder.join(program))
            .find(|program| program.is_file())
            .expect("the program, which the development shell has on its path");
        let service = format!(
            "[D-BUS Service]\nName={service}\nExec={}\n",
            program.display()
        );
        Bus::with_service(name, Some(&service))
    }

    fn with_service(name: &str, service: Option<&str>) -> Bus {
        let folder =
            std::env::temp_dir().join(format!("uwui-desktop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).expect("a folder");
        let address = Address::unix(folder.join("bus"));
        let configuration = folder.join("bus.conf");
        let services = service.map_or_else(String::new, |service| {
            std::fs::write(folder.join("test.service"), service).expect("a service");
            format!("<servicedir>{}</servicedir>", folder.display())
        });
        let text = format!(
            "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth>{services}\
             <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
             <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>"
        );
        std::fs::write(&configuration, text).expect("a configuration");
        let mut child = Command::new("dbus-daemon")
            .arg("--nofork")
            .arg(format!("--config-file={}", configuration.display()))
            .arg("--print-address")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon, which the development shell has on its path");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("its output"))
            .read_line(&mut line)
            .expect("its address");
        assert_ne!(line, "", "the bus listens");
        Bus {
            child,
            folder,
            address,
        }
    }

    /// A folder that goes with the bus.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn connect(&self) -> Connection {
        Connection::connect(&self.address, Descriptors::Refused).expect("a connection")
    }

    #[allow(dead_code, reason = "for the tests of uwui-one-instance")]
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// How a portal answers `ReadAll`.
#[derive(Clone, Copy, PartialEq)]
pub enum Answers {
    /// With its settings, whatever namespaces were asked.
    Settings,
    /// With an error, as a portal without this interface.
    Error,
    /// With something else than what it should.
    Nonsense,
    /// Not at all.
    Never,
}

/// A desktop's settings portal.
pub struct Portal {
    pub connection: Connection,
    pub answers: Answers,
    settings: HashMap<String, HashMap<String, Variant>>,
    /// The calls of `ReadAll` that came.
    pub calls: Vec<Message>,
}

impl Portal {
    /// One on `bus`, which takes the portal's name from whoever holds it.
    pub fn start(bus: &Bus) -> Portal {
        let mut portal = Portal::nameless(bus);
        // Lets another replace it, and replaces the one that is there.
        let request = Body::new((PORTAL, 0x1_u32 | 0x2)).expect("a body");
        portal
            .connection
            .send(&Message::method_call(
                BUS_NAME,
                BUS_PATH,
                BUS_INTERFACE,
                "RequestName",
                request,
            ))
            .expect("sent");
        portal.connection.flush().expect("a write");
        portal
    }

    /// One that holds no name: a program that passes itself off as the portal.
    pub fn nameless(bus: &Bus) -> Portal {
        Portal {
            connection: bus.connect(),
            answers: Answers::Settings,
            settings: HashMap::new(),
            calls: Vec::new(),
        }
    }

    /// Gives a setting before anyone asks.
    pub fn with(mut self, namespace: &str, key: &str, value: Variant) -> Portal {
        self.put(namespace, key, value);
        self
    }

    fn put(&mut self, namespace: &str, key: &str, value: Variant) {
        self.settings
            .entry(namespace.to_owned())
            .or_default()
            .insert(key.to_owned(), value);
    }

    /// Changes a setting, and tells it.
    pub fn change(&mut self, namespace: &str, key: &str, value: Variant) {
        self.put(namespace, key, value.clone());
        let body = Body::new((namespace, key, value)).expect("a body");
        self.connection
            .send(&Message::signal(PATH, INTERFACE, "SettingChanged", body))
            .expect("sent");
        self.connection.flush().expect("a write");
    }

    /// Answers what came, without waiting.
    pub fn serve(&mut self) {
        for message in self.connection.read().expect("a read") {
            if message.kind == Kind::MethodCall && message.member.as_deref() == Some("ReadAll") {
                self.answer(&message);
                self.calls.push(message);
            }
        }
        self.connection.flush().expect("a write");
    }

    fn answer(&mut self, call: &Message) {
        let answer = match self.answers {
            Answers::Settings => {
                let body = Body::new((self.settings.clone(),)).expect("a body");
                Message::method_return(call, body)
            }
            Answers::Error => Message::error(
                call,
                "org.freedesktop.DBus.Error.UnknownInterface",
                "no such interface",
            ),
            Answers::Nonsense => {
                Message::method_return(call, Body::new(("nonsense",)).expect("a body"))
            }
            Answers::Never => return,
        };
        self.connection.send(&answer).expect("sent");
    }
}
