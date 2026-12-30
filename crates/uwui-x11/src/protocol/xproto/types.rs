//! X11's core protocol, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `xproto.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The number of a `ATOM` that the server holds.
pub type Atom = u32;

/// The meanings of a number, `BackingStore`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BackingStore(pub u32);
impl BackingStore {
    pub const NOT_USEFUL: Self = Self(0);
    pub const WHEN_MAPPED: Self = Self(1);
    pub const ALWAYS: Self = Self(2);
}

/// The union `ClientMessageData`: the same bytes, read in one way or another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientMessageData(pub [u8; 20]);
impl ClientMessageData {
    /// The bytes as 20 numbers of 8 bits.
    #[must_use]
    pub fn data8(&self) -> [u8; 20] {
        let (numbers, _) = self.0.as_chunks::<1>();
        std::array::from_fn(|at| u8::from_ne_bytes(numbers[at]))
    }
    /// The bytes that hold these numbers of 8 bits.
    #[must_use]
    pub fn from_data8(numbers: [u8; 20]) -> Self {
        let mut bytes = [0; 20];
        for (to, number) in bytes.as_chunks_mut::<1>().0.iter_mut().zip(numbers) {
            *to = number.to_ne_bytes();
        }
        Self(bytes)
    }
    /// The bytes as 10 numbers of 16 bits.
    #[must_use]
    pub fn data16(&self) -> [u16; 10] {
        let (numbers, _) = self.0.as_chunks::<2>();
        std::array::from_fn(|at| u16::from_ne_bytes(numbers[at]))
    }
    /// The bytes that hold these numbers of 16 bits.
    #[must_use]
    pub fn from_data16(numbers: [u16; 10]) -> Self {
        let mut bytes = [0; 20];
        for (to, number) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(numbers) {
            *to = number.to_ne_bytes();
        }
        Self(bytes)
    }
    /// The bytes as 5 numbers of 32 bits.
    #[must_use]
    pub fn data32(&self) -> [u32; 5] {
        let (numbers, _) = self.0.as_chunks::<4>();
        std::array::from_fn(|at| u32::from_ne_bytes(numbers[at]))
    }
    /// The bytes that hold these numbers of 32 bits.
    #[must_use]
    pub fn from_data32(numbers: [u32; 5]) -> Self {
        let mut bytes = [0; 20];
        for (to, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(numbers) {
            *to = number.to_ne_bytes();
        }
        Self(bytes)
    }
}
impl wire::Read<'_> for ClientMessageData {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        wire::Read::read(reader).map(Self)
    }
}
impl wire::Write for ClientMessageData {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&self.0);
        Ok(())
    }
}

/// The number of a `COLORMAP` that the server holds.
pub type Colormap = u32;

/// The meanings of a number, `ConfigWindow`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ConfigWindow(pub u32);
impl ConfigWindow {
    pub const X: Self = Self(1 << 0);
    pub const Y: Self = Self(1 << 1);
    pub const WIDTH: Self = Self(1 << 2);
    pub const HEIGHT: Self = Self(1 << 3);
    pub const BORDER_WIDTH: Self = Self(1 << 4);
    pub const SIBLING: Self = Self(1 << 5);
    pub const STACK_MODE: Self = Self(1 << 6);
}
wire::bits!(ConfigWindow);

/// The number of a `CURSOR` that the server holds.
pub type Cursor = u32;

/// The structure `DEPTH`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Depth {
    pub depth: u8,
    pub visuals: Vec<Visualtype>,
}
impl wire::Read<'_> for Depth {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let depth: u8 = wire::Read::read(reader)?;
        reader.take(1)?;
        let visuals_len: u16 = wire::Read::read(reader)?;
        reader.take(4)?;
        let visuals = reader.list(visuals_len.into())?;
        Ok(Self { depth, visuals })
    }
}
impl wire::Write for Depth {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.depth, to)?;
        to.extend_from_slice(&[0; 1]);
        wire::Write::write(&wire::fit::<_, u16>(self.visuals.len(), "visuals")?, to)?;
        to.extend_from_slice(&[0; 4]);
        wire::Write::write(&self.visuals[..], to)?;
        Ok(())
    }
}

