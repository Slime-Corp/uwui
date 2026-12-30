//! What makes a message of uwui-x11's the same as x11rb's: each member, and none left out on either side.

use std::borrow::Cow;

use crate::common::source::Source;
use crate::random::Random;
use crate::{ours, theirs};

/// Whether a value says the same as x11rb's.
pub trait Same<T: ?Sized> {
    fn same(&self, theirs: &T) -> bool;
}

macro_rules! alike {
    ($($type:ty)*) => {$(
        impl Same<$type> for $type {
            fn same(&self, theirs: &$type) -> bool {
                self == theirs
            }
        }
    )*};
}

alike!(u8 u16 u32 i16 i32 bool [u8; 31] [u8; 32]);

/// x11rb gives the number, where a true or false takes 4 bytes.
impl Same<u32> for bool {
    fn same(&self, theirs: &u32) -> bool {
        u32::from(*self) == *theirs
    }
}

impl Same<[u8]> for &[u8] {
    fn same(&self, theirs: &[u8]) -> bool {
        *self == theirs
    }
}

impl Same<Vec<u8>> for &[u8] {
    fn same(&self, theirs: &Vec<u8>) -> bool {
        self == theirs
    }
}

impl<O: Same<T>, T> Same<[T]> for Vec<O> {
    fn same(&self, theirs: &[T]) -> bool {
        self.len() == theirs.len()
            && self
                .iter()
                .zip(theirs)
                .all(|(ours, theirs)| ours.same(theirs))
    }
}

impl<O: Same<T>, T> Same<Vec<T>> for Vec<O> {
    fn same(&self, theirs: &Vec<T>) -> bool {
        self.same(theirs.as_slice())
    }
}

impl<O: Same<T>, T> Same<Option<T>> for Option<O> {
    fn same(&self, theirs: &Option<T>) -> bool {
        match (self, theirs) {
            (None, None) => true,
            (Some(ours), Some(theirs)) => ours.same(theirs),
            _ => false,
        }
    }
}

impl<O: Same<T>, T: ToOwned + ?Sized> Same<Cow<'_, T>> for O {
    fn same(&self, theirs: &Cow<'_, T>) -> bool {
        self.same(&**theirs)
    }
}

impl Same<theirs::xproto::ClientMessageData> for ours::xproto::ClientMessageData {
    fn same(&self, theirs: &theirs::xproto::ClientMessageData) -> bool {
        self.data8() == theirs.as_data8()
            && self.data16() == theirs.as_data16()
            && self.data32() == theirs.as_data32()
    }
}

macro_rules! enumerations {
    ($($module:ident::$name:ident: $($value:ident)*,)*) => {$(
        impl Same<theirs::$module::$name> for ours::$module::$name {
            fn same(&self, theirs: &theirs::$module::$name) -> bool {
                self.0 == u32::from(*theirs)
            }
        }
    )*};
}

every_enumeration!(enumerations);

/// Says that two structures are the same when each member is; `not` names those that x11rb alone gives, which
/// belong to the packet, and `ours` those that uwui-x11 alone gives. A member of either that is not named does
/// not build.
macro_rules! same {
    ($(
        $module:ident::$name:ident [$($ours:lifetime)?] [$($theirs:lifetime)?] {$($member:ident)*}
        $(not {$($packet:ident)*})? $(ours {$($alone:ident)*})?;
    )*) => {$(
        impl Same<theirs::$module::$name<$($theirs)?>> for ours::$module::$name<$($ours)?> {
            fn same(&self, theirs: &theirs::$module::$name<$($theirs)?>) -> bool {
                let ours::$module::$name { $($member,)* $($($alone: _,)*)? } = self;
                // Under the members' names, x11rb's hide uwui-x11's.
                let compared: &[(&str, &dyn Fn(&theirs::$module::$name<$($theirs)?>) -> bool)] =
                    &[$((stringify!($member), &|theirs| $member.same(&theirs.$member))),*];
                let theirs::$module::$name { $($member: _,)* $($($packet: _,)*)? } = theirs;
                let differs = compared.iter().find(|(_, same)| !same(theirs));
                if let Some((member, _)) = differs {
                    println!("`{member}` of {} differs", stringify!($name));
                }
                differs.is_none()
            }
        }
    )*};
}

