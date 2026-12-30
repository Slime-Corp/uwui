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

/// `ChangeProperty`, request 18 of the core protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeProperty<'b> {
    pub mode: PropMode,
    pub window: Window,
    pub property: Atom,
    pub type_: Atom,
    pub format: u8,
    pub data_len: u32,
    pub data: &'b [u8],
}
impl wire::Request for ChangeProperty<'_> {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 18;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&wire::fit::<_, u8>(self.mode.0, "mode")?, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.property, to)?;
        wire::Write::write(&self.type_, to)?;
        wire::Write::write(&self.format, to)?;
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.data_len, to)?;
        if wire::length::divide(
            wire::length::multiply(Some(u64::from(self.data_len)), Some(u64::from(self.format))),
            Some(8),
        ) != Some(self.data.len() as u64)
        {
            return Err(wire::Unwritable::Unfit("data"));
        }
        to.extend_from_slice(self.data);
        Ok(())
    }
}
impl wire::Order for ChangeProperty<'_> {}

/// `ChangeWindowAttributes`, request 2 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeWindowAttributes {
    pub window: Window,
    pub value_list: ChangeWindowAttributesValues,
}
impl wire::Request for ChangeWindowAttributes {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 2;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(
            &wire::fit::<_, u32>(self.value_list.mask(), "value_mask")?,
            to,
        )?;
        self.value_list.write(to)?;
        Ok(())
    }
}
/// What a [`ChangeWindowAttributes`] sets: what is none is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeWindowAttributesValues {
    pub background_pixmap: Option<Pixmap>,
    pub background_pixel: Option<u32>,
    pub border_pixmap: Option<Pixmap>,
    pub border_pixel: Option<u32>,
    pub bit_gravity: Option<Gravity>,
    pub win_gravity: Option<Gravity>,
    pub backing_store: Option<BackingStore>,
    pub backing_planes: Option<u32>,
    pub backing_pixel: Option<u32>,
    pub override_redirect: Option<bool>,
    pub save_under: Option<bool>,
    pub event_mask: Option<EventMask>,
    pub do_not_propogate_mask: Option<EventMask>,
    pub colormap: Option<Colormap>,
    pub cursor: Option<Cursor>,
}
impl ChangeWindowAttributesValues {
    /// The bits of those that are there.
    fn mask(&self) -> u32 {
        u32::from(self.background_pixmap.is_some())
            | (u32::from(self.background_pixel.is_some()) << 1)
            | (u32::from(self.border_pixmap.is_some()) << 2)
            | (u32::from(self.border_pixel.is_some()) << 3)
            | (u32::from(self.bit_gravity.is_some()) << 4)
            | (u32::from(self.win_gravity.is_some()) << 5)
            | (u32::from(self.backing_store.is_some()) << 6)
            | (u32::from(self.backing_planes.is_some()) << 7)
            | (u32::from(self.backing_pixel.is_some()) << 8)
            | (u32::from(self.override_redirect.is_some()) << 9)
            | (u32::from(self.save_under.is_some()) << 10)
            | (u32::from(self.event_mask.is_some()) << 11)
            | (u32::from(self.do_not_propogate_mask.is_some()) << 12)
            | (u32::from(self.colormap.is_some()) << 13)
            | (u32::from(self.cursor.is_some()) << 14)
    }
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        if let Some(background_pixmap) = self.background_pixmap {
            wire::Write::write(&background_pixmap, to)?;
        }
        if let Some(background_pixel) = self.background_pixel {
            wire::Write::write(&background_pixel, to)?;
        }
        if let Some(border_pixmap) = self.border_pixmap {
            wire::Write::write(&border_pixmap, to)?;
        }
        if let Some(border_pixel) = self.border_pixel {
            wire::Write::write(&border_pixel, to)?;
        }
        if let Some(bit_gravity) = self.bit_gravity {
            wire::Write::write(&bit_gravity.0, to)?;
        }
        if let Some(win_gravity) = self.win_gravity {
            wire::Write::write(&win_gravity.0, to)?;
        }
        if let Some(backing_store) = self.backing_store {
            wire::Write::write(&backing_store.0, to)?;
        }
        if let Some(backing_planes) = self.backing_planes {
            wire::Write::write(&backing_planes, to)?;
        }
        if let Some(backing_pixel) = self.backing_pixel {
            wire::Write::write(&backing_pixel, to)?;
        }
        if let Some(override_redirect) = self.override_redirect {
            wire::Write::write(&u32::from(override_redirect), to)?;
        }
        if let Some(save_under) = self.save_under {
            wire::Write::write(&u32::from(save_under), to)?;
        }
        if let Some(event_mask) = self.event_mask {
            wire::Write::write(&event_mask.0, to)?;
        }
        if let Some(do_not_propogate_mask) = self.do_not_propogate_mask {
            wire::Write::write(&do_not_propogate_mask.0, to)?;
        }
        if let Some(colormap) = self.colormap {
            wire::Write::write(&colormap, to)?;
        }
        if let Some(cursor) = self.cursor {
            wire::Write::write(&cursor, to)?;
        }
        Ok(())
    }
}
impl wire::Order for ChangeWindowAttributes {}