/// The meanings of a number, `EventMask`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EventMask(pub u32);
impl EventMask {
    pub const NO_EVENT: Self = Self(0);
    pub const KEY_PRESS: Self = Self(1 << 0);
    pub const KEY_RELEASE: Self = Self(1 << 1);
    pub const BUTTON_PRESS: Self = Self(1 << 2);
    pub const BUTTON_RELEASE: Self = Self(1 << 3);
    pub const ENTER_WINDOW: Self = Self(1 << 4);
    pub const LEAVE_WINDOW: Self = Self(1 << 5);
    pub const POINTER_MOTION: Self = Self(1 << 6);
    pub const POINTER_MOTION_HINT: Self = Self(1 << 7);
    pub const BUTTON1_MOTION: Self = Self(1 << 8);
    pub const BUTTON2_MOTION: Self = Self(1 << 9);
    pub const BUTTON3_MOTION: Self = Self(1 << 10);
    pub const BUTTON4_MOTION: Self = Self(1 << 11);
    pub const BUTTON5_MOTION: Self = Self(1 << 12);
    pub const BUTTON_MOTION: Self = Self(1 << 13);
    pub const KEYMAP_STATE: Self = Self(1 << 14);
    pub const EXPOSURE: Self = Self(1 << 15);
    pub const VISIBILITY_CHANGE: Self = Self(1 << 16);
    pub const STRUCTURE_NOTIFY: Self = Self(1 << 17);
    pub const RESIZE_REDIRECT: Self = Self(1 << 18);
    pub const SUBSTRUCTURE_NOTIFY: Self = Self(1 << 19);
    pub const SUBSTRUCTURE_REDIRECT: Self = Self(1 << 20);
    pub const FOCUS_CHANGE: Self = Self(1 << 21);
    pub const PROPERTY_CHANGE: Self = Self(1 << 22);
    pub const COLOR_MAP_CHANGE: Self = Self(1 << 23);
    pub const OWNER_GRAB_BUTTON: Self = Self(1 << 24);
}
wire::bits!(EventMask);

/// The structure `FORMAT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub depth: u8,
    pub bits_per_pixel: u8,
    pub scanline_pad: u8,
}
impl wire::Read<'_> for Format {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let depth: u8 = wire::Read::read(reader)?;
        let bits_per_pixel: u8 = wire::Read::read(reader)?;
        let scanline_pad: u8 = wire::Read::read(reader)?;
        reader.take(5)?;
        Ok(Self {
            depth,
            bits_per_pixel,
            scanline_pad,
        })
    }
}
impl wire::Write for Format {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.depth, to)?;
        wire::Write::write(&self.bits_per_pixel, to)?;
        wire::Write::write(&self.scanline_pad, to)?;
        to.extend_from_slice(&[0; 5]);
        Ok(())
    }
}

/// The meanings of a number, `Gravity`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Gravity(pub u32);
impl Gravity {
    pub const BIT_FORGET: Self = Self(0);
    pub const WIN_UNMAP: Self = Self(0);
    pub const NORTH_WEST: Self = Self(1);
    pub const NORTH: Self = Self(2);
    pub const NORTH_EAST: Self = Self(3);
    pub const WEST: Self = Self(4);
    pub const CENTER: Self = Self(5);
    pub const EAST: Self = Self(6);
    pub const SOUTH_WEST: Self = Self(7);
    pub const SOUTH: Self = Self(8);
    pub const SOUTH_EAST: Self = Self(9);
    pub const STATIC: Self = Self(10);
}

/// The meanings of a number, `ImageOrder`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ImageOrder(pub u32);
impl ImageOrder {
    pub const LSB_FIRST: Self = Self(0);
    pub const MSB_FIRST: Self = Self(1);
}

/// The meanings of a number, `InputFocus`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputFocus(pub u32);
impl InputFocus {
    pub const NONE: Self = Self(0);
    pub const POINTER_ROOT: Self = Self(1);
    pub const PARENT: Self = Self(2);
    pub const FOLLOW_KEYBOARD: Self = Self(3);
}

/// A `KEYCODE`.
pub type Keycode = u8;

/// The number of a `PIXMAP` that the server holds.
pub type Pixmap = u32;

/// The meanings of a number, `Place`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Place(pub u32);
impl Place {
    pub const ON_TOP: Self = Self(0);
    pub const ON_BOTTOM: Self = Self(1);
}

