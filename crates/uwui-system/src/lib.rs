#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

mod identity;
#[cfg(target_os = "linux")]
pub mod linux;

use std::rc::Rc;

pub use identity::{Identity, IdentityError};

/// A program's tie to its system, which the crates beside this one ask: one for the whole program, whose clones are the same.
///
/// It stays on the thread that made it. It never waits, starts no thread and does nothing until it is asked. On Linux, the
/// loop of the program turns it: it watches the socket that `System::watched` gives, and calls `System::read` when that is
/// ready, and at the time that `System::due` gives. uwui's desktop host is to do so for an application.
#[derive(Clone, Debug)]
pub struct System(Rc<Inner>);

#[derive(Debug)]
struct Inner {
    identity: Identity,
    #[cfg(target_os = "linux")]
    session: std::cell::RefCell<linux::Session>,
}

impl System {
    /// The tie of the program that `identity` names. Nothing is asked of the system yet.
    #[must_use]
    pub fn new(identity: Identity) -> Self {
        Self(Rc::new(Inner {
            #[cfg(target_os = "linux")]
            session: linux::Session::new(&identity, None).into(),
            identity,
        }))
    }

    /// The program's name.
    #[must_use]
    pub fn identity(&self) -> &Identity {
        &self.0.identity
    }
}
