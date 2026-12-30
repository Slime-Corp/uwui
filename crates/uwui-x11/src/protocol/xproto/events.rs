//! X11's core protocol, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `xproto.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use super::types::*;
use crate::wire;

/// `CirculateNotify`, event 26 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CirculateNotify {
    pub event: Window,
    pub window: Window,
    pub place: Place,
}
impl CirculateNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(26);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        to.extend_from_slice(&[0; 4]);
        wire::Write::write(&wire::fit::<_, u8>(self.place.0, "place")?, to)?;
        to.extend_from_slice(&[0; 3]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for CirculateNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        reader.take(4)?;
        let place = Place(<u8 as wire::Read>::read(reader)?.into());
        reader.take(3)?;
        Ok(Self {
            event,
            window,
            place,
        })
    }
}

/// `CirculateRequest`, event 27 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CirculateRequest {
    pub event: Window,
    pub window: Window,
    pub place: Place,
}
impl CirculateRequest {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(27);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        to.extend_from_slice(&[0; 4]);
        wire::Write::write(&wire::fit::<_, u8>(self.place.0, "place")?, to)?;
        to.extend_from_slice(&[0; 3]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for CirculateRequest {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        reader.take(4)?;
        let place = Place(<u8 as wire::Read>::read(reader)?.into());
        reader.take(3)?;
        Ok(Self {
            event,
            window,
            place,
        })
    }
}

/// `ClientMessage`, event 33 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientMessage {
    pub format: u8,
    pub window: Window,
    pub type_: Atom,
    pub data: ClientMessageData,
}
impl ClientMessage {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(33);
        wire::Write::write(&self.format, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.type_, to)?;
        wire::Write::write(&self.data, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for ClientMessage {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let format: u8 = wire::Read::read(reader)?;
        reader.take(2)?;
        let window: Window = wire::Read::read(reader)?;
        let type_: Atom = wire::Read::read(reader)?;
        let data: ClientMessageData = wire::Read::read(reader)?;
        Ok(Self {
            format,
            window,
            type_,
            data,
        })
    }
}

/// `ConfigureNotify`, event 22 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigureNotify {
    pub event: Window,
    pub window: Window,
    pub above_sibling: Window,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub border_width: u16,
    pub override_redirect: bool,
}
impl ConfigureNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(22);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.above_sibling, to)?;
        wire::Write::write(&self.x, to)?;
        wire::Write::write(&self.y, to)?;
        wire::Write::write(&self.width, to)?;
        wire::Write::write(&self.height, to)?;
        wire::Write::write(&self.border_width, to)?;
        wire::Write::write(&self.override_redirect, to)?;
        to.extend_from_slice(&[0; 1]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for ConfigureNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        let above_sibling: Window = wire::Read::read(reader)?;
        let x: i16 = wire::Read::read(reader)?;
        let y: i16 = wire::Read::read(reader)?;
        let width: u16 = wire::Read::read(reader)?;
        let height: u16 = wire::Read::read(reader)?;
        let border_width: u16 = wire::Read::read(reader)?;
        let override_redirect: bool = wire::Read::read(reader)?;
        reader.take(1)?;
        Ok(Self {
            event,
            window,
            above_sibling,
            x,
            y,
            width,
            height,
            border_width,
            override_redirect,
        })
    }
}

/// `ConfigureRequest`, event 23 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigureRequest {
    pub stack_mode: StackMode,
    pub parent: Window,
    pub window: Window,
    pub sibling: Window,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub border_width: u16,
    pub value_mask: ConfigWindow,
}
impl ConfigureRequest {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(23);
        wire::Write::write(&wire::fit::<_, u8>(self.stack_mode.0, "stack_mode")?, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.parent, to)?;
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.sibling, to)?;
        wire::Write::write(&self.x, to)?;
        wire::Write::write(&self.y, to)?;
        wire::Write::write(&self.width, to)?;
        wire::Write::write(&self.height, to)?;
        wire::Write::write(&self.border_width, to)?;
        wire::Write::write(&wire::fit::<_, u16>(self.value_mask.0, "value_mask")?, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for ConfigureRequest {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let stack_mode = StackMode(<u8 as wire::Read>::read(reader)?.into());
        reader.take(2)?;
        let parent: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        let sibling: Window = wire::Read::read(reader)?;
        let x: i16 = wire::Read::read(reader)?;
        let y: i16 = wire::Read::read(reader)?;
        let width: u16 = wire::Read::read(reader)?;
        let height: u16 = wire::Read::read(reader)?;
        let border_width: u16 = wire::Read::read(reader)?;
        let value_mask = ConfigWindow(<u16 as wire::Read>::read(reader)?.into());
        Ok(Self {
            stack_mode,
            parent,
            window,
            sibling,
            x,
            y,
            width,
            height,
            border_width,
            value_mask,
        })
    }
}

