//! X11's extension BIG-REQUESTS, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `bigreq.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The extension, as servers know it.
pub const EXTENSION: wire::Extension = wire::Extension {
    name: "BIG-REQUESTS",
    version: (0, 0),
    place: 3,
};
/// `Enable`, request 0 of BIG-REQUESTS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enable;
impl wire::Request for Enable {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 0;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        Ok(())
    }
}

impl wire::Question for Enable {
    type Lasting = Enable;
    type Reply<'b> = EnableReply;
}
/// The answer to a [`Enable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnableReply {
    pub maximum_request_length: u32,
}
impl wire::Read<'_> for EnableReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let maximum_request_length: u32 = wire::Read::read(reader)?;
        Ok(Self {
            maximum_request_length,
        })
    }
}
