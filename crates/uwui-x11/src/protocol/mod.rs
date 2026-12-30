//! X11's messages, a type each, by the description that says them.
//!
//! Written by `crates/uwui-x11-generator`: change the generator, never this file.
use crate::wire;

pub mod bigreq;
pub mod composite;
pub mod res;
pub mod sync;
pub mod xc_misc;
pub mod xfixes;
pub mod xproto;

/// The extensions that this crate has messages of.
pub const EXTENSIONS: &[&wire::Extension] = &[
    &composite::EXTENSION,
    &res::EXTENSION,
    &sync::EXTENSION,
    &bigreq::EXTENSION,
    &xc_misc::EXTENSION,
    &xfixes::EXTENSION,
];
/// What a server tells without being asked, or passes on from another client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// The event [`KeymapNotify`](xproto::KeymapNotify).
    KeymapNotify(xproto::KeymapNotify),
    /// The event [`CreateNotify`](xproto::CreateNotify).
    CreateNotify(xproto::CreateNotify),
    /// The event [`DestroyNotify`](xproto::DestroyNotify).
    DestroyNotify(xproto::DestroyNotify),
    /// The event [`UnmapNotify`](xproto::UnmapNotify).
    UnmapNotify(xproto::UnmapNotify),
    /// The event [`MapNotify`](xproto::MapNotify).
    MapNotify(xproto::MapNotify),
    /// The event [`MapRequest`](xproto::MapRequest).
    MapRequest(xproto::MapRequest),
    /// The event [`ReparentNotify`](xproto::ReparentNotify).
    ReparentNotify(xproto::ReparentNotify),
    /// The event [`ConfigureNotify`](xproto::ConfigureNotify).
    ConfigureNotify(xproto::ConfigureNotify),
    /// The event [`ConfigureRequest`](xproto::ConfigureRequest).
    ConfigureRequest(xproto::ConfigureRequest),
    /// The event [`CirculateNotify`](xproto::CirculateNotify).
    CirculateNotify(xproto::CirculateNotify),
    /// The event [`CirculateRequest`](xproto::CirculateRequest).
    CirculateRequest(xproto::CirculateRequest),
    /// The event [`PropertyNotify`](xproto::PropertyNotify).
    PropertyNotify(xproto::PropertyNotify),
    /// The event [`SelectionClear`](xproto::SelectionClear).
    SelectionClear(xproto::SelectionClear),
    /// The event [`SelectionRequest`](xproto::SelectionRequest).
    SelectionRequest(xproto::SelectionRequest),
    /// The event [`SelectionNotify`](xproto::SelectionNotify).
    SelectionNotify(xproto::SelectionNotify),
    /// The event [`ClientMessage`](xproto::ClientMessage).
    ClientMessage(xproto::ClientMessage),
    /// The event [`AlarmNotify`](sync::AlarmNotify).
    SyncAlarmNotify(sync::AlarmNotify),
    /// The event [`SelectionNotify`](xfixes::SelectionNotify).
    XfixesSelectionNotify(xfixes::SelectionNotify),

    /// An event that this crate has no type of, by its number.
    Other(u8),
}
impl Event {
    /// Reads an event from its whole packet, whether the server or another client sent it.
    ///
    /// The highest bit of the packet's first byte says that another client did.
    ///
    /// # Errors
    ///
    /// Where the packet is shorter than 32 bytes, which every event takes.
    pub fn read(packet: &[u8], server: &wire::Server) -> Result<Self, wire::Malformed> {
        if packet.len() < 32 {
            return Err(wire::Malformed);
        }
        let reader = &mut wire::Reader::new(packet);
        let code = packet.first().ok_or(wire::Malformed)? & 0x7f;
        Ok(match code {
            11 => Self::KeymapNotify(wire::Read::read(reader)?),
            16 => Self::CreateNotify(wire::Read::read(reader)?),
            17 => Self::DestroyNotify(wire::Read::read(reader)?),
            18 => Self::UnmapNotify(wire::Read::read(reader)?),
            19 => Self::MapNotify(wire::Read::read(reader)?),
            20 => Self::MapRequest(wire::Read::read(reader)?),
            21 => Self::ReparentNotify(wire::Read::read(reader)?),
            22 => Self::ConfigureNotify(wire::Read::read(reader)?),
            23 => Self::ConfigureRequest(wire::Read::read(reader)?),
            26 => Self::CirculateNotify(wire::Read::read(reader)?),
            27 => Self::CirculateRequest(wire::Read::read(reader)?),
            28 => Self::PropertyNotify(wire::Read::read(reader)?),
            29 => Self::SelectionClear(wire::Read::read(reader)?),
            30 => Self::SelectionRequest(wire::Read::read(reader)?),
            31 => Self::SelectionNotify(wire::Read::read(reader)?),
            33 => Self::ClientMessage(wire::Read::read(reader)?),
            _ if server.event_of(&sync::EXTENSION, code) == Some(1) => {
                Self::SyncAlarmNotify(wire::Read::read(reader)?)
            }
            _ if server.event_of(&xfixes::EXTENSION, code) == Some(0) => {
                Self::XfixesSelectionNotify(wire::Read::read(reader)?)
            }

            _ => Self::Other(code),
        })
    }
}
