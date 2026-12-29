//! What a field holds of a text given: one line of it, or its first characters.

use crate::host::TextUnit;

/// Whether `character` always breaks a line, as Unicode's rules of line breaking say.
fn breaks_a_line(character: char) -> bool {
    matches!(character, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `text` as a field of one line holds it, whoever gives it: a space for each line break.
pub(crate) fn on_one_line(text: &str) -> String {
    text.replace(breaks_a_line, " ")
}

/// `text` as an input method writes it in a field: [`on_one_line`] in a field of one line.
pub(crate) fn written(text: &str, one_line: bool) -> String {
    if one_line {
        on_one_line(text)
    } else {
        text.to_owned()
    }
}

/// `text` as an input method composes it in a field: [`written`], but with as many bytes, spaces for
/// each byte of a line break, so that the method's places within it stay true.
pub(crate) fn composed(text: &str, one_line: bool) -> String {
    let mut held = String::with_capacity(text.len());
    for character in text.chars() {
        if one_line && breaks_a_line(character) {
            held.extend(std::iter::repeat_n(' ', character.len_utf8()));
        } else {
            held.push(character);
        }
    }
    held
}

/// How many bytes the characters of `characters` take, taken in their order while their units,
/// counted in `unit`, stay within `count`: never half a character.
pub(crate) fn whole_characters(
    characters: impl Iterator<Item = char>,
    count: usize,
    unit: TextUnit,
) -> usize {
    let mut counted = 0;
    let mut bytes = 0;
    for character in characters {
        counted += unit.of(character);
        if counted > count {
            break;
        }
        bytes += character.len_utf8();
    }
    bytes
}
