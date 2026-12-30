//! The numbers that have a name.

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
    macro_rules! errors {
        ($($module:ident: $($error:ident)*,)*) => {$($(
            assert_eq!(
                ours::$module::error::$error,
                theirs::$module::error::$error,
                stringify!($module::$error)
            );
        )*)*};
    }
    every_error!(errors);
}

#[test]
fn every_extension_has_x11rbs_name_and_version() {
    macro_rules! extensions {
        ($($module:ident,)*) => {$(
            let ours = &ours::$module::EXTENSION;
            assert_eq!(ours.name, theirs::$module::X11_EXTENSION_NAME);
            assert_eq!(ours.version, theirs::$module::X11_XML_VERSION);
        )*};
    }
    every_extension!(extensions);
}