/// `CreateNotify`, event 16 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreateNotify {
    pub parent: Window,
    pub window: Window,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub border_width: u16,
    pub override_redirect: bool,
}
impl CreateNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(16);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.parent, to)?;
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.x, to)?;
        wire::Write::write(&self.y, to)?;
        wire::Write::write(&self.width, to)?;
        wire::Write::write(&self.height, to)?;
        wire::Write::write(&self.border_width, to)?;
        wire::Write::write(&self.override_redirect, to)?;
        to.extend_from_slice(&[0; 1]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for CreateNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let parent: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        let x: i16 = wire::Read::read(reader)?;
        let y: i16 = wire::Read::read(reader)?;
        let width: u16 = wire::Read::read(reader)?;
        let height: u16 = wire::Read::read(reader)?;
        let border_width: u16 = wire::Read::read(reader)?;
        let override_redirect: bool = wire::Read::read(reader)?;
        reader.take(1)?;
        Ok(Self {
            parent,
            window,
            x,
            y,
            width,
            height,
            border_width,
            override_redirect,
        })
    }
}

/// `DestroyNotify`, event 17 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestroyNotify {
    pub event: Window,
    pub window: Window,
}
impl DestroyNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(17);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for DestroyNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        Ok(Self { event, window })
    }
}

/// `KeymapNotify`, event 11 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeymapNotify {
    pub keys: [u8; 31],
}
impl KeymapNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(11);
        wire::Write::write(&self.keys[..], to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for KeymapNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let keys: [u8; 31] = wire::Read::read(reader)?;
        Ok(Self { keys })
    }
}

/// `MapNotify`, event 19 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapNotify {
    pub event: Window,
    pub window: Window,
    pub override_redirect: bool,
}
impl MapNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(19);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.override_redirect, to)?;
        to.extend_from_slice(&[0; 3]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for MapNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        let override_redirect: bool = wire::Read::read(reader)?;
        reader.take(3)?;
        Ok(Self {
            event,
            window,
            override_redirect,
        })
    }
}

/// `MapRequest`, event 20 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapRequest {
    pub parent: Window,
    pub window: Window,
}
impl MapRequest {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(20);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.parent, to)?;
        wire::Write::write(&self.window, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for MapRequest {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let parent: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        Ok(Self { parent, window })
    }
}

/// `PropertyNotify`, event 28 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyNotify {
    pub window: Window,
    pub atom: Atom,
    pub time: Timestamp,
    pub state: Property,
}
impl PropertyNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(28);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.atom, to)?;
        wire::Write::write(&self.time, to)?;
        wire::Write::write(&wire::fit::<_, u8>(self.state.0, "state")?, to)?;
        to.extend_from_slice(&[0; 3]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for PropertyNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let window: Window = wire::Read::read(reader)?;
        let atom: Atom = wire::Read::read(reader)?;
        let time: Timestamp = wire::Read::read(reader)?;
        let state = Property(<u8 as wire::Read>::read(reader)?.into());
        reader.take(3)?;
        Ok(Self {
            window,
            atom,
            time,
            state,
        })
    }
}