/// `ConfigureWindow`, request 12 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigureWindow {
    pub window: Window,
    pub value_list: ConfigureWindowValues,
}
impl wire::Request for ConfigureWindow {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 12;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(
            &wire::fit::<_, u16>(self.value_list.mask(), "value_mask")?,
            to,
        )?;
        to.extend_from_slice(&[0; 2]);
        self.value_list.write(to)?;
        Ok(())
    }
}
/// What a [`ConfigureWindow`] sets: what is none is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConfigureWindowValues {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub border_width: Option<u32>,
    pub sibling: Option<Window>,
    pub stack_mode: Option<StackMode>,
}
impl ConfigureWindowValues {
    /// The bits of those that are there.
    fn mask(&self) -> u32 {
        u32::from(self.x.is_some())
            | (u32::from(self.y.is_some()) << 1)
            | (u32::from(self.width.is_some()) << 2)
            | (u32::from(self.height.is_some()) << 3)
            | (u32::from(self.border_width.is_some()) << 4)
            | (u32::from(self.sibling.is_some()) << 5)
            | (u32::from(self.stack_mode.is_some()) << 6)
    }
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        if let Some(x) = self.x {
            wire::Write::write(&x, to)?;
        }
        if let Some(y) = self.y {
            wire::Write::write(&y, to)?;
        }
        if let Some(width) = self.width {
            wire::Write::write(&width, to)?;
        }
        if let Some(height) = self.height {
            wire::Write::write(&height, to)?;
        }
        if let Some(border_width) = self.border_width {
            wire::Write::write(&border_width, to)?;
        }
        if let Some(sibling) = self.sibling {
            wire::Write::write(&sibling, to)?;
        }
        if let Some(stack_mode) = self.stack_mode {
            wire::Write::write(&stack_mode.0, to)?;
        }
        Ok(())
    }
}
impl wire::Order for ConfigureWindow {}

/// `ConvertSelection`, request 24 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConvertSelection {
    pub requestor: Window,
    pub selection: Atom,
    pub target: Atom,
    pub property: Atom,
    pub time: Timestamp,
}
impl wire::Request for ConvertSelection {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 24;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.requestor, to)?;
        wire::Write::write(&self.selection, to)?;
        wire::Write::write(&self.target, to)?;
        wire::Write::write(&self.property, to)?;
        wire::Write::write(&self.time, to)?;
        Ok(())
    }
}
impl wire::Order for ConvertSelection {}