/// The meanings of a number, `PropMode`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PropMode(pub u32);
impl PropMode {
    pub const REPLACE: Self = Self(0);
    pub const PREPEND: Self = Self(1);
    pub const APPEND: Self = Self(2);
}

/// The meanings of a number, `Property`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Property(pub u32);
impl Property {
    pub const NEW_VALUE: Self = Self(0);
    pub const DELETE: Self = Self(1);
}

/// The structure `SCREEN`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub root: Window,
    pub default_colormap: Colormap,
    pub white_pixel: u32,
    pub black_pixel: u32,
    pub current_input_masks: EventMask,
    pub width_in_pixels: u16,
    pub height_in_pixels: u16,
    pub width_in_millimeters: u16,
    pub height_in_millimeters: u16,
    pub min_installed_maps: u16,
    pub max_installed_maps: u16,
    pub root_visual: Visualid,
    pub backing_stores: BackingStore,
    pub save_unders: bool,
    pub root_depth: u8,
    pub allowed_depths: Vec<Depth>,
}
impl wire::Read<'_> for Screen {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let root: Window = wire::Read::read(reader)?;
        let default_colormap: Colormap = wire::Read::read(reader)?;
        let white_pixel: u32 = wire::Read::read(reader)?;
        let black_pixel: u32 = wire::Read::read(reader)?;
        let current_input_masks = EventMask(<u32 as wire::Read>::read(reader)?);
        let width_in_pixels: u16 = wire::Read::read(reader)?;
        let height_in_pixels: u16 = wire::Read::read(reader)?;
        let width_in_millimeters: u16 = wire::Read::read(reader)?;
        let height_in_millimeters: u16 = wire::Read::read(reader)?;
        let min_installed_maps: u16 = wire::Read::read(reader)?;
        let max_installed_maps: u16 = wire::Read::read(reader)?;
        let root_visual: Visualid = wire::Read::read(reader)?;
        let backing_stores = BackingStore(<u8 as wire::Read>::read(reader)?.into());
        let save_unders: bool = wire::Read::read(reader)?;
        let root_depth: u8 = wire::Read::read(reader)?;
        let allowed_depths_len: u8 = wire::Read::read(reader)?;
        let allowed_depths = reader.list(allowed_depths_len.into())?;
        Ok(Self {
            root,
            default_colormap,
            white_pixel,
            black_pixel,
            current_input_masks,
            width_in_pixels,
            height_in_pixels,
            width_in_millimeters,
            height_in_millimeters,
            min_installed_maps,
            max_installed_maps,
            root_visual,
            backing_stores,
            save_unders,
            root_depth,
            allowed_depths,
        })
    }
}
impl wire::Write for Screen {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.root, to)?;
        wire::Write::write(&self.default_colormap, to)?;
        wire::Write::write(&self.white_pixel, to)?;
        wire::Write::write(&self.black_pixel, to)?;
        wire::Write::write(&self.current_input_masks.0, to)?;
        wire::Write::write(&self.width_in_pixels, to)?;
        wire::Write::write(&self.height_in_pixels, to)?;
        wire::Write::write(&self.width_in_millimeters, to)?;
        wire::Write::write(&self.height_in_millimeters, to)?;
        wire::Write::write(&self.min_installed_maps, to)?;
        wire::Write::write(&self.max_installed_maps, to)?;
        wire::Write::write(&self.root_visual, to)?;
        wire::Write::write(
            &wire::fit::<_, u8>(self.backing_stores.0, "backing_stores")?,
            to,
        )?;
        wire::Write::write(&self.save_unders, to)?;
        wire::Write::write(&self.root_depth, to)?;
        wire::Write::write(
            &wire::fit::<_, u8>(self.allowed_depths.len(), "allowed_depths")?,
            to,
        )?;
        wire::Write::write(&self.allowed_depths[..], to)?;
        Ok(())
    }
}