/// `ReparentNotify`, event 21 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReparentNotify {
    pub event: Window,
    pub window: Window,
    pub parent: Window,
    pub x: i16,
    pub y: i16,
    pub override_redirect: bool,
}
impl ReparentNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(21);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.parent, to)?;
        wire::Write::write(&self.x, to)?;
        wire::Write::write(&self.y, to)?;
        wire::Write::write(&self.override_redirect, to)?;
        to.extend_from_slice(&[0; 3]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for ReparentNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        let parent: Window = wire::Read::read(reader)?;
        let x: i16 = wire::Read::read(reader)?;
        let y: i16 = wire::Read::read(reader)?;
        let override_redirect: bool = wire::Read::read(reader)?;
        reader.take(3)?;
        Ok(Self {
            event,
            window,
            parent,
            x,
            y,
            override_redirect,
        })
    }
}

/// `SelectionClear`, event 29 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionClear {
    pub time: Timestamp,
    pub owner: Window,
    pub selection: Atom,
}
impl SelectionClear {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(29);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.time, to)?;
        wire::Write::write(&self.owner, to)?;
        wire::Write::write(&self.selection, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for SelectionClear {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let time: Timestamp = wire::Read::read(reader)?;
        let owner: Window = wire::Read::read(reader)?;
        let selection: Atom = wire::Read::read(reader)?;
        Ok(Self {
            time,
            owner,
            selection,
        })
    }
}

/// `SelectionNotify`, event 31 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionNotify {
    pub time: Timestamp,
    pub requestor: Window,
    pub selection: Atom,
    pub target: Atom,
    pub property: Atom,
}
impl SelectionNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(31);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.time, to)?;
        wire::Write::write(&self.requestor, to)?;
        wire::Write::write(&self.selection, to)?;
        wire::Write::write(&self.target, to)?;
        wire::Write::write(&self.property, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for SelectionNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let time: Timestamp = wire::Read::read(reader)?;
        let requestor: Window = wire::Read::read(reader)?;
        let selection: Atom = wire::Read::read(reader)?;
        let target: Atom = wire::Read::read(reader)?;
        let property: Atom = wire::Read::read(reader)?;
        Ok(Self {
            time,
            requestor,
            selection,
            target,
            property,
        })
    }
}

/// `SelectionRequest`, event 30 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionRequest {
    pub time: Timestamp,
    pub owner: Window,
    pub requestor: Window,
    pub selection: Atom,
    pub target: Atom,
    pub property: Atom,
}
impl SelectionRequest {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(30);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.time, to)?;
        wire::Write::write(&self.owner, to)?;
        wire::Write::write(&self.requestor, to)?;
        wire::Write::write(&self.selection, to)?;
        wire::Write::write(&self.target, to)?;
        wire::Write::write(&self.property, to)?;
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for SelectionRequest {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let time: Timestamp = wire::Read::read(reader)?;
        let owner: Window = wire::Read::read(reader)?;
        let requestor: Window = wire::Read::read(reader)?;
        let selection: Atom = wire::Read::read(reader)?;
        let target: Atom = wire::Read::read(reader)?;
        let property: Atom = wire::Read::read(reader)?;
        Ok(Self {
            time,
            owner,
            requestor,
            selection,
            target,
            property,
        })
    }
}

/// `UnmapNotify`, event 18 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnmapNotify {
    pub event: Window,
    pub window: Window,
    pub from_configure: bool,
}
impl UnmapNotify {
    /// The event as a client sends it, for a [`SendEvent`](super::SendEvent).
    ///
    /// # Errors
    ///
    /// Where a value does not fit it.
    pub fn packet(&self) -> Result<[u8; 32], wire::Unwritable> {
        let to = &mut Vec::with_capacity(32);
        to.push(18);
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.event, to)?;
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.from_configure, to)?;
        to.extend_from_slice(&[0; 3]);
        to.resize(to.len().max(32), 0);
        to.as_slice()
            .try_into()
            .map_err(|_| wire::Unwritable::Unfit("event"))
    }
}
impl wire::Read<'_> for UnmapNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(4)?;
        let event: Window = wire::Read::read(reader)?;
        let window: Window = wire::Read::read(reader)?;
        let from_configure: bool = wire::Read::read(reader)?;
        reader.take(3)?;
        Ok(Self {
            event,
            window,
            from_configure,
        })
    }
}