/// `CreateWindow`, request 1 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreateWindow {
    pub depth: u8,
    pub wid: Window,
    pub parent: Window,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub border_width: u16,
    pub class: WindowClass,
    pub visual: Visualid,
    pub value_list: CreateWindowValues,
}
impl wire::Request for CreateWindow {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 1;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.depth, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.wid, to)?;
        wire::Write::write(&self.parent, to)?;
        wire::Write::write(&self.x, to)?;
        wire::Write::write(&self.y, to)?;
        wire::Write::write(&self.width, to)?;
        wire::Write::write(&self.height, to)?;
        wire::Write::write(&self.border_width, to)?;
        wire::Write::write(&wire::fit::<_, u16>(self.class.0, "class")?, to)?;
        wire::Write::write(&self.visual, to)?;
        wire::Write::write(
            &wire::fit::<_, u32>(self.value_list.mask(), "value_mask")?,
            to,
        )?;
        self.value_list.write(to)?;
        Ok(())
    }
}
/// What a [`CreateWindow`] sets: what is none is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreateWindowValues {
    pub background_pixmap: Option<Pixmap>,
    pub background_pixel: Option<u32>,
    pub border_pixmap: Option<Pixmap>,
    pub border_pixel: Option<u32>,
    pub bit_gravity: Option<Gravity>,
    pub win_gravity: Option<Gravity>,
    pub backing_store: Option<BackingStore>,
    pub backing_planes: Option<u32>,
    pub backing_pixel: Option<u32>,
    pub override_redirect: Option<bool>,
    pub save_under: Option<bool>,
    pub event_mask: Option<EventMask>,
    pub do_not_propogate_mask: Option<EventMask>,
    pub colormap: Option<Colormap>,
    pub cursor: Option<Cursor>,
}
impl CreateWindowValues {
    /// The bits of those that are there.
    fn mask(&self) -> u32 {
        u32::from(self.background_pixmap.is_some())
            | (u32::from(self.background_pixel.is_some()) << 1)
            | (u32::from(self.border_pixmap.is_some()) << 2)
            | (u32::from(self.border_pixel.is_some()) << 3)
            | (u32::from(self.bit_gravity.is_some()) << 4)
            | (u32::from(self.win_gravity.is_some()) << 5)
            | (u32::from(self.backing_store.is_some()) << 6)
            | (u32::from(self.backing_planes.is_some()) << 7)
            | (u32::from(self.backing_pixel.is_some()) << 8)
            | (u32::from(self.override_redirect.is_some()) << 9)
            | (u32::from(self.save_under.is_some()) << 10)
            | (u32::from(self.event_mask.is_some()) << 11)
            | (u32::from(self.do_not_propogate_mask.is_some()) << 12)
            | (u32::from(self.colormap.is_some()) << 13)
            | (u32::from(self.cursor.is_some()) << 14)
    }
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        if let Some(background_pixmap) = self.background_pixmap {
            wire::Write::write(&background_pixmap, to)?;
        }
        if let Some(background_pixel) = self.background_pixel {
            wire::Write::write(&background_pixel, to)?;
        }
        if let Some(border_pixmap) = self.border_pixmap {
            wire::Write::write(&border_pixmap, to)?;
        }
        if let Some(border_pixel) = self.border_pixel {
            wire::Write::write(&border_pixel, to)?;
        }
        if let Some(bit_gravity) = self.bit_gravity {
            wire::Write::write(&bit_gravity.0, to)?;
        }
        if let Some(win_gravity) = self.win_gravity {
            wire::Write::write(&win_gravity.0, to)?;
        }
        if let Some(backing_store) = self.backing_store {
            wire::Write::write(&backing_store.0, to)?;
        }
        if let Some(backing_planes) = self.backing_planes {
            wire::Write::write(&backing_planes, to)?;
        }
        if let Some(backing_pixel) = self.backing_pixel {
            wire::Write::write(&backing_pixel, to)?;
        }
        if let Some(override_redirect) = self.override_redirect {
            wire::Write::write(&u32::from(override_redirect), to)?;
        }
        if let Some(save_under) = self.save_under {
            wire::Write::write(&u32::from(save_under), to)?;
        }
        if let Some(event_mask) = self.event_mask {
            wire::Write::write(&event_mask.0, to)?;
        }
        if let Some(do_not_propogate_mask) = self.do_not_propogate_mask {
            wire::Write::write(&do_not_propogate_mask.0, to)?;
        }
        if let Some(colormap) = self.colormap {
            wire::Write::write(&colormap, to)?;
        }
        if let Some(cursor) = self.cursor {
            wire::Write::write(&cursor, to)?;
        }
        Ok(())
    }
}
impl wire::Order for CreateWindow {}

