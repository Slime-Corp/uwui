//! The names of the descriptions, as Rust writes them.

/// The words of a name: `GetXIDRange` is `get`, `xid`, `range`.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in name.split('_').filter(|part| !part.is_empty()) {
        let letters: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (at, &letter) in letters.iter().enumerate() {
            let after_small = at > 0 && !letters[at - 1].is_uppercase();
            let before_small = letters.get(at + 1).is_some_and(|next| next.is_lowercase());
            let starts = letter.is_uppercase() && at > 0 && (after_small || before_small);
            if starts {
                words.push(std::mem::take(&mut word));
            }
            word.extend(letter.to_lowercase());
        }
        words.push(word);
    }
    words
}

/// A type's name: `ClientIdSpec`, `Int64` for `INT64`.
pub(crate) fn camel(name: &str) -> String {
    let mut camel = String::new();
    for word in words(name) {
        let mut letters = word.chars();
        camel.extend(letters.next().map(|first| first.to_ascii_uppercase()));
        camel.push_str(letters.as_str());
    }
    camel
}

/// A member's or a module's name: `value_type` for `valueType`.
pub(crate) fn snake(name: &str) -> String {
    let name = words(name).join("_");
    // `syn`'s and the reference's list of the words that Rust keeps, those that a description may use.
    const KEPT: [&str; 14] = [
        "as", "box", "break", "const", "do", "enum", "final", "in", "loop", "match", "mod", "move",
        "ref", "type",
    ];
    if KEPT.contains(&&*name) {
        name + "_"
    } else {
        name
    }
}

/// A constant's name: `SUBSTRUCTURE_NOTIFY` for `SubstructureNotify`.
pub(crate) fn capitals(name: &str) -> String {
    let name = words(name).join("_").to_uppercase();
    // `2.0` and its like start by a digit.
    if name.starts_with(|first: char| first.is_ascii_digit()) {
        format!("_{name}")
    } else {
        name
    }
}

/// Whether Rust takes this as a name, once written by the functions above.
pub(crate) fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
        && !name.starts_with(|first: char| first.is_ascii_digit())
        && name.chars().any(|letter| letter != '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_descriptions_become_rust_s() {
        for (name, as_type, as_member, as_constant) in [
            (
                "GetXIDRange",
                "GetXidRange",
                "get_xid_range",
                "GET_XID_RANGE",
            ),
            ("INT64", "Int64", "int64", "INT64"),
            ("VISUALTYPE", "Visualtype", "visualtype", "VISUALTYPE"),
            ("valueType", "ValueType", "value_type", "VALUE_TYPE"),
            ("WM_NAME", "WmName", "wm_name", "WM_NAME"),
            (
                "LocalClientPID",
                "LocalClientPid",
                "local_client_pid",
                "LOCAL_CLIENT_PID",
            ),
            ("type", "Type", "type_", "TYPE"),
        ] {
            assert_eq!(camel(name), as_type);
            assert_eq!(snake(name), as_member);
            assert_eq!(capitals(name), as_constant);
        }
        assert!(is_name("x"));
        for name in ["", "_", "8bit", "a b", "a\"", "é"] {
            assert!(!is_name(name), "{name:?}");
        }
    }
}
