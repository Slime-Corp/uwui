use std::path::Path;

use crate::address::Socket;
use crate::{Address, AddressError};

#[test]
fn a_path_is_escaped_in_its_address_and_comes_back() {
    for (path, written) in [
        ("/run/user/1000/bus", "unix:path=/run/user/1000/bus"),
        ("/a b,c;d=é%", "unix:path=/a%20b%2cc%3bd%3d%c3%a9%25"),
    ] {
        let address = Address::unix(path);
        assert_eq!(address.to_string(), written);
        assert_eq!(written.parse(), Ok(address));
    }
}

#[test]
fn a_list_is_read_in_order_without_what_this_client_cannot_reach() {
    let address: Address =
        "tcp:host=localhost,port=1;unix:guid=0a,path=/a%20b;unixexec:path=/bin/a;\
                            unix:abstract=/tmp/dbus-x,guid=0b;unix:tmpdir=/tmp;"
            .parse()
            .expect("an address");
    let path = Socket::Path(Path::new("/a b").to_owned());
    assert_eq!(
        address.sockets,
        [path, Socket::Abstract(b"/tmp/dbus-x".to_vec())]
    );
    assert_eq!(
        address.to_string(),
        "unix:path=/a%20b;unix:abstract=/tmp/dbus-x"
    );
}

#[test]
fn what_is_no_address_is_refused() {
    for malformed in [
        "unix",
        "/run/bus",
        "unix:path",
        "unix:path=",
        "unix:path=/a%2",
        "unix:path=/a%zz",
        "unix:path=/a,abstract=b",
    ] {
        assert!(
            matches!(
                malformed.parse::<Address>(),
                Err(AddressError::Malformed { .. })
            ),
            "{malformed:?}"
        );
    }
    for unsupported in [
        "",
        ";",
        "tcp:host=localhost",
        "autolaunch:",
        "unix:tmpdir=/tmp",
    ] {
        assert_eq!(
            unsupported.parse::<Address>(),
            Err(AddressError::Unsupported(unsupported.to_owned()))
        );
    }
}

/// Run again as a process of its own, since the environment belongs to the whole process.
#[test]
fn the_environment_names_the_buses() {
    const ASKED: &str = "UWUI_DBUS_TEST_ENVIRONMENT";
    if std::env::var_os(ASKED).is_some() {
        println!("session={:?}", Address::session().map(|a| a.to_string()));
        println!("system={:?}", Address::system().map(|a| a.to_string()));
        return;
    }
    let told = |variables: &[(&str, &str)]| {
        let output = std::process::Command::new(std::env::current_exe().expect("this program"))
            .args([
                "--exact",
                "--nocapture",
                "tests::addresses::the_environment_names_the_buses",
            ])
            .env_clear()
            .env(ASKED, "1")
            .envs(variables.iter().copied())
            .output()
            .expect("it runs");
        String::from_utf8(output.stdout).expect("text")
    };
    let nothing = told(&[]);
    assert!(nothing.contains("session=Err(Missing)"), "{nothing}");
    assert!(
        nothing.contains(r#"system=Ok("unix:path=/var/run/dbus/system_bus_socket")"#),
        "{nothing}"
    );
    let folder = told(&[
        ("XDG_RUNTIME_DIR", "/run/user/7"),
        ("DBUS_SESSION_BUS_ADDRESS", ""),
    ]);
    assert!(
        folder.contains(r#"session=Ok("unix:path=/run/user/7/bus")"#),
        "{folder}"
    );
    let named = told(&[
        ("XDG_RUNTIME_DIR", "/run/user/7"),
        ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/a"),
        ("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/b"),
    ]);
    assert!(named.contains(r#"session=Ok("unix:path=/a")"#), "{named}");
    assert!(named.contains(r#"system=Ok("unix:path=/b")"#), "{named}");
}