/// The structure `Setup`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup<'b> {
    pub status: u8,
    pub protocol_major_version: u16,
    pub protocol_minor_version: u16,
    pub length: u16,
    pub release_number: u32,
    pub resource_id_base: u32,
    pub resource_id_mask: u32,
    pub motion_buffer_size: u32,
    pub maximum_request_length: u16,
    pub image_byte_order: ImageOrder,
    pub bitmap_format_bit_order: ImageOrder,
    pub bitmap_format_scanline_unit: u8,
    pub bitmap_format_scanline_pad: u8,
    pub min_keycode: Keycode,
    pub max_keycode: Keycode,
    pub vendor: &'b [u8],
    pub pixmap_formats: Vec<Format>,
    pub roots: Vec<Screen>,
}
impl<'b> wire::Read<'b> for Setup<'b> {
    fn read(reader: &mut wire::Reader<'b>) -> Result<Self, wire::Malformed> {
        let start = reader.place();
        let status: u8 = wire::Read::read(reader)?;
        reader.take(1)?;
        let protocol_major_version: u16 = wire::Read::read(reader)?;
        let protocol_minor_version: u16 = wire::Read::read(reader)?;
        let length: u16 = wire::Read::read(reader)?;
        let release_number: u32 = wire::Read::read(reader)?;
        let resource_id_base: u32 = wire::Read::read(reader)?;
        let resource_id_mask: u32 = wire::Read::read(reader)?;
        let motion_buffer_size: u32 = wire::Read::read(reader)?;
        let vendor_len: u16 = wire::Read::read(reader)?;
        let maximum_request_length: u16 = wire::Read::read(reader)?;
        let roots_len: u8 = wire::Read::read(reader)?;
        let pixmap_formats_len: u8 = wire::Read::read(reader)?;
        let image_byte_order = ImageOrder(<u8 as wire::Read>::read(reader)?.into());
        let bitmap_format_bit_order = ImageOrder(<u8 as wire::Read>::read(reader)?.into());
        let bitmap_format_scanline_unit: u8 = wire::Read::read(reader)?;
        let bitmap_format_scanline_pad: u8 = wire::Read::read(reader)?;
        let min_keycode: Keycode = wire::Read::read(reader)?;
        let max_keycode: Keycode = wire::Read::read(reader)?;
        reader.take(4)?;
        let vendor = reader.take(vendor_len.into())?;
        reader.align(start, 4);
        let pixmap_formats = reader.list(pixmap_formats_len.into())?;
        let roots = reader.list(roots_len.into())?;
        Ok(Self {
            status,
            protocol_major_version,
            protocol_minor_version,
            length,
            release_number,
            resource_id_base,
            resource_id_mask,
            motion_buffer_size,
            maximum_request_length,
            image_byte_order,
            bitmap_format_bit_order,
            bitmap_format_scanline_unit,
            bitmap_format_scanline_pad,
            min_keycode,
            max_keycode,
            vendor,
            pixmap_formats,
            roots,
        })
    }
}
impl wire::Write for Setup<'_> {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        let start = to.len();
        wire::Write::write(&self.status, to)?;
        to.extend_from_slice(&[0; 1]);
        wire::Write::write(&self.protocol_major_version, to)?;
        wire::Write::write(&self.protocol_minor_version, to)?;
        wire::Write::write(&self.length, to)?;
        wire::Write::write(&self.release_number, to)?;
        wire::Write::write(&self.resource_id_base, to)?;
        wire::Write::write(&self.resource_id_mask, to)?;
        wire::Write::write(&self.motion_buffer_size, to)?;
        wire::Write::write(&wire::fit::<_, u16>(self.vendor.len(), "vendor")?, to)?;
        wire::Write::write(&self.maximum_request_length, to)?;
        wire::Write::write(&wire::fit::<_, u8>(self.roots.len(), "roots")?, to)?;
        wire::Write::write(
            &wire::fit::<_, u8>(self.pixmap_formats.len(), "pixmap_formats")?,
            to,
        )?;
        wire::Write::write(
            &wire::fit::<_, u8>(self.image_byte_order.0, "image_byte_order")?,
            to,
        )?;
        wire::Write::write(
            &wire::fit::<_, u8>(self.bitmap_format_bit_order.0, "bitmap_format_bit_order")?,
            to,
        )?;
        wire::Write::write(&self.bitmap_format_scanline_unit, to)?;
        wire::Write::write(&self.bitmap_format_scanline_pad, to)?;
        wire::Write::write(&self.min_keycode, to)?;
        wire::Write::write(&self.max_keycode, to)?;
        to.extend_from_slice(&[0; 4]);
        to.extend_from_slice(self.vendor);
        wire::pad(to, start, 4);
        wire::Write::write(&self.pixmap_formats[..], to)?;
        wire::Write::write(&self.roots[..], to)?;
        Ok(())
    }
}

