//! The client against a real `dbus-daemon`, which the development shell has: each test starts its own, on a socket in a
//! folder of its own, never the person's.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::descriptors::{naming, send_with};
use super::names::{valid_bus_names, valid_interfaces, valid_members};
use super::*;
use crate::wire::{self, Field};
use crate::{
    Address, BUS_INTERFACE, BUS_NAME, BUS_PATH, ConnectionError, Descriptor, Kind,
    NO_REPLY_EXPECTED,
};

struct Daemon {
    child: Child,
    folder: PathBuf,
    address: Address,
}

impl Daemon {
    fn start(name: &str) -> Daemon {
        let folder = std::env::temp_dir().join(format!("uwui-dbus-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).expect("a folder");
        let address = Address::unix(folder.join("bus"));
        let configuration = folder.join("bus.conf");
        // The policy of the session.conf that dbus installs.
        let text = format!(
            "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth>\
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
        // The daemon's own address, its number included, reads.
        assert_eq!(line.trim().parse(), Ok(address.clone()));
        Daemon {
            child,
            folder,
            address,
        }
    }

    fn connect(&self, descriptors: Descriptors) -> Connection {
        Connection::connect(&self.address, descriptors).expect("a connection")
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Reads and writes the connections, waiting on their sockets, until `done` gives a value from a message that one of
/// them received, told by its place.
fn exchange<T>(
    connections: &mut [&mut Connection],
    mut done: impl FnMut(usize, Message, &mut Connection) -> Option<T>,
) -> T {
    let until = Instant::now() + PATIENCE;
    loop {
        for connection in connections.iter_mut() {
            connection.flush().expect("a write");
        }
        let mut watched: Vec<_> = connections
            .iter()
            .map(|connection| {
                let writes = connection.wants_write();
                let flags = if writes {
                    PollFlags::IN | PollFlags::OUT
                } else {
                    PollFlags::IN
                };
                PollFd::from_borrowed_fd(connection.as_fd(), flags)
            })
            .collect();
        let soon = Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        };
        poll(&mut watched, Some(&soon)).expect("a poll");
        for (index, connection) in connections.iter_mut().enumerate() {
            for message in connection.read().expect("a read") {
                if let Some(value) = done(index, message, connection) {
                    return value;
                }
            }
        }
        assert!(Instant::now() < until, "the bus did not answer");
    }
}

fn to_bus(member: &str, body: Body) -> Message {
    Message::method_call(BUS_NAME, BUS_PATH, BUS_INTERFACE, member, body)
}

/// Calls the bus itself, and gives its reply.
fn call_bus(connection: &mut Connection, member: &str, body: Body) -> Message {
    let serial = connection.send(&to_bus(member, body)).expect("sent");
    let reply = exchange(&mut [connection], |_, message, _| {
        (message.reply_serial == Some(serial)).then_some(message)
    });
    assert_eq!(reply.kind, Kind::MethodReturn, "{}", reply.error_text());
    assert_eq!(reply.sender.as_deref(), Some(BUS_NAME));
    reply
}

fn name_of(connection: &Connection) -> String {
    connection
        .unique_name()
        .expect("the bus answered")
        .to_owned()
}

/// Two programs on one bus: one owns a name and serves the other's calls, answers one, refuses one, and hears one that
/// waits for nothing; its signal reaches the other, which reads who sent it, whatever the signal claimed.
#[test]
fn two_programs_call_answer_and_signal_through_a_real_bus() {
    let daemon = Daemon::start("exchange");
    let mut server = daemon.connect(Descriptors::Refused);
    let mut client = daemon.connect(Descriptors::Accepted);
    let owned = call_bus(
        &mut server,
        "RequestName",
        Body::new(("org.uwui.Test", 4_u32)).unwrap(),
    );
    assert_eq!(owned.body::<(u32,)>(), Ok((1,)));
    let rule = Body::new(("type='signal',interface='org.uwui.Test'",)).unwrap();
    call_bus(&mut client, "AddMatch", rule);
    let server_name = name_of(&server);
    assert!(server_name.starts_with(':') && server_name != name_of(&client));

    let ask = |member: &str| {
        let body = Body::new(("ping",)).unwrap();
        Message::method_call(
            "org.uwui.Test",
            "/org/uwui/Test",
            "org.uwui.Test",
            member,
            body,
        )
    };
    let echoed = client.send(&ask("Echo")).unwrap();
    let mut quiet = ask("Quiet");
    quiet.flags |= NO_REPLY_EXPECTED;
    client.send(&quiet).unwrap();
    let refused = client.send(&ask("Missing")).unwrap();
    let mut heard = false;
    let mut replies: HashMap<u32, Message> = HashMap::new();
    exchange(
        &mut [&mut server, &mut client],
        |index, message, connection| {
            match (index, message.member.as_deref()) {
                (0, Some("Echo")) => {
                    let (text,) = message.body::<(String,)>().unwrap();
                    let body = Body::new((format!("{text}, pong"),)).unwrap();
                    connection
                        .send(&Message::method_return(&message, body))
                        .unwrap();
                }
                (0, Some("Quiet")) => heard = !message.expects_reply(),
                (0, Some("Missing")) => {
                    connection
                        .send(&Message::error(&message, "a.b.Unknown", "no"))
                        .unwrap();
                }
                (1, _) => drop(
                    message
                        .reply_serial
                        .map(|serial| replies.insert(serial, message)),
                ),
                _ => {}
            }
            (heard && replies.len() == 2).then_some(())
        },
    );
    assert_eq!(
        replies[&echoed].body::<(String,)>().unwrap().0,
        "ping, pong"
    );
    assert_eq!(replies[&echoed].sender.as_ref(), Some(&server_name));
    assert_eq!(replies[&refused].error_text(), "a.b.Unknown: no");

    let mut signal = Message::signal(
        "/org/uwui/Test",
        "org.uwui.Test",
        "Changed",
        Body::new((3_u32,)).unwrap(),
    );
    signal.sender = Some(BUS_NAME.to_owned());
    server.send(&signal).unwrap();
    let came = exchange(&mut [&mut server, &mut client], |index, message, _| {
        (index == 1 && message.kind == Kind::Signal).then_some(message)
    });
    assert_eq!(came.body::<(u32,)>(), Ok((3,)));
    assert_eq!(
        came.sender,
        Some(server_name.clone()),
        "the bus writes who sent it"
    );

    let pid = call_bus(
        &mut client,
        "GetConnectionUnixProcessID",
        Body::new((server_name,)).unwrap(),
    );
    assert_eq!(pid.body::<(u32,)>(), Ok((std::process::id(),)));
}

/// A descriptor goes through a real bus to whoever accepts them, as logind's would; whoever refuses them gets the
/// message without it.
#[test]
fn a_descriptor_comes_through_a_real_bus() {
    let daemon = Daemon::start("descriptor");
    let mut sender = daemon.connect(Descriptors::Accepted);
    let mut taker = daemon.connect(Descriptors::Accepted);
    let mut refuser = daemon.connect(Descriptors::Refused);
    for one in [&mut taker, &mut refuser] {
        let rule = Body::new(("type='signal',interface='org.uwui.Test'",)).unwrap();
        call_bus(one, "AddMatch", rule);
    }
    // The connection sends no descriptor: its socket is written by hand, once it has nothing left to write.
    call_bus(&mut sender, "GetId", Body::empty());
    let (mut read, write) = std::io::pipe().expect("a pipe");
    send_with(&sender, &naming(100, 1), &[write.as_fd()]);
    drop(write);
    send_with(&sender, &signal_bytes(101, 3), &[]);
    let mut came = HashMap::new();
    let mut connections = [&mut taker, &mut refuser];
    exchange(&mut connections, |index, message, _| {
        if message.kind == Kind::Signal {
            came.insert((index, message.member.clone().unwrap()), message);
        }
        let last = |index| came.contains_key(&(index, "Changed".to_owned()));
        (last(0) && last(1)).then_some(())
    });
    let without = &came[&(1, "Given".to_owned())];
    assert!(without.body::<(Descriptor,)>().is_err());
    let given = came
        .remove(&(0, "Given".to_owned()))
        .expect("the descriptor's message");
    assert_eq!(given.sender, Some(name_of(&sender)));
    let (place,) = given.body::<(Descriptor,)>().expect("its body");
    let descriptor = given.into_descriptors().remove(place.index());
    std::fs::File::from(descriptor)
        .write_all(b"through")
        .expect("written");
    let mut text = String::new();
    read.read_to_string(&mut text).expect("read to its end");
    assert_eq!(text, "through");
}

/// The session's bus lets through the reply of a program that was not called: the serial alone does not tell it from
/// the true one, its sender does, which the bus writes. (`dbus-broker` drops it.) What is no reply loses the serial
/// that it names.
#[test]
fn a_forged_reply_is_told_by_its_sender() {
    let daemon = Daemon::start("forged");
    let mut server = daemon.connect(Descriptors::Refused);
    let mut client = daemon.connect(Descriptors::Refused);
    let mut hostile = daemon.connect(Descriptors::Refused);
    for one in [&mut server, &mut client, &mut hostile] {
        call_bus(one, "GetId", Body::empty());
    }
    let to = name_of(&client);
    let call = Message::method_call(&name_of(&server), "/a", "a.b", "Ask", Body::empty());
    let serial = client.send(&call).unwrap();
    client.flush().unwrap();
    // The call is there before the reply that nobody asked for.
    let asked = exchange(&mut [&mut server], |_, message, _| Some(message));
    let mut forged = Message::method_return(&asked, Body::new(("forged",)).unwrap());
    forged.destination = Some(to.clone());
    hostile.send(&forged).unwrap();
    let signal = Message::signal("/a", "a.b", "c", Body::new(("forged",)).unwrap());
    let fields = [
        (wire::PATH, Field::Path("/a")),
        (wire::INTERFACE, Field::Text("a.b")),
        (wire::MEMBER, Field::Text("c")),
        (wire::DESTINATION, Field::Text(&to)),
        (wire::REPLY_SERIAL, Field::Number(serial)),
        (wire::SIGNATURE, Field::Signature("s")),
    ];
    hostile.flush().unwrap();
    assert!(!hostile.wants_write());
    send_with(&hostile, &signal.encode_with(100, &fields).unwrap(), &[]);
    // The bus read both once it answered what came after them on the same connection, which it may have closed.
    let mut last = to_bus("GetId", Body::empty());
    last.serial = 101;
    send_with(&hostile, &last.encode(101).unwrap(), &[]);
    let until = Instant::now() + PATIENCE;
    while let Ok(messages) = hostile.read() {
        if messages
            .iter()
            .any(|message| message.reply_serial == Some(101))
        {
            break;
        }
        assert!(Instant::now() < until, "the bus did not answer");
        std::thread::yield_now();
    }
    server
        .send(&Message::method_return(
            &asked,
            Body::new(("true",)).unwrap(),
        ))
        .unwrap();
    let mut replies = Vec::new();
    exchange(&mut [&mut server, &mut client], |index, message, _| {
        if index == 1 && message.reply_serial == Some(serial) {
            let (text,) = message.body::<(String,)>().unwrap();
            replies.push((text, message.sender.unwrap()));
        }
        (replies.len() == 2).then_some(())
    });
    assert_eq!(
        replies,
        [
            ("forged".to_owned(), name_of(&hostile)),
            ("true".to_owned(), name_of(&server))
        ]
    );
}

/// A bus that goes away fails the connection, and every later call says so.
#[test]
fn a_bus_that_ends_fails_the_connection_for_good() {
    let mut daemon = Daemon::start("ends");
    let mut connection = daemon.connect(Descriptors::Refused);
    call_bus(&mut connection, "GetId", Body::empty());
    daemon.child.kill().unwrap();
    daemon.child.wait().unwrap();
    let failure = failure(&mut connection);
    assert!(matches!(failure, ConnectionError::Closed), "{failure}");
    assert!(connection.failure().is_some());
    assert!(connection.send(&to_bus("GetId", Body::empty())).is_err());
    assert!(connection.flush().is_err() && connection.read().is_err());
    let gone = Connection::connect(&daemon.address, Descriptors::Refused).unwrap_err();
    assert!(matches!(gone, ConnectionError::Io(_)), "{gone}");
}

/// A real bus takes every name at the edge of the rules, in each field that carries one: it disconnects whoever sends
/// one that it refuses, and the calls sent after them would never be answered.
#[test]
fn a_real_bus_takes_every_name_at_the_edge_of_the_rules() {
    let daemon = Daemon::start("edges");
    let mut server = daemon.connect(Descriptors::Refused);
    let mut client = daemon.connect(Descriptors::Refused);
    call_bus(&mut server, "GetId", Body::empty());
    call_bus(&mut client, "GetId", Body::empty());
    let to = name_of(&server);
    let mut send =
        |destination: &str, path: &str, interface: &str, member: &str, sender: Option<&String>| {
            let mut call =
                Message::method_call(destination, path, interface, member, Body::empty());
            call.flags |= NO_REPLY_EXPECTED;
            call.sender = sender.cloned();
            client.send(&call).expect("sent");
        };
    for name in valid_bus_names() {
        send(&name, "/a", "a.b", "c", None);
        send(&to, "/a", "a.b", "c", Some(&name));
    }
    for name in valid_interfaces() {
        send(&to, "/a", &name, "c", None);
    }
    for name in valid_members() {
        send(&to, "/a", "a.b", &name, None);
    }
    for path in ["/", "/a_9/B", &"/ab".repeat(400)] {
        send(&to, path, "a.b", "c", None);
    }
    let asked: Vec<u32> = valid_interfaces()
        .iter()
        .map(|name| {
            let body = Body::new((name.as_str(),)).unwrap();
            client
                .send(&Message::method_call(&to, "/a", "a.b", "Fail", body))
                .expect("sent")
        })
        .collect();
    let mut answered: HashMap<u32, Message> = HashMap::new();
    exchange(
        &mut [&mut server, &mut client],
        |index, message, connection| {
            if index == 0 && message.member.as_deref() == Some("Fail") {
                let (name,) = message.body::<(String,)>().unwrap();
                connection
                    .send(&Message::error(&message, &name, "as asked"))
                    .expect("sent");
            }
            if index == 1
                && let Some(serial) = message.reply_serial
            {
                answered.insert(serial, message);
            }
            asked
                .iter()
                .all(|serial| answered.contains_key(serial))
                .then_some(())
        },
    );
    for (serial, name) in asked.iter().zip(valid_interfaces()) {
        assert_eq!(answered[serial].error_name, Some(name));
    }
}
