//! X11's extension Composite, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `composite.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The extension, as servers know it.
pub const EXTENSION: wire::Extension = wire::Extension {
    name: "Composite",
    version: (0, 4),
    place: 0,
};
/// `QueryVersion`, request 0 of Composite.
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

/// The meanings of a number, `Redirect`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Redirect(pub u32);
impl Redirect {
    pub const AUTOMATIC: Self = Self(0);
    pub const MANUAL: Self = Self(1);
}

/// `RedirectSubwindows`, request 2 of Composite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RedirectSubwindows {
    pub window: super::xproto::Window,
    pub update: Redirect,
}
impl wire::Request for RedirectSubwindows {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 2;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.window, to)?;
        wire::Write::write(&wire::fit::<_, u8>(self.update.0, "update")?, to)?;
        to.extend_from_slice(&[0; 3]);
        Ok(())
    }
}
impl wire::Order for RedirectSubwindows {}