/// The structure `SetupAuthenticate`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupAuthenticate<'b> {
    pub status: u8,
    pub length: u16,
    pub reason: &'b [u8],
}
impl<'b> wire::Read<'b> for SetupAuthenticate<'b> {
    fn read(reader: &mut wire::Reader<'b>) -> Result<Self, wire::Malformed> {
        let status: u8 = wire::Read::read(reader)?;
        reader.take(5)?;
        let length: u16 = wire::Read::read(reader)?;
        let reason = reader.take(
            wire::length::multiply(Some(u64::from(length)), Some(4)).ok_or(wire::Malformed)?,
        )?;
        Ok(Self {
            status,
            length,
            reason,
        })
    }
}
impl wire::Write for SetupAuthenticate<'_> {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.status, to)?;
        to.extend_from_slice(&[0; 5]);
        wire::Write::write(&self.length, to)?;
        if wire::length::multiply(Some(u64::from(self.length)), Some(4))
            != Some(self.reason.len() as u64)
        {
            return Err(wire::Unwritable::Unfit("reason"));
        }
        to.extend_from_slice(self.reason);
        Ok(())
    }
}

/// The structure `SetupFailed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupFailed<'b> {
    pub status: u8,
    pub protocol_major_version: u16,
    pub protocol_minor_version: u16,
    pub length: u16,
    pub reason: &'b [u8],
}
impl<'b> wire::Read<'b> for SetupFailed<'b> {
    fn read(reader: &mut wire::Reader<'b>) -> Result<Self, wire::Malformed> {
        let status: u8 = wire::Read::read(reader)?;
        let reason_len: u8 = wire::Read::read(reader)?;
        let protocol_major_version: u16 = wire::Read::read(reader)?;
        let protocol_minor_version: u16 = wire::Read::read(reader)?;
        let length: u16 = wire::Read::read(reader)?;
        let reason = reader.take(reason_len.into())?;
        Ok(Self {
            status,
            protocol_major_version,
            protocol_minor_version,
            length,
            reason,
        })
    }
}
impl wire::Write for SetupFailed<'_> {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.status, to)?;
        wire::Write::write(&wire::fit::<_, u8>(self.reason.len(), "reason")?, to)?;
        wire::Write::write(&self.protocol_major_version, to)?;
        wire::Write::write(&self.protocol_minor_version, to)?;
        wire::Write::write(&self.length, to)?;
        to.extend_from_slice(self.reason);
        Ok(())
    }
}

/// The structure `SetupRequest`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupRequest<'b> {
    pub byte_order: u8,
    pub protocol_major_version: u16,
    pub protocol_minor_version: u16,
    pub authorization_protocol_name: &'b [u8],
    pub authorization_protocol_data: &'b [u8],
}
impl<'b> wire::Read<'b> for SetupRequest<'b> {
    fn read(reader: &mut wire::Reader<'b>) -> Result<Self, wire::Malformed> {
        let start = reader.place();
        let byte_order: u8 = wire::Read::read(reader)?;
        reader.take(1)?;
        let protocol_major_version: u16 = wire::Read::read(reader)?;
        let protocol_minor_version: u16 = wire::Read::read(reader)?;
        let authorization_protocol_name_len: u16 = wire::Read::read(reader)?;
        let authorization_protocol_data_len: u16 = wire::Read::read(reader)?;
        reader.take(2)?;
        let authorization_protocol_name = reader.take(authorization_protocol_name_len.into())?;
        reader.align(start, 4);
        let authorization_protocol_data = reader.take(authorization_protocol_data_len.into())?;
        reader.align(start, 4);
        Ok(Self {
            byte_order,
            protocol_major_version,
            protocol_minor_version,
            authorization_protocol_name,
            authorization_protocol_data,
        })
    }
}
impl wire::Write for SetupRequest<'_> {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        let start = to.len();
        wire::Write::write(&self.byte_order, to)?;
        to.extend_from_slice(&[0; 1]);
        wire::Write::write(&self.protocol_major_version, to)?;
        wire::Write::write(&self.protocol_minor_version, to)?;
        wire::Write::write(
            &wire::fit::<_, u16>(
                self.authorization_protocol_name.len(),
                "authorization_protocol_name",
            )?,
            to,
        )?;
        wire::Write::write(
            &wire::fit::<_, u16>(
                self.authorization_protocol_data.len(),
                "authorization_protocol_data",
            )?,
            to,
        )?;
        to.extend_from_slice(&[0; 2]);
        to.extend_from_slice(self.authorization_protocol_name);
        wire::pad(to, start, 4);
        to.extend_from_slice(self.authorization_protocol_data);
        wire::pad(to, start, 4);
        Ok(())
    }
}

