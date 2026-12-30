//! uwui-x11's connection beside x11rb's: the same exchanges, each library with an Xwayland of its own, give the same
//! ids, answers, events and errors.
//!
//! `WAYLAND_DISPLAY` names the compositor in which the servers start, each in a window, without a window manager:
//! `scripts/check.sh windowed` gives a headless Yuna, never the person's session.

mod manager;
mod opening;
mod selections;
mod server;
mod twins;

use uwui_x11::protocol as ours;
