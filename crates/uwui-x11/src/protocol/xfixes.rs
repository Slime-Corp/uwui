//! X11's extension XFIXES, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `xfixes.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The extension, as servers know it.
pub const EXTENSION: wire::Extension = wire::Extension {
    name: "XFIXES",
    version: (6, 0),
    place: 5,
};
/// The errors, by their numbers from the first of this module.
pub mod error {
    pub const BAD_REGION: u8 = 0;
}
/// The meanings of a number, `ClientDisconnectFlags`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClientDisconnectFlags(pub u32);
impl ClientDisconnectFlags {
    pub const DEFAULT: Self = Self(0);
    pub const TERMINATE: Self = Self(1 << 0);
}
wire::bits!(ClientDisconnectFlags);

/// `QueryVersion`, request 0 of XFIXES.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryVersion {
    pub client_major_version: u32,
    pub client_minor_version: u32,
}
impl wire::Request for QueryVersion {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 0;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.client_major_version, to)?;
        wire::Write::write(&self.client_minor_version, to)?;
        Ok(())
    }
}

impl wire::Question for QueryVersion {
    type Lasting = QueryVersion;
    type Reply<'b> = QueryVersionReply;
}
/// The answer to a [`QueryVersion`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryVersionReply {
    pub major_version: u32,
    pub minor_version: u32,
}
impl wire::Read<'_> for QueryVersionReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let major_version: u32 = wire::Read::read(reader)?;
        let minor_version: u32 = wire::Read::read(reader)?;
        reader.take(16)?;
        Ok(Self {
            major_version,
            minor_version,
        })
    }
}

/// `SelectSelectionInput`, request 2 of XFIXES.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectSelectionInput {
    pub window: super::xproto::Window,
    pub selection: super::xproto::Atom,
    pub event_mask: SelectionEventMask,
}
impl wire::Request for SelectSelectionInput {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 2;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.selection, to)?;
        wire::Write::write(&self.event_mask.0, to)?;
        Ok(())
    }
}
impl wire::Order for SelectSelectionInput {}

/// The meanings of a number, `SelectionEvent`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SelectionEvent(pub u32);
impl SelectionEvent {
    pub const SET_SELECTION_OWNER: Self = Self(0);
    pub const SELECTION_WINDOW_DESTROY: Self = Self(1);
    pub const SELECTION_CLIENT_CLOSE: Self = Self(2);
}

/// The meanings of a number, `SelectionEventMask`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SelectionEventMask(pub u32);
impl SelectionEventMask {
    pub const SET_SELECTION_OWNER: Self = Self(1 << 0);
    pub const SELECTION_WINDOW_DESTROY: Self = Self(1 << 1);
    pub const SELECTION_CLIENT_CLOSE: Self = Self(1 << 2);
}
wire::bits!(SelectionEventMask);

/// `SelectionNotify`, event 0 of XFIXES.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionNotify {
    pub subtype: SelectionEvent,
    pub window: super::xproto::Window,
    pub owner: super::xproto::Window,
    pub selection: super::xproto::Atom,
    pub timestamp: super::xproto::Timestamp,
    pub selection_timestamp: super::xproto::Timestamp,
}
impl wire::Read<'_> for SelectionNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let subtype = SelectionEvent(<u8 as wire::Read>::read(reader)?.into());
        reader.take(2)?;
        let window: super::xproto::Window = wire::Read::read(reader)?;
        let owner: super::xproto::Window = wire::Read::read(reader)?;
        let selection: super::xproto::Atom = wire::Read::read(reader)?;
        let timestamp: super::xproto::Timestamp = wire::Read::read(reader)?;
        let selection_timestamp: super::xproto::Timestamp = wire::Read::read(reader)?;
        reader.take(8)?;
        Ok(Self {
            subtype,
            window,
            owner,
            selection,
            timestamp,
            selection_timestamp,
        })
    }
}

/// `SetClientDisconnectMode`, request 33 of XFIXES.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetClientDisconnectMode {
    pub disconnect_mode: ClientDisconnectFlags,
}
impl wire::Request for SetClientDisconnectMode {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 33;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.disconnect_mode.0, to)?;
        Ok(())
    }
}
impl wire::Order for SetClientDisconnectMode {}
