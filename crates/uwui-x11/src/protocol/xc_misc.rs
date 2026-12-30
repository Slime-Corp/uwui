//! X11's extension XC-MISC, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `xc_misc.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The extension, as servers know it.
pub const EXTENSION: wire::Extension = wire::Extension {
    name: "XC-MISC",
    version: (1, 1),
    place: 4,
};
/// `GetVersion`, request 0 of XC-MISC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetVersion {
    pub client_major_version: u16,
    pub client_minor_version: u16,
}
impl wire::Request for GetVersion {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 0;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.client_major_version, to)?;
        wire::Write::write(&self.client_minor_version, to)?;
        Ok(())
    }
}

impl wire::Question for GetVersion {
    type Lasting = GetVersion;
    type Reply<'b> = GetVersionReply;
}
/// The answer to a [`GetVersion`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetVersionReply {
    pub server_major_version: u16,
    pub server_minor_version: u16,
}
impl wire::Read<'_> for GetVersionReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let server_major_version: u16 = wire::Read::read(reader)?;
        let server_minor_version: u16 = wire::Read::read(reader)?;
        Ok(Self {
            server_major_version,
            server_minor_version,
        })
    }
}

/// `GetXIDRange`, request 1 of XC-MISC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetXidRange;
impl wire::Request for GetXidRange {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 1;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        Ok(())
    }
}

impl wire::Question for GetXidRange {
    type Lasting = GetXidRange;
    type Reply<'b> = GetXidRangeReply;
}
/// The answer to a [`GetXidRange`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetXidRangeReply {
    pub start_id: u32,
    pub count: u32,
}
impl wire::Read<'_> for GetXidRangeReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let start_id: u32 = wire::Read::read(reader)?;
        let count: u32 = wire::Read::read(reader)?;
        Ok(Self { start_id, count })
    }
}
