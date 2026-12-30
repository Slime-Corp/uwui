//! Where a bus listens
//! ([Server Addresses](https://dbus.freedesktop.org/doc/dbus-specification.html#addresses)).

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Where the system's bus listens when `DBUS_SYSTEM_BUS_ADDRESS` does not say, as the specification
/// has it.
const SYSTEM_BUS: &str = "/var/run/dbus/system_bus_socket";

/// Where a bus listens: one Unix socket, or several to try in turn.
///
/// It is read from the text that the environment or a bus gives, `unix:path=/run/user/1000/bus`, by
/// [`str::parse`], and written back by [`ToString`]. What this client cannot reach, TCP or a bus to start, is
/// left out of a list, and refused alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// One at least.
    pub(crate) sockets: Vec<Socket>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Socket {
    Path(PathBuf),
    /// Linux's abstract sockets, whose names are not in the file system.
    Abstract(Vec<u8>),
}

/// Why no address of a bus was read.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AddressError {
    /// The environment names no bus.
    #[error(
        "the environment names no session bus: neither DBUS_SESSION_BUS_ADDRESS nor an absolute XDG_RUNTIME_DIR"
    )]
    Missing,
    /// It is not written as the specification says.
    #[error("{address:?} is not the address of a bus: {why}")]
    Malformed {
        /// The address, as it was given.
        address: String,
        /// What is wrong with it.
        why: &'static str,
    },
    /// It names no Unix socket, the one transport of this client.
    #[error("{0:?} names no Unix socket")]
    Unsupported(String),
}

impl Address {
    /// The bus of the person's session: what `DBUS_SESSION_BUS_ADDRESS` names, else the socket `bus` in
    /// `XDG_RUNTIME_DIR`.
    ///
    /// # Errors
    ///
    /// When the variable does not read, or when neither is set.
    pub fn session() -> Result<Address, AddressError> {
        match variable("DBUS_SESSION_BUS_ADDRESS") {
            Some(address) => read_variable(&address),
            None => Ok(Address::unix(runtime_bus().ok_or(AddressError::Missing)?)),
        }
    }

    /// The system's bus: what `DBUS_SYSTEM_BUS_ADDRESS` names, else `/var/run/dbus/system_bus_socket`.
    ///
    /// # Errors
    ///
    /// When the variable does not read.
    pub fn system() -> Result<Address, AddressError> {
        match variable("DBUS_SYSTEM_BUS_ADDRESS") {
            Some(address) => read_variable(&address),
            None => Ok(Address::unix(SYSTEM_BUS)),
        }
    }

    /// The bus that listens on the socket at `path`.
    pub fn unix(path: impl Into<PathBuf>) -> Address {
        Address {
            sockets: vec![Socket::Path(path.into())],
        }
    }
}

/// A variable of the environment, none when it is empty.
fn variable(name: &str) -> Option<OsString> {
    env::var_os(name).filter(|value| !value.is_empty())
}

fn read_variable(address: &OsString) -> Result<Address, AddressError> {
    match address.to_str() {
        Some(address) => address.parse(),
        None => Err(AddressError::Malformed {
            address: address.to_string_lossy().into_owned(),
            why: "it is not UTF-8",
        }),
    }
}

/// The socket of the session's bus in the user's runtime folder.
fn runtime_bus() -> Option<PathBuf> {
    let folder = PathBuf::from(variable("XDG_RUNTIME_DIR")?);
    folder.is_absolute().then(|| folder.join("bus"))
}

impl std::str::FromStr for Address {
    type Err = AddressError;

    fn from_str(address: &str) -> Result<Address, AddressError> {
        let malformed = |why| AddressError::Malformed {
            address: address.to_owned(),
            why,
        };
        let mut sockets = Vec::new();
        // An address may end with `;`.
        for one in address.split(';').filter(|one| !one.is_empty()) {
            let (transport, keys) = one
                .split_once(':')
                .ok_or_else(|| malformed("it names no transport"))?;
            let mut socket = None;
            for pair in keys.split(',').filter(|pair| !pair.is_empty()) {
                let (key, value) = pair
                    .split_once('=')
                    .ok_or_else(|| malformed("a key has no value"))?;
                let value = unescaped(value).map_err(malformed)?;
                let named = match key {
                    _ if transport != "unix" => continue,
                    "path" if value.is_empty() => return Err(malformed("its path is empty")),
                    "path" => Socket::Path(PathBuf::from(OsString::from_vec(value))),
                    "abstract" => Socket::Abstract(value),
                    "runtime" if value == b"yes" => match runtime_bus() {
                        Some(path) => Socket::Path(path),
                        None => continue,
                    },
                    // `guid`, the bus's own number, and where a bus alone listens, `dir` and `tmpdir`.
                    _ => continue,
                };
                if socket.replace(named).is_some() {
                    return Err(malformed("it names two sockets at once"));
                }
            }
            sockets.extend(socket);
        }
        if sockets.is_empty() {
            return Err(AddressError::Unsupported(address.to_owned()));
        }
        Ok(Address { sockets })
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, socket) in self.sockets.iter().enumerate() {
            if index > 0 {
                f.write_str(";")?;
            }
            let (key, value) = match socket {
                Socket::Path(path) => ("path", Path::as_os_str(path).as_bytes()),
                Socket::Abstract(name) => ("abstract", name.as_slice()),
            };
            write!(f, "unix:{key}=")?;
            for &byte in value {
                if is_plain(byte) {
                    write!(f, "{}", char::from(byte))?;
                } else {
                    write!(f, "%{byte:02x}")?;
                }
            }
        }
        Ok(())
    }
}

/// Whether an address writes `byte` as it is; `%` and two hexadecimal digits write any other.
fn is_plain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-_/.\\*".contains(&byte)
}

/// The bytes that `value` writes. A byte that should have been escaped is taken as it is, as other clients
/// take it.
fn unescaped(value: &str) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::with_capacity(value.len());
    let mut rest = value.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let mut digit = || {
            rest.next()
                .and_then(|digit| char::from(digit).to_digit(16))
                .and_then(|digit| u8::try_from(digit).ok())
                .ok_or("a '%' without its two hexadecimal digits")
        };
        bytes.push(digit()? << 4 | digit()?);
    }
    Ok(bytes)
}
