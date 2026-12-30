//! X11's extension X-Resource, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `res.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The extension, as servers know it.
pub const EXTENSION: wire::Extension = wire::Extension {
    name: "X-Resource",
    place: 1,
};
/// The meanings of a number, `ClientIdMask`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClientIdMask(pub u32);
impl ClientIdMask {
    pub const CLIENT_XID: Self = Self(1 << 0);
    pub const LOCAL_CLIENT_PID: Self = Self(1 << 1);
}
wire::bits!(ClientIdMask);

/// The structure `ClientIdSpec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientIdSpec {
    pub client: u32,
    pub mask: ClientIdMask,
}
impl wire::Read<'_> for ClientIdSpec {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let client: u32 = wire::Read::read(reader)?;
        let mask = ClientIdMask(<u32 as wire::Read>::read(reader)?);
        Ok(Self { client, mask })
    }
}
impl wire::Write for ClientIdSpec {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.client, to)?;
        wire::Write::write(&self.mask.0, to)?;
        Ok(())
    }
}

/// The structure `ClientIdValue`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientIdValue {
    pub spec: ClientIdSpec,
    pub length: u32,
    pub value: Vec<u32>,
}
impl wire::Read<'_> for ClientIdValue {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let spec: ClientIdSpec = wire::Read::read(reader)?;
        let length: u32 = wire::Read::read(reader)?;
        let value = reader
            .list(wire::length::divide(Some(u64::from(length)), Some(4)).ok_or(wire::Malformed)?)?;
        Ok(Self {
            spec,
            length,
            value,
        })
    }
}
impl wire::Write for ClientIdValue {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.spec, to)?;
        wire::Write::write(&self.length, to)?;
        if wire::length::divide(Some(u64::from(self.length)), Some(4))
            != Some(self.value.len() as u64)
        {
            return Err(wire::Unwritable::Unfit("value"));
        }
        wire::Write::write(&self.value[..], to)?;
        Ok(())
    }
}

/// `QueryClientIds`, request 4 of X-Resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryClientIds {
    pub specs: Vec<ClientIdSpec>,
}
impl wire::Request for QueryClientIds {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 4;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&wire::fit::<_, u32>(self.specs.len(), "specs")?, to)?;
        wire::Write::write(&self.specs[..], to)?;
        Ok(())
    }
}

impl wire::Question for QueryClientIds {
    type Reply<'b> = QueryClientIdsReply;
}
/// The answer to a [`QueryClientIds`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryClientIdsReply {
    pub ids: Vec<ClientIdValue>,
}
impl wire::Read<'_> for QueryClientIdsReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let num_ids: u32 = wire::Read::read(reader)?;
        reader.take(20)?;
        let ids = reader.list(num_ids.into())?;
        Ok(Self { ids })
    }
}

/// `QueryVersion`, request 0 of X-Resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryVersion {
    pub client_major: u8,
    pub client_minor: u8,
}
impl wire::Request for QueryVersion {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 0;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.client_major, to)?;
        wire::Write::write(&self.client_minor, to)?;
        Ok(())
    }
}

impl wire::Question for QueryVersion {
    type Reply<'b> = QueryVersionReply;
}
/// The answer to a [`QueryVersion`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryVersionReply {
    pub server_major: u16,
    pub server_minor: u16,
}
impl wire::Read<'_> for QueryVersionReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let server_major: u16 = wire::Read::read(reader)?;
        let server_minor: u16 = wire::Read::read(reader)?;
        Ok(Self {
            server_major,
            server_minor,
        })
    }
}
