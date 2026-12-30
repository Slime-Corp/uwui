//! The numbers that have a name.

use x11rb_protocol::protocol::{sync, xfixes, xproto};

use crate::pairs::Same;
use crate::{ours, theirs};

#[test]
fn every_named_number_is_x11rbs() {
    macro_rules! enumerations {
        ($($module:ident::$name:ident: $($value:ident)*,)*) => {$($(
            let ours = ours::$module::$name::$value;
            assert!(ours.same(&theirs::$module::$name::$value), "{ours:?}");
        )*)*};
    }
    every_enumeration!(enumerations);

    macro_rules! modules {
        ($($module:ident::$name:ident: $($value:ident)*,)*) => {$($(
            let ours = ours::$module::$name::$value;
            assert_eq!(ours, u32::from(theirs::$module::$name::$value), stringify!($name::$value));
        )*)*};
    }
    every_module!(modules);
}

#[test]
fn every_error_has_x11rbs_number() {
    macro_rules! same {
        ($($module:ident: $($error:ident = $theirs:ident)*;)*) => {$($(
            assert_eq!(ours::$module::error::$error, $module::$theirs);
        )*)*};
    }
    same! {
        sync: COUNTER = COUNTER_ERROR ALARM = ALARM_ERROR;
        xfixes: BAD_REGION = BAD_REGION_ERROR;
        xproto: REQUEST = REQUEST_ERROR VALUE = VALUE_ERROR WINDOW = WINDOW_ERROR PIXMAP = PIXMAP_ERROR
            ATOM = ATOM_ERROR CURSOR = CURSOR_ERROR FONT = FONT_ERROR MATCH = MATCH_ERROR
            DRAWABLE = DRAWABLE_ERROR ACCESS = ACCESS_ERROR ALLOC = ALLOC_ERROR COLORMAP = COLORMAP_ERROR
            G_CONTEXT = G_CONTEXT_ERROR ID_CHOICE = ID_CHOICE_ERROR NAME = NAME_ERROR LENGTH = LENGTH_ERROR
            IMPLEMENTATION = IMPLEMENTATION_ERROR;
    }
}
