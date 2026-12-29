//! The texts that a request carries: what its library and the protocol refuse, taken out.

/// The longest name that the protocol carries here, in bytes: libwayland ends the connection at a
/// message of more than 4096, its header and the text's own length and end included.
const LONGEST_NAME: usize = 4000;

/// `name`, a window's title or its application's, as a request carries it: [`without_nul`], and cut
/// after the last whole character within [`LONGEST_NAME`] bytes, since a longer one would end the
/// program.
pub(super) fn named(name: &str) -> String {
    let mut end = name.len().min(LONGEST_NAME);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    without_nul(&name[..end])
}

/// `text` as a request carries it: its library panics at a NUL, where the protocol's texts end. A
/// space takes its place, as many bytes.
pub(super) fn without_nul(text: &str) -> String {
    text.replace('\0', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_too_long_for_a_message_is_cut_between_characters() {
        assert_eq!(named("a\0b"), "a b");
        let title = named(&format!("a{}", "é".repeat(5000)));
        assert_eq!(title.len(), LONGEST_NAME - 1, "not half of one");
        assert!(title.ends_with('é'));
        assert_eq!(named(&"a".repeat(LONGEST_NAME)).len(), LONGEST_NAME);
    }
}
