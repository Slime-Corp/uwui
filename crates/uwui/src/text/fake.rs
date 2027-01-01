//! The fake language that tests show an interface in, `en-XA`: its messages in letters with accents, longer and
//! between brackets, so that a text that is no message, and one that has no room, show.

/// What a message starts and ends with. A word joiner, which draws nothing and where no line breaks, tells them from
/// the brackets of a string that is no message.
const START: &str = "[\u{2060}";
const END: &str = "\u{2060}]";

/// The words that a message is made longer with, which a layout breaks as it does any others.
const WORDS: &str = "one two three four five six seven eight nine ten ";

/// `letter` as the language writes it: still read by a person, and drawn by any font of a Latin alphabet.
pub(super) fn changed(letter: char) -> char {
    let plain = "AEIOUYCNaeiouycn";
    let accented = "ÁÉÍÓÚÝÇÑáéíóúýçñ";
    let place = plain.chars().position(|plain| plain == letter);
    place
        .and_then(|place| accented.chars().nth(place))
        .unwrap_or(letter)
}

/// `text`, a message whose letters are changed, as long as its longest translation may be: twice as long up to
/// ten characters, by three fifths up to thirty, by two fifths beyond, a short text being the one that grows most
/// from one language to another.
pub(super) fn longer(text: &str) -> String {
    let length = text.chars().count();
    let more = match length {
        0 => return String::new(),
        1..=10 => length,
        11..=30 => (length * 3).div_ceil(5),
        _ => (length * 2).div_ceil(5),
    };
    let words: String = WORDS.chars().cycle().take(more).collect();
    format!("{START}{text} {}{END}", words.trim_end())
}

/// Whether `text` is one message as the language writes it, which may hold others: no string, nor several put
/// together.
pub fn is_message(text: &str) -> bool {
    let mut left = text;
    // How many messages are open.
    let mut depth = 0;
    loop {
        if let Some(after) = left.strip_prefix(START) {
            (left, depth) = (after, depth + 1);
        } else if depth == 0 {
            return false;
        } else if let Some(after) = left.strip_prefix(END) {
            (left, depth) = (after, depth - 1);
            if depth == 0 {
                return left.is_empty();
            }
        } else {
            let mut characters = left.chars();
            if characters.next().is_none() {
                return false;
            }
            left = characters.as_str();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{changed, is_message, longer};

    #[test]
    fn a_text_is_as_long_as_its_longest_translation_may_be() {
        for (length, least) in [(1, 2), (4, 8), (10, 20), (11, 18), (30, 48), (100, 140)] {
            let text = longer(&"x".repeat(length));
            let counted = text.chars().count();
            assert!((least..least + 6).contains(&counted), "{length}: {text}");
        }
        assert_eq!(longer(""), "");
        let save = longer("Save");
        assert!(is_message(&save), "{save}");
        assert!(
            is_message(&longer(&format!("Undo {save} now"))),
            "one within"
        );
        for none in [
            "",
            "Save",
            "[Save]",
            &format!("{save} or {save}"),
            &format!("{save}."),
            &save[..save.len() - 1],
        ] {
            assert!(!is_message(none), "{none}");
        }
        assert_eq!(
            "Cañon 7".chars().map(changed).collect::<String>(),
            "Çáñóñ 7"
        );
    }
}
