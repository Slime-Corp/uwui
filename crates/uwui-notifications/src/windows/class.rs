//! How Windows tells of a press once its notifications have started again.
//!
//! A toast tells the program that showed it, but only until Windows' service of notifications starts again, as when the person turns
//! "do not disturb" on or off: the toast stays, and its event is lost. Windows then still calls a class of COM's, which the
//! program's name in the registry gives, and which this registers for as long as the program shows notifications. Nothing here
//! would start the program: a press on what a killed one left does nothing.

#![expect(
    unsafe_code,
    reason = "a class of COM's: its registration, and what the attribute that implements one writes"
)]

use std::sync::Arc;

use uwui_system::Identity;
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_NOINTERFACE, E_POINTER};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CoIncrementMTAUsage, CoRegisterClassObject, CoRevokeClassObject,
    IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE,
};
use windows::Win32::UI::Notifications::{
    INotificationActivationCallback, INotificationActivationCallback_Impl,
    NOTIFICATION_USER_INPUT_DATA,
};
use windows::core::{BOOL, GUID, IUnknown, Interface, PCWSTR, Ref, Result, implement};

use super::Shared;

/// The class of `identity`, the same in each of its starts: Windows asks for it by the registry, which they share.
pub(super) fn of(identity: &Identity) -> GUID {
    // FNV-1a of 128 bits, which needs no library: another program's name gives another class, and nobody gains from the contrary.
    const START: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let bytes = b"uwui-notifications "
        .iter()
        .chain(identity.as_str().as_bytes());
    let hash = bytes.fold(START, |hash, &byte| {
        (hash ^ u128::from(byte)).wrapping_mul(PRIME)
    });
    // Marked as made in a way of one's own: version 8 of RFC 9562.
    let hash = (hash & !(0xf << 76) & !(0x3 << 62)) | (0x8 << 76) | (0x2 << 62);
    GUID::from_u128(hash)
}

/// Keeps COM's multithreaded apartment, in which the toasts and the class live, for as long as the program runs: made by another
/// thread of the program, it would go with that thread, and they with it. Never let go: `windows-core` keeps what makes toasts too.
pub(super) fn keep_the_apartment() -> Result<()> {
    // SAFETY: the call reads nothing of the program's; the thread is the crate's, never one that loads a library.
    unsafe { CoIncrementMTAUsage() }.map(drop)
}

/// The class, registered until this is dropped, by the thread that registered it.
pub(super) struct Class(u32);

impl Class {
    /// Tells `shared` of the presses on the notifications of `group`.
    pub(super) fn register(identity: &Identity, group: &str, shared: &Arc<Shared>) -> Result<Self> {
        let factory: IClassFactory = Factory(Pressed {
            group: group.into(),
            shared: Arc::clone(shared),
        })
        .into();
        // SAFETY: a live identifier and a live object, which COM holds by a count of its own.
        let registered = unsafe {
            CoRegisterClassObject(
                &of(identity),
                &factory,
                CLSCTX_LOCAL_SERVER,
                REGCLS_MULTIPLEUSE,
            )
        };
        registered.map(Self)
    }
}

impl Drop for Class {
    fn drop(&mut self) {
        // SAFETY: what was registered, once.
        let revoked = unsafe { CoRevokeClassObject(self.0) };
        if let Err(error) = revoked {
            tracing::debug!(%error, "the class that Windows calls for a press stays until the program ends");
        }
    }
}

#[implement(IClassFactory)]
struct Factory(Pressed);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        wanted: *const GUID,
        made: *mut *mut core::ffi::c_void,
    ) -> Result<()> {
        if made.is_null() || wanted.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: a live place of COM's, which a refusal leaves without an object.
        unsafe { *made = std::ptr::null_mut() };
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        // SAFETY: COM gives a live identifier, whose place is not null.
        let wanted = unsafe { &*wanted };
        if ![IUnknown::IID, INotificationActivationCallback::IID].contains(wanted) {
            return Err(E_NOINTERFACE.into());
        }
        let pressed: INotificationActivationCallback = self.0.clone().into();
        // SAFETY: a live identifier, and a live place of COM's, which `query` fills with an object that it counts.
        unsafe { pressed.query(wanted, made) }.ok()
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        // The program ends by itself, never for COM.
        Ok(())
    }
}

/// What Windows calls at a press, before the toast tells of it where it still does.
#[implement(INotificationActivationCallback)]
#[derive(Clone)]
struct Pressed {
    group: Arc<str>,
    shared: Arc<Shared>,
}

impl INotificationActivationCallback_Impl for Pressed_Impl {
    fn Activate(
        &self,
        _: &PCWSTR,
        given: &PCWSTR,
        _: *const NOTIFICATION_USER_INPUT_DATA,
        _: u32,
    ) -> Result<()> {
        if given.is_null() {
            return Ok(());
        }
        // SAFETY: a text ended by a null, as the interface says, which lives until the call returns.
        let given = unsafe { given.to_string() }.unwrap_or_default();
        super::board::pressed(&self.shared, &self.group, &given);
        Ok(())
    }
}
