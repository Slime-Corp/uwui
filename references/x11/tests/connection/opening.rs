//! How each library opens a connection, and its ids.

use uwui_x11::connection::{NoId, NotOpened};
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::errors::ConnectError;
use x11rb::rust_connection::{DefaultStream, RustConnection};

use crate::ours::{EXTENSIONS, xproto};
use crate::server::Server;

#[test]
fn the_server_says_the_same_of_itself() {
    let server = Server::start();
    let (ours, _) = server.ours(b"").unwrap();
    let theirs = server.theirs();
    for extension in EXTENSIONS {
        let numbers = ours.connection.server().extension(extension).unwrap();
        let said = theirs
            .extension_information(extension.name)
            .unwrap()
            .unwrap();
        assert_eq!(
            numbers.major_opcode, said.major_opcode,
            "{}",
            extension.name
        );
        assert_eq!(numbers.first_event, said.first_event);
        assert_eq!(numbers.first_error, said.first_error);
        let version = ours.connection.version(extension).unwrap();
        assert!(version <= extension.version, "{version:?}");
    }
    let longest = ours.connection.server().longest_request();
    assert_eq!(longest, theirs.maximum_request_bytes());
}

#[test]
fn a_server_opens_to_the_cookie_that_it_was_given_alone() {
    let cookie = *b"sixteen bytes...";
    // An entry of an authority file for any display of this machine: a family, an address, a display, a name and the
    // cookie, each after its length but the first.
    let mut authority = 0xffff_u16.to_be_bytes().to_vec();
    for part in [&b""[..], b"", b"MIT-MAGIC-COOKIE-1", &cookie] {
        authority.extend((part.len() as u16).to_be_bytes());
        authority.extend(part);
    }
    let path = std::env::temp_dir().join(format!("uwui-x11-{}.authority", std::process::id()));
    std::fs::write(&path, authority).unwrap();
    let server = Server::launch(&["-auth", path.to_str().unwrap()]);
    let opened = server.ours(&cookie).map(drop);
    let refused = server.ours(b"another of them.").map(drop);
    let their_refused = server.theirs_with(b"another of them.");
    std::fs::remove_file(&path).unwrap();

    assert_eq!(opened, Ok(()));
    let Err(ConnectError::SetupFailed(theirs)) = their_refused else {
        panic!("x11rb was let in");
    };
    assert_eq!(refused, Err(NotOpened::Refused(theirs.reason)));
}

/// Two million of them, then those that the server says are free.
#[test]
fn ids_are_the_same_past_the_last_one() {
    let servers = [(); 2].map(|()| Server::start());
    let (mut ours, _) = servers[0].ours(b"").unwrap();
    let theirs = servers[1].theirs();
    let root = theirs.setup().roots[0].root;
    let mut first = None;
    let mut asked = 0;
    for count in 0..(1 << 21) + 1000 {
        let id = loop {
            match ours.connection.new_id() {
                Ok(id) => break id,
                Err(NoId::Waiting) => {
                    asked += 1;
                    ours.settle(|message| panic!("{message:?}"));
                }
                Err(why) => panic!("{why}"),
            }
        };
        assert_eq!(id, theirs.generate_id().unwrap(), "after {count}");
        if first.is_none() {
            first = Some(id);
            // It is in use from now on: it does not come again.
            let window = xproto::CreateWindow {
                depth: 0,
                wid: id,
                parent: root,
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                border_width: 0,
                class: xproto::WindowClass::INPUT_ONLY,
                visual: 0,
                value_list: Default::default(),
            };
            ours.connection.send(&window).unwrap();
            create(&theirs, id, root);
        } else {
            assert_ne!(Some(id), first);
        }
    }
    assert_eq!(asked, 1);
}

fn create(theirs: &RustConnection<DefaultStream>, id: u32, root: u32) {
    use x11rb::protocol::xproto::{ConnectionExt as _, WindowClass};
    let class = WindowClass::INPUT_ONLY;
    let created = theirs.create_window(0, id, root, 0, 0, 1, 1, 0, class, 0, &Default::default());
    created.unwrap().check().unwrap();
}
