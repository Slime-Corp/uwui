//! What a text or a value says once its references and its ends of lines are translated.

use std::borrow::Cow;

use crate::chars;

/// The character that a reference such as `&amp;` or `&#xe9;` stands for, and its length. `text`
/// starts at its `&`.
pub(crate) fn reference(text: &str) -> Result<(char, usize), &'static str> {
    // The longest that is right, `&#x10ffff;`, may have zeros ahead: they are read, however many.
    let end = text[1..]
        .find(|character: char| !character.is_ascii_alphanumeric() && character != '#')
        .map(|end| end + 1)
        .filter(|end| text[*end..].starts_with(';'))
        .ok_or("a `&` that starts no reference: it is written `&amp;`")?;
    let name = &text[1..end];
    let number = match name.strip_prefix('#') {
        Some(number) => match number.strip_prefix('x') {
            Some(number) => code(number, 16),
            None => code(number, 10),
        },
        None => match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => return Err("an entity that XML does not define"),
        },
    };
    let character = number.ok_or("a reference to no character of XML's")?;
    Ok((character, end + 1))
}

fn code(number: &str, radix: u32) -> Option<char> {
    // `from_str_radix` takes a sign, which the caller lets through none of.
    u32::from_str_radix(number, radix)
        .ok()
        .and_then(char::from_u32)
        .filter(|character| chars::is_allowed(*character))
}

/// An attribute's value: a reader of XML gives each end of line and tabulation as a space.
pub(crate) fn of_attribute(raw: &str) -> Cow<'_, str> {
    translated(raw, &['&', '\t', '\r', '\n'], " ")
}

pub(crate) fn of_text(raw: &str) -> Cow<'_, str> {
    translated(raw, &['&', '\r'], "\n")
}

pub(crate) fn of_character_data(raw: &str) -> Cow<'_, str> {
    translated(raw, &['\r'], "\n")
}

/// `raw`, in which each of `special` is translated: a reference by its character, `\r\n` and the
/// others by `space`.
fn translated<'t>(raw: &'t str, special: &[char], space: &str) -> Cow<'t, str> {
    let Some(first) = raw.find(special) else {
        return Cow::Borrowed(raw);
    };
    let mut whole = String::with_capacity(raw.len());
    let (before, mut rest) = raw.split_at(first);
    whole.push_str(before);
    while let Some(character) = rest.chars().next() {
        let length = if character == '&' {
            let (character, length) = reference(rest).expect("checked as the document was read");
            whole.push(character);
            length
        } else {
            whole.push_str(space);
            if rest.starts_with("\r\n") { 2 } else { 1 }
        };
        rest = &rest[length..];
        let plain = rest.find(special).unwrap_or(rest.len());
        whole.push_str(&rest[..plain]);
        rest = &rest[plain..];
    }
    Cow::Owned(whole)
}