/// The same for those that are written, with random ones.
macro_rules! written {
    ($(
        $module:ident::$name:ident [$($ours:lifetime)?] [$($theirs:lifetime)?] {$($member:ident)*};
    )*) => {
        same! { $($module::$name [$($ours)?] [$($theirs)?] {$($member)*};)* }
        $(written! { @random [$($ours)?] $module::$name $($member)* })*
    };
    (@random [] $module:ident::$name:ident $($member:ident)*) => {
        written! { @random (ours::$module::$name) $($member)* }
    };
    (@random [$borrows:lifetime] $module:ident::$name:ident $($member:ident)*) => {
        written! { @random (ours::$module::$name<'p>) $($member)* }
    };
    (@random ($type:ty) $($member:ident)*) => {
        impl<'p> Random<'p> for $type {
            #[allow(unused_variables, reason = "a request may hold nothing")]
            fn random(from: &mut Source<'p>) -> Self {
                Self { $($member: Random::random(from)),* }
            }
        }
    };
}

written! {
    composite::QueryVersion [] [] { client_major_version client_minor_version };
    composite::RedirectSubwindows [] [] { window update };
    res::ClientIdSpec [] [] { client mask };
    res::QueryClientIds [] ['_] { specs };
    res::QueryVersion [] [] { client_major client_minor };
    sync::CreateAlarm [] ['_] { id value_list };
    sync::CreateAlarmValues [] [] { counter value_type value test_type delta events };
    sync::DestroyAlarm [] [] { alarm };
    sync::Initialize [] [] { desired_major_version desired_minor_version };
    sync::Int64 [] [] { hi lo };
    sync::SetCounter [] [] { counter value };
    xc_misc::GetVersion [] [] { client_major_version client_minor_version };
    xc_misc::GetXidRange [] [] {};
    xfixes::QueryVersion [] [] { client_major_version client_minor_version };
    xfixes::SelectSelectionInput [] [] { window selection event_mask };
    xfixes::SetClientDisconnectMode [] [] { disconnect_mode };
    xproto::ChangeWindowAttributes [] ['_] { window value_list };
    xproto::ChangeWindowAttributesValues [] [] {
        background_pixmap background_pixel border_pixmap border_pixel bit_gravity win_gravity backing_store
        backing_planes backing_pixel override_redirect save_under event_mask do_not_propogate_mask colormap
        cursor
    };
    xproto::ConfigureWindow [] ['_] { window value_list };
    xproto::ConfigureWindowValues [] [] { x y width height border_width sibling stack_mode };
    xproto::ConvertSelection [] [] { requestor selection target property time };
    xproto::CreateWindow [] ['_] {
        depth wid parent x y width height border_width class visual value_list
    };
    xproto::CreateWindowValues [] [] {
        background_pixmap background_pixel border_pixmap border_pixel bit_gravity win_gravity backing_store
        backing_planes backing_pixel override_redirect save_under event_mask do_not_propogate_mask colormap
        cursor
    };
    xproto::DeleteProperty [] [] { window property };
    xproto::DestroyWindow [] [] { window };
    xproto::GetAtomName [] [] { atom };
    xproto::GetInputFocus [] [] {};
    xproto::GetProperty [] [] { delete window property type_ long_offset long_length };
    xproto::GetSelectionOwner [] [] { selection };
    xproto::InternAtom ['_] ['_] { only_if_exists name };
    xproto::KillClient [] [] { resource };
    xproto::MapWindow [] [] { window };
    xproto::QueryExtension ['_] ['_] { name };
    xproto::SendEvent [] ['_] { propagate destination event_mask event };
    xproto::SetInputFocus [] [] { revert_to focus time };
    xproto::SetSelectionOwner [] [] { owner selection time };
    xproto::SetupRequest ['_] [] {
        byte_order protocol_major_version protocol_minor_version authorization_protocol_name
        authorization_protocol_data
    };
    xproto::UnmapWindow [] [] { window };
}

/// Its data is as long as its other values say.
impl<'p> Random<'p> for ours::xproto::ChangeProperty<'p> {
    fn random(from: &mut Source<'p>) -> Self {
        let format = [8, 16, 32][from.below(3)];
        let data_len = from.below(20) as u32;
        Self {
            mode: Random::random(from),
            window: Random::random(from),
            property: Random::random(from),
            type_: Random::random(from),
            format,
            data_len,
            data: from.bytes(data_len as usize * usize::from(format / 8)),
        }
    }
}

same! {
    composite::QueryVersionReply [] [] { major_version minor_version } not { sequence length };
    res::ClientIdValue [] [] { spec value } ours { length };
    res::QueryClientIdsReply [] [] { ids } not { sequence length };
    res::QueryVersionReply [] [] { server_major server_minor } not { sequence length };
    sync::AlarmNotify [] [] { kind alarm counter_value alarm_value timestamp state }
        not { response_type sequence };
    sync::InitializeReply [] [] { major_version minor_version } not { sequence length };
    xc_misc::GetVersionReply [] [] { server_major_version server_minor_version } not { sequence length };
    xc_misc::GetXidRangeReply [] [] { start_id count } not { sequence length };
    xfixes::QueryVersionReply [] [] { major_version minor_version } not { sequence length };
    xfixes::SelectionNotify [] [] { subtype window owner selection timestamp selection_timestamp }
        not { response_type sequence };
    xproto::ChangeProperty ['_] ['_] { mode window property type_ format data_len data };
    xproto::CirculateNotify [] [] { event window place } not { response_type sequence };
    xproto::ClientMessage [] [] { format window type_ data } not { response_type sequence };
    xproto::ConfigureNotify [] [] {
        event window above_sibling x y width height border_width override_redirect
    } not { response_type sequence };
    xproto::ConfigureRequest [] [] {
        stack_mode parent window sibling x y width height border_width value_mask
    } not { response_type sequence };
    xproto::CreateNotify [] [] { parent window x y width height border_width override_redirect }
        not { response_type sequence };
    xproto::Depth [] [] { depth visuals };
    xproto::DestroyNotify [] [] { event window } not { response_type sequence };
    xproto::Format [] [] { depth bits_per_pixel scanline_pad };
    xproto::GetAtomNameReply ['_] [] { name } not { sequence length };
    xproto::GetInputFocusReply [] [] { revert_to focus } not { sequence length };
    xproto::GetPropertyReply ['_] [] { format type_ bytes_after value_len value } not { sequence length };
    xproto::GetSelectionOwnerReply [] [] { owner } not { sequence length };
    xproto::InternAtomReply [] [] { atom } not { sequence length };
    xproto::KeymapNotify [] [] { keys } not { response_type };
    xproto::MapNotify [] [] { event window override_redirect } not { response_type sequence };
    xproto::MapRequest [] [] { parent window } not { response_type sequence };
    xproto::PropertyNotify [] [] { window atom time state } not { response_type sequence };
    xproto::QueryExtensionReply [] [] { present major_opcode first_event first_error }
        not { sequence length };
    xproto::ReparentNotify [] [] { event window parent x y override_redirect }
        not { response_type sequence };
    xproto::Screen [] [] {
        root default_colormap white_pixel black_pixel current_input_masks width_in_pixels height_in_pixels
        width_in_millimeters height_in_millimeters min_installed_maps max_installed_maps root_visual
        backing_stores save_unders root_depth allowed_depths
    };
    xproto::SelectionClear [] [] { time owner selection } not { response_type sequence };
    xproto::SelectionNotify [] [] { time requestor selection target property }
        not { response_type sequence };
    xproto::SelectionRequest [] [] { time owner requestor selection target property }
        not { response_type sequence };
    xproto::Setup ['_] [] {
        status protocol_major_version protocol_minor_version length release_number resource_id_base
        resource_id_mask motion_buffer_size maximum_request_length image_byte_order bitmap_format_bit_order
        bitmap_format_scanline_unit bitmap_format_scanline_pad min_keycode max_keycode vendor pixmap_formats
        roots
    };
    xproto::SetupAuthenticate ['_] [] { status reason } ours { length };
    xproto::SetupFailed ['_] [] { status protocol_major_version protocol_minor_version length reason };
    xproto::UnmapNotify [] [] { event window from_configure } not { response_type sequence };
    xproto::Visualtype [] [] {
        visual_id class bits_per_rgb_value colormap_entries red_mask green_mask blue_mask
    };
}

/// x11rb has one type for the two events.
impl Same<theirs::xproto::CirculateRequest> for ours::xproto::CirculateRequest {
    fn same(&self, theirs: &theirs::xproto::CirculateRequest) -> bool {
        let Self {
            event,
            window,
            place,
        } = *self;
        ours::xproto::CirculateNotify {
            event,
            window,
            place,
        }
        .same(theirs)
    }
}