/// `DeleteProperty`, request 19 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteProperty {
    pub window: Window,
    pub property: Atom,
}
impl wire::Request for DeleteProperty {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 19;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.property, to)?;
        Ok(())
    }
}
impl wire::Order for DeleteProperty {}

/// `DestroyWindow`, request 4 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestroyWindow {
    pub window: Window,
}
impl wire::Request for DestroyWindow {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 4;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        Ok(())
    }
}
impl wire::Order for DestroyWindow {}

/// `GetAtomName`, request 17 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetAtomName {
    pub atom: Atom,
}
impl wire::Request for GetAtomName {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 17;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.atom, to)?;
        Ok(())
    }
}

impl wire::Question for GetAtomName {
    type Lasting = GetAtomName;
    type Reply<'b> = GetAtomNameReply<'b>;
}
/// The answer to a [`GetAtomName`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GetAtomNameReply<'b> {
    pub name: &'b [u8],
}
impl<'b> wire::Read<'b> for GetAtomNameReply<'b> {
    fn read(reader: &mut wire::Reader<'b>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let name_len: u16 = wire::Read::read(reader)?;
        reader.take(22)?;
        let name = reader.take(name_len.into())?;
        Ok(Self { name })
    }
}

/// `GetInputFocus`, request 43 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetInputFocus;
impl wire::Request for GetInputFocus {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 43;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        Ok(())
    }
}

impl wire::Question for GetInputFocus {
    type Lasting = GetInputFocus;
    type Reply<'b> = GetInputFocusReply;
}
/// The answer to a [`GetInputFocus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetInputFocusReply {
    pub revert_to: InputFocus,
    pub focus: Window,
}
impl wire::Read<'_> for GetInputFocusReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let revert_to = InputFocus(<u8 as wire::Read>::read(reader)?.into());
        reader.take(6)?;
        let focus: Window = wire::Read::read(reader)?;
        Ok(Self { revert_to, focus })
    }
}

/// `GetProperty`, request 20 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetProperty {
    pub delete: bool,
    pub window: Window,
    pub property: Atom,
    pub type_: Atom,
    pub long_offset: u32,
    pub long_length: u32,
}
impl wire::Request for GetProperty {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 20;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.delete, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&self.property, to)?;
        wire::Write::write(&self.type_, to)?;
        wire::Write::write(&self.long_offset, to)?;
        wire::Write::write(&self.long_length, to)?;
        Ok(())
    }
}

impl wire::Question for GetProperty {
    type Lasting = GetProperty;
    type Reply<'b> = GetPropertyReply<'b>;
}
/// The answer to a [`GetProperty`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GetPropertyReply<'b> {
    pub format: u8,
    pub type_: Atom,
    pub bytes_after: u32,
    pub value_len: u32,
    pub value: &'b [u8],
}
impl<'b> wire::Read<'b> for GetPropertyReply<'b> {
    fn read(reader: &mut wire::Reader<'b>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let format: u8 = wire::Read::read(reader)?;
        reader.take(6)?;
        let type_: Atom = wire::Read::read(reader)?;
        let bytes_after: u32 = wire::Read::read(reader)?;
        let value_len: u32 = wire::Read::read(reader)?;
        reader.take(12)?;
        let value = reader.take(
            wire::length::multiply(
                Some(u64::from(value_len)),
                wire::length::divide(Some(u64::from(format)), Some(8)),
            )
            .ok_or(wire::Malformed)?,
        )?;
        Ok(Self {
            format,
            type_,
            bytes_after,
            value_len,
            value,
        })
    }
}

/// `GetSelectionOwner`, request 23 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetSelectionOwner {
    pub selection: Atom,
}
impl wire::Request for GetSelectionOwner {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 23;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.selection, to)?;
        Ok(())
    }
}

impl wire::Question for GetSelectionOwner {
    type Lasting = GetSelectionOwner;
    type Reply<'b> = GetSelectionOwnerReply;
}
/// The answer to a [`GetSelectionOwner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetSelectionOwnerReply {
    pub owner: Window,
}
impl wire::Read<'_> for GetSelectionOwnerReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let owner: Window = wire::Read::read(reader)?;
        Ok(Self { owner })
    }
}