/// The meanings of a number, `StackMode`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StackMode(pub u32);
impl StackMode {
    pub const ABOVE: Self = Self(0);
    pub const BELOW: Self = Self(1);
    pub const TOP_IF: Self = Self(2);
    pub const BOTTOM_IF: Self = Self(3);
    pub const OPPOSITE: Self = Self(4);
}

/// A `TIMESTAMP`.
pub type Timestamp = u32;

/// The meanings of a number, `VisualClass`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct VisualClass(pub u32);
impl VisualClass {
    pub const STATIC_GRAY: Self = Self(0);
    pub const GRAY_SCALE: Self = Self(1);
    pub const STATIC_COLOR: Self = Self(2);
    pub const PSEUDO_COLOR: Self = Self(3);
    pub const TRUE_COLOR: Self = Self(4);
    pub const DIRECT_COLOR: Self = Self(5);
}

/// A `VISUALID`.
pub type Visualid = u32;

/// The structure `VISUALTYPE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visualtype {
    pub visual_id: Visualid,
    pub class: VisualClass,
    pub bits_per_rgb_value: u8,
    pub colormap_entries: u16,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
}
impl wire::Read<'_> for Visualtype {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let visual_id: Visualid = wire::Read::read(reader)?;
        let class = VisualClass(<u8 as wire::Read>::read(reader)?.into());
        let bits_per_rgb_value: u8 = wire::Read::read(reader)?;
        let colormap_entries: u16 = wire::Read::read(reader)?;
        let red_mask: u32 = wire::Read::read(reader)?;
        let green_mask: u32 = wire::Read::read(reader)?;
        let blue_mask: u32 = wire::Read::read(reader)?;
        reader.take(4)?;
        Ok(Self {
            visual_id,
            class,
            bits_per_rgb_value,
            colormap_entries,
            red_mask,
            green_mask,
            blue_mask,
        })
    }
}
impl wire::Write for Visualtype {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.visual_id, to)?;
        wire::Write::write(&wire::fit::<_, u8>(self.class.0, "class")?, to)?;
        wire::Write::write(&self.bits_per_rgb_value, to)?;
        wire::Write::write(&self.colormap_entries, to)?;
        wire::Write::write(&self.red_mask, to)?;
        wire::Write::write(&self.green_mask, to)?;
        wire::Write::write(&self.blue_mask, to)?;
        to.extend_from_slice(&[0; 4]);
        Ok(())
    }
}

/// The number of a `WINDOW` that the server holds.
pub type Window = u32;

/// The meanings of a number, `WindowClass`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WindowClass(pub u32);
impl WindowClass {
    pub const COPY_FROM_PARENT: Self = Self(0);
    pub const INPUT_OUTPUT: Self = Self(1);
    pub const INPUT_ONLY: Self = Self(2);
}

