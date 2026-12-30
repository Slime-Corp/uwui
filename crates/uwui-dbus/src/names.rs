//! The specification's rules for the names and the paths that a message's header carries
//! ([Valid Names](https://dbus.freedesktop.org/doc/dbus-specification.html#message-protocol-names)).
//! A bus disconnects whoever sends a message that breaks them, and names come from other programs too,
//! which a program then calls: so each is checked before it is sent.
//!
//! Where a bus is looser than the specification, what it would take is refused, never the reverse. The
//! tests send the names at the edge of each rule to a real `dbus-daemon`.

/// The longest bus name, interface, member or error name, and the longest signature.
pub(crate) const MAX_NAME: usize = 255;

/// The object path that a bus keeps for itself: it disconnects whoever sends a message with it.
pub(crate) const LOCAL_PATH: &str = "/org/freedesktop/DBus/Local";

/// The interface that a bus keeps for itself, which it disconnects a sender for too.
pub(crate) const LOCAL_INTERFACE: &str = "org.freedesktop.DBus.Local";

/// Whether `name` is a bus name: a unique name, `:` then two elements or more, or a well-known name of two
/// elements or more, none beginning with a digit; each element one character or more of `[A-Za-z0-9_-]`,
/// joined by `.`. The error says what is wrong, as those of the checks below.
pub(crate) fn check_bus_name(name: &str) -> Result<(), &'static str> {
    check_length(name)?;
    let is_allowed = |byte: u8| is_name_byte(byte) || byte == b'-';
    match name.strip_prefix(':') {
        Some(elements) => check_elements(elements, is_allowed, true),
        None => check_elements(name, is_allowed, false),
    }
}

/// Whether `name` is an interface's or an error's name, whose rules are the same: two elements or more of
/// `[A-Za-z0-9_]`, joined by `.`, none empty or beginning with a digit.
pub(crate) fn check_interface_name(name: &str) -> Result<(), &'static str> {
    check_length(name)?;
    check_elements(name, is_name_byte, false)
}

/// Whether `name` is a method's or a signal's: one element of `[A-Za-z0-9_]`, not beginning with a digit.
pub(crate) fn check_member_name(name: &str) -> Result<(), &'static str> {
    check_length(name)?;
    check_element(name, is_name_byte, false)
}

/// Whether `path` is an object's: `/` alone, or elements of `[A-Za-z0-9_]`, each after a `/`. Its length has
/// no bound but the message's.
pub(crate) fn check_object_path(path: &str) -> Result<(), &'static str> {
    let Some(elements) = path.strip_prefix('/') else {
        return Err("it does not begin with '/'");
    };
    if elements.is_empty() {
        return Ok(());
    }
    elements
        .split('/')
        .try_for_each(|element| check_element(element, is_name_byte, true))
}

/// What an interface's, a member's or an error's name may hold, and an element of a path.
fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn check_length(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("it is empty");
    }
    if name.len() > MAX_NAME {
        return Err("it is longer than 255 bytes");
    }
    Ok(())
}

/// Whether `elements` are two or more, joined by `.`, each a valid element.
fn check_elements(
    elements: &str,
    is_allowed: impl Fn(u8) -> bool,
    digit_first: bool,
) -> Result<(), &'static str> {
    if !elements.contains('.') {
        return Err("it has one element, not two or more joined by '.'");
    }
    elements
        .split('.')
        .try_for_each(|element| check_element(element, &is_allowed, digit_first))
}

/// Whether `element` is one character or more that `is_allowed` takes, beginning with a digit only when
/// `digit_first`.
fn check_element(
    element: &str,
    is_allowed: impl Fn(u8) -> bool,
    digit_first: bool,
) -> Result<(), &'static str> {
    let Some(first) = element.bytes().next() else {
        return Err("it has an empty element");
    };
    if !digit_first && first.is_ascii_digit() {
        return Err("an element begins with a digit");
    }
    if !element.bytes().all(is_allowed) {
        return Err("it holds a character that no such name may hold");
    }
    Ok(())
}