/// `InternAtom`, request 16 of the core protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InternAtom<'b> {
    pub only_if_exists: bool,
    pub name: &'b [u8],
}
impl wire::Request for InternAtom<'_> {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 16;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.only_if_exists, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&wire::fit::<_, u16>(self.name.len(), "name")?, to)?;
        to.extend_from_slice(&[0; 2]);
        to.extend_from_slice(self.name);
        Ok(())
    }
}

impl wire::Question for InternAtom<'_> {
    type Lasting = InternAtom<'static>;
    type Reply<'b> = InternAtomReply;
}
/// The answer to a [`InternAtom`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InternAtomReply {
    pub atom: Atom,
}
impl wire::Read<'_> for InternAtomReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let atom: Atom = wire::Read::read(reader)?;
        Ok(Self { atom })
    }
}

/// `KillClient`, request 113 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KillClient {
    pub resource: u32,
}
impl wire::Request for KillClient {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 113;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.resource, to)?;
        Ok(())
    }
}
impl wire::Order for KillClient {}

/// `MapWindow`, request 8 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapWindow {
    pub window: Window,
}
impl wire::Request for MapWindow {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 8;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        Ok(())
    }
}
impl wire::Order for MapWindow {}

/// `QueryExtension`, request 98 of the core protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryExtension<'b> {
    pub name: &'b [u8],
}
impl wire::Request for QueryExtension<'_> {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 98;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&wire::fit::<_, u16>(self.name.len(), "name")?, to)?;
        to.extend_from_slice(&[0; 2]);
        to.extend_from_slice(self.name);
        Ok(())
    }
}

impl wire::Question for QueryExtension<'_> {
    type Lasting = QueryExtension<'static>;
    type Reply<'b> = QueryExtensionReply;
}
/// The answer to a [`QueryExtension`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryExtensionReply {
    pub present: bool,
    pub major_opcode: u8,
    pub first_event: u8,
    pub first_error: u8,
}
impl wire::Read<'_> for QueryExtensionReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let present: bool = wire::Read::read(reader)?;
        let major_opcode: u8 = wire::Read::read(reader)?;
        let first_event: u8 = wire::Read::read(reader)?;
        let first_error: u8 = wire::Read::read(reader)?;
        Ok(Self {
            present,
            major_opcode,
            first_event,
            first_error,
        })
    }
}

/// `SendEvent`, request 25 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendEvent {
    pub propagate: bool,
    pub destination: Window,
    pub event_mask: EventMask,
    pub event: [u8; 32],
}
impl wire::Request for SendEvent {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 25;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.propagate, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.destination, to)?;
        wire::Write::write(&self.event_mask.0, to)?;
        wire::Write::write(&self.event[..], to)?;
        Ok(())
    }
}
impl wire::Order for SendEvent {}

/// `SetInputFocus`, request 42 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetInputFocus {
    pub revert_to: InputFocus,
    pub focus: Window,
    pub time: Timestamp,
}
impl wire::Request for SetInputFocus {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 42;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&wire::fit::<_, u8>(self.revert_to.0, "revert_to")?, to)?;
        to.extend_from_slice(&[0; 2]);
        wire::Write::write(&self.focus, to)?;
        wire::Write::write(&self.time, to)?;
        Ok(())
    }
}
impl wire::Order for SetInputFocus {}

/// `SetSelectionOwner`, request 22 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetSelectionOwner {
    pub owner: Window,
    pub selection: Atom,
    pub time: Timestamp,
}
impl wire::Request for SetSelectionOwner {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 22;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.owner, to)?;
        wire::Write::write(&self.selection, to)?;
        wire::Write::write(&self.time, to)?;
        Ok(())
    }
}
impl wire::Order for SetSelectionOwner {}

/// `UnmapWindow`, request 10 of the core protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnmapWindow {
    pub window: Window,
}
impl wire::Request for UnmapWindow {
    const EXTENSION: Option<&'static wire::Extension> = None;
    const NUMBER: u8 = 10;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[0; 3]);
        wire::Write::write(&self.window, to)?;
        Ok(())
    }
}
impl wire::Order for UnmapWindow {}
