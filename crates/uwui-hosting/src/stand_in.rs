//! A stand-in for each side of the contract, on a GPU that is simulated: neither draws anything.
//!
//! - [`StandInGuest`] answers as uwui does, and fails as a case tells it to.
//! - [`StandInHost`] does what a compositor owes a guest, on screens and on a queue that only count time.
//!
//! What they stand on is the stand-ins' own: the handles that cross name nothing, and a real side must
//! never give them to Vulkan. [`StandInGuest`] refuses every device but [`DEVICE`].

mod clock;
mod gpu;
mod guest;
mod host;
mod pace;
mod runner;

pub use gpu::{DEVICE, StandInDoor};
pub use guest::StandInGuest;
pub use host::StandInHost;