/// The numbers `Atom`, which stand among others.
pub mod atom {
    pub const NONE: u32 = 0;
    pub const ANY: u32 = 0;
    pub const PRIMARY: u32 = 1;
    pub const SECONDARY: u32 = 2;
    pub const ARC: u32 = 3;
    pub const ATOM: u32 = 4;
    pub const BITMAP: u32 = 5;
    pub const CARDINAL: u32 = 6;
    pub const COLORMAP: u32 = 7;
    pub const CURSOR: u32 = 8;
    pub const CUT_BUFFER0: u32 = 9;
    pub const CUT_BUFFER1: u32 = 10;
    pub const CUT_BUFFER2: u32 = 11;
    pub const CUT_BUFFER3: u32 = 12;
    pub const CUT_BUFFER4: u32 = 13;
    pub const CUT_BUFFER5: u32 = 14;
    pub const CUT_BUFFER6: u32 = 15;
    pub const CUT_BUFFER7: u32 = 16;
    pub const DRAWABLE: u32 = 17;
    pub const FONT: u32 = 18;
    pub const INTEGER: u32 = 19;
    pub const PIXMAP: u32 = 20;
    pub const POINT: u32 = 21;
    pub const RECTANGLE: u32 = 22;
    pub const RESOURCE_MANAGER: u32 = 23;
    pub const RGB_COLOR_MAP: u32 = 24;
    pub const RGB_BEST_MAP: u32 = 25;
    pub const RGB_BLUE_MAP: u32 = 26;
    pub const RGB_DEFAULT_MAP: u32 = 27;
    pub const RGB_GRAY_MAP: u32 = 28;
    pub const RGB_GREEN_MAP: u32 = 29;
    pub const RGB_RED_MAP: u32 = 30;
    pub const STRING: u32 = 31;
    pub const VISUALID: u32 = 32;
    pub const WINDOW: u32 = 33;
    pub const WM_COMMAND: u32 = 34;
    pub const WM_HINTS: u32 = 35;
    pub const WM_CLIENT_MACHINE: u32 = 36;
    pub const WM_ICON_NAME: u32 = 37;
    pub const WM_ICON_SIZE: u32 = 38;
    pub const WM_NAME: u32 = 39;
    pub const WM_NORMAL_HINTS: u32 = 40;
    pub const WM_SIZE_HINTS: u32 = 41;
    pub const WM_ZOOM_HINTS: u32 = 42;
    pub const MIN_SPACE: u32 = 43;
    pub const NORM_SPACE: u32 = 44;
    pub const MAX_SPACE: u32 = 45;
    pub const END_SPACE: u32 = 46;
    pub const SUPERSCRIPT_X: u32 = 47;
    pub const SUPERSCRIPT_Y: u32 = 48;
    pub const SUBSCRIPT_X: u32 = 49;
    pub const SUBSCRIPT_Y: u32 = 50;
    pub const UNDERLINE_POSITION: u32 = 51;
    pub const UNDERLINE_THICKNESS: u32 = 52;
    pub const STRIKEOUT_ASCENT: u32 = 53;
    pub const STRIKEOUT_DESCENT: u32 = 54;
    pub const ITALIC_ANGLE: u32 = 55;
    pub const X_HEIGHT: u32 = 56;
    pub const QUAD_WIDTH: u32 = 57;
    pub const WEIGHT: u32 = 58;
    pub const POINT_SIZE: u32 = 59;
    pub const RESOLUTION: u32 = 60;
    pub const COPYRIGHT: u32 = 61;
    pub const NOTICE: u32 = 62;
    pub const FONT_NAME: u32 = 63;
    pub const FAMILY_NAME: u32 = 64;
    pub const FULL_NAME: u32 = 65;
    pub const CAP_HEIGHT: u32 = 66;
    pub const WM_CLASS: u32 = 67;
    pub const WM_TRANSIENT_FOR: u32 = 68;
}

/// The numbers `BackPixmap`, which stand among others.
pub mod back_pixmap {
    pub const NONE: u32 = 0;
    pub const PARENT_RELATIVE: u32 = 1;
}

/// The numbers `Colormap`, which stand among others.
pub mod colormap {
    pub const NONE: u32 = 0;
}

/// The numbers `Cursor`, which stand among others.
pub mod cursor {
    pub const NONE: u32 = 0;
}

/// The numbers `GetPropertyType`, which stand among others.
pub mod get_property_type {
    pub const ANY: u32 = 0;
}

/// The numbers `Kill`, which stand among others.
pub mod kill {
    pub const ALL_TEMPORARY: u32 = 0;
}

/// The numbers `Pixmap`, which stand among others.
pub mod pixmap {
    pub const NONE: u32 = 0;
}

/// The numbers `SendEventDest`, which stand among others.
pub mod send_event_dest {
    pub const POINTER_WINDOW: u32 = 0;
    pub const ITEM_FOCUS: u32 = 1;
}

/// The numbers `Time`, which stand among others.
pub mod time {
    pub const CURRENT_TIME: u32 = 0;
}

/// The numbers `Window`, which stand among others.
pub mod window {
    pub const NONE: u32 = 0;
}
