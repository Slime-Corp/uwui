#![doc = include_str!("../README.md")]
// A public enumeration may gain cases, and a public structure fields, without breaking a program.
#![warn(clippy::exhaustive_enums, clippy::exhaustive_structs)]

mod activation;
mod answer;
mod identity;
mod image;
#[cfg(target_os = "linux")]
pub mod linux;
mod parent;
mod text;
mod way_back;
#[cfg(windows)]
pub mod windows;

use std::rc::Rc;

pub use activation::ActivationToken;
pub use answer::{Answer, Promise, promise};
pub use identity::{Identity, IdentityError};
pub use image::{Image, ImageError};
pub use parent::{Parent, ParentWindow, WindowName};
pub use text::plain;
pub use way_back::{LeadsBack, WayBack};

/// A program's tie to its system, which the crates beside this one ask: one for the whole program, whose clones are the same.
///
/// It stays on the thread that made it. It never waits, starts no thread and does nothing until it is asked. On Linux, the
/// loop of the program turns it: it watches the socket that `System::watched` gives, and calls `System::read` when that is
/// ready, at the time that `System::due` gives, and as one of its windows closes; then `System::speak` at each turn, once its work
/// is done and it goes on. On Windows, it only calls `System::speak` so, and turns again where `System::due` says at once. uwui's
/// desktop host does all this for an application.
#[derive(Clone, Debug)]
pub struct System(Rc<Inner>);

#[derive(Debug)]
struct Inner {
    identity: Identity,
    absent: bool,
    back: way_back::WaysBack,
    #[cfg(target_os = "linux")]
    session: std::cell::RefCell<linux::Session>,
    #[cfg(windows)]
    speakers: std::cell::RefCell<Vec<std::rc::Weak<dyn windows::Speaker>>>,
}

impl System {
    /// The tie of the program that `identity` names. Nothing is asked of the system yet.
    #[must_use]
    pub fn new(identity: Identity) -> Self {
        Self(Rc::new(Inner {
            #[cfg(target_os = "linux")]
            session: linux::Session::new(&identity, None).into(),
            #[cfg(windows)]
            speakers: std::cell::RefCell::default(),
            absent: false,
            back: way_back::WaysBack::default(),
            identity,
        }))
    }

    /// The tie of a program that has no system, as in its own tests, which must reach nobody's desktop: whatever is asked is
    /// answered at once that the system does not offer it.
    #[must_use]
    pub fn absent(identity: Identity) -> Self {
        Self(Rc::new(Inner {
            #[cfg(target_os = "linux")]
            session: linux::Session::new(&identity, None).into(),
            #[cfg(windows)]
            speakers: std::cell::RefCell::default(),
            absent: true,
            back: way_back::WaysBack::default(),
            identity,
        }))
    }

    /// Whether the program has no system ([`System::absent`]): each of the crates beside this one looks before it asks anything.
    #[must_use]
    pub fn is_absent(&self) -> bool {
        self.0.absent
    }

    /// The program's name.
    #[must_use]
    pub fn identity(&self) -> &Identity {
        &self.0.identity
    }
}
