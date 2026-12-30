//! X11's extension SYNC, as far as uwui-x11 uses it.
//!
//! Written by `crates/uwui-x11-generator` from xcb-proto's `sync.xml`: change the generator, never this
//! file. The names and the numbers are the description's, whose licence is in `LICENSE-XCB-PROTO`.
#![allow(
    missing_docs,
    reason = "the protocol's specification says what each member means"
)]
use crate::wire;

/// The extension, as servers know it.
pub const EXTENSION: wire::Extension = wire::Extension {
    name: "SYNC",
    version: (3, 1),
    place: 2,
};
/// The errors, by their numbers from the first of this module.
pub mod error {
    pub const COUNTER: u8 = 0;
    pub const ALARM: u8 = 1;
}
/// The number of a `ALARM` that the server holds.
pub type Alarm = u32;

/// `AlarmNotify`, event 1 of SYNC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlarmNotify {
    pub kind: u8,
    pub alarm: Alarm,
    pub counter_value: Int64,
    pub alarm_value: Int64,
    pub timestamp: super::xproto::Timestamp,
    pub state: Alarmstate,
}
impl wire::Read<'_> for AlarmNotify {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(1)?;
        let kind: u8 = wire::Read::read(reader)?;
        reader.take(2)?;
        let alarm: Alarm = wire::Read::read(reader)?;
        let counter_value: Int64 = wire::Read::read(reader)?;
        let alarm_value: Int64 = wire::Read::read(reader)?;
        let timestamp: super::xproto::Timestamp = wire::Read::read(reader)?;
        let state = Alarmstate(<u8 as wire::Read>::read(reader)?.into());
        reader.take(3)?;
        Ok(Self {
            kind,
            alarm,
            counter_value,
            alarm_value,
            timestamp,
            state,
        })
    }
}

/// The meanings of a number, `ALARMSTATE`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Alarmstate(pub u32);
impl Alarmstate {
    pub const ACTIVE: Self = Self(0);
    pub const INACTIVE: Self = Self(1);
    pub const DESTROYED: Self = Self(2);
}

/// The number of a `COUNTER` that the server holds.
pub type Counter = u32;

/// `CreateAlarm`, request 8 of SYNC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreateAlarm {
    pub id: Alarm,
    pub value_list: CreateAlarmValues,
}
impl wire::Request for CreateAlarm {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 8;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.id, to)?;
        wire::Write::write(
            &wire::fit::<_, u32>(self.value_list.mask(), "value_mask")?,
            to,
        )?;
        self.value_list.write(to)?;
        Ok(())
    }
}
/// What a [`CreateAlarm`] sets: what is none is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreateAlarmValues {
    pub counter: Option<Counter>,
    pub value_type: Option<Valuetype>,
    pub value: Option<Int64>,
    pub test_type: Option<Testtype>,
    pub delta: Option<Int64>,
    pub events: Option<u32>,
}
impl CreateAlarmValues {
    /// The bits of those that are there.
    fn mask(&self) -> u32 {
        u32::from(self.counter.is_some())
            | (u32::from(self.value_type.is_some()) << 1)
            | (u32::from(self.value.is_some()) << 2)
            | (u32::from(self.test_type.is_some()) << 3)
            | (u32::from(self.delta.is_some()) << 4)
            | (u32::from(self.events.is_some()) << 5)
    }
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        if let Some(counter) = self.counter {
            wire::Write::write(&counter, to)?;
        }
        if let Some(value_type) = self.value_type {
            wire::Write::write(&value_type.0, to)?;
        }
        if let Some(value) = self.value {
            wire::Write::write(&value, to)?;
        }
        if let Some(test_type) = self.test_type {
            wire::Write::write(&test_type.0, to)?;
        }
        if let Some(delta) = self.delta {
            wire::Write::write(&delta, to)?;
        }
        if let Some(events) = self.events {
            wire::Write::write(&events, to)?;
        }
        Ok(())
    }
}
impl wire::Order for CreateAlarm {}

/// `DestroyAlarm`, request 11 of SYNC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestroyAlarm {
    pub alarm: Alarm,
}
impl wire::Request for DestroyAlarm {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 11;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.alarm, to)?;
        Ok(())
    }
}
impl wire::Order for DestroyAlarm {}

/// `Initialize`, request 0 of SYNC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Initialize {
    pub desired_major_version: u8,
    pub desired_minor_version: u8,
}
impl wire::Request for Initialize {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 0;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.desired_major_version, to)?;
        wire::Write::write(&self.desired_minor_version, to)?;
        Ok(())
    }
}

impl wire::Question for Initialize {
    type Lasting = Initialize;
    type Reply<'b> = InitializeReply;
}
/// The answer to a [`Initialize`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitializeReply {
    pub major_version: u8,
    pub minor_version: u8,
}
impl wire::Read<'_> for InitializeReply {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        reader.take(8)?;
        let major_version: u8 = wire::Read::read(reader)?;
        let minor_version: u8 = wire::Read::read(reader)?;
        reader.take(22)?;
        Ok(Self {
            major_version,
            minor_version,
        })
    }
}

/// The structure `INT64`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Int64 {
    pub hi: i32,
    pub lo: u32,
}
impl wire::Read<'_> for Int64 {
    fn read(reader: &mut wire::Reader<'_>) -> Result<Self, wire::Malformed> {
        let hi: i32 = wire::Read::read(reader)?;
        let lo: u32 = wire::Read::read(reader)?;
        Ok(Self { hi, lo })
    }
}
impl wire::Write for Int64 {
    fn write(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        wire::Write::write(&self.hi, to)?;
        wire::Write::write(&self.lo, to)?;
        Ok(())
    }
}

/// `SetCounter`, request 3 of SYNC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetCounter {
    pub counter: Counter,
    pub value: Int64,
}
impl wire::Request for SetCounter {
    const EXTENSION: Option<&'static wire::Extension> = Some(&EXTENSION);
    const NUMBER: u8 = 3;
    fn write_body(&self, to: &mut Vec<u8>) -> Result<(), wire::Unwritable> {
        to.extend_from_slice(&[Self::NUMBER, 0, 0]);
        wire::Write::write(&self.counter, to)?;
        wire::Write::write(&self.value, to)?;
        Ok(())
    }
}
impl wire::Order for SetCounter {}

/// The meanings of a number, `TESTTYPE`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Testtype(pub u32);
impl Testtype {
    pub const POSITIVE_TRANSITION: Self = Self(0);
    pub const NEGATIVE_TRANSITION: Self = Self(1);
    pub const POSITIVE_COMPARISON: Self = Self(2);
    pub const NEGATIVE_COMPARISON: Self = Self(3);
}

/// The meanings of a number, `VALUETYPE`. Another number may come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Valuetype(pub u32);
impl Valuetype {
    pub const ABSOLUTE: Self = Self(0);
    pub const RELATIVE: Self = Self(1);
}
