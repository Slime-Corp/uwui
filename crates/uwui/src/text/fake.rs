//! The fake language that tests show an interface in, `en-XA`: its messages in letters with accents, longer and
//! between brackets, so that a text that is no message, and one that has no room, show.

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
    format!("[{text} {}]", words.trim_end())
}

#[cfg(test)]
mod tests {
    use super::{changed, longer};

    #[test]
    fn a_text_is_as_long_as_its_longest_translation_may_be() {
        for (length, least) in [(1, 2), (4, 8), (10, 20), (11, 18), (30, 48), (100, 140)] {
            let text = longer(&"x".repeat(length));
            let counted = text.chars().count();
            assert!((least..least + 4).contains(&counted), "{length}: {text}");
        }
        assert_eq!(longer(""), "");
        assert_eq!(
            "Cañon 7".chars().map(changed).collect::<String>(),
            "Çáñóñ 7"
        );
    }
}
