//! The path that a `file://` address names.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

/// The path that `uri` names on this computer, absolute; none for any other address, or one badly written.
///
/// It reads `file:///…`, the one form that the desktops write, and `file://localhost/…`, not every form that
/// [RFC 8089](https://www.rfc-editor.org/rfc/rfc8089) allows.
///
/// A name is bytes, which need not be text. A `/` or a zero written as `%2F` and `%00` is refused: no name holds one.
pub(super) fn path(uri: &str) -> Option<PathBuf> {
    let rest = strip_scheme(uri)?;
    let path = rest
        .strip_prefix("localhost/")
        .or_else(|| rest.strip_prefix('/'))?;
    let mut bytes = vec![b'/'];
    let mut left = path.bytes();
    while let Some(byte) = left.next() {
        bytes.push(match byte {
            b'%' => match digit(left.next()?)? * 16 + digit(left.next()?)? {
                0 | b'/' => return None,
                named => named,
            },
            // What follows would be no part of the path; and no address holds a zero.
            b'?' | b'#' | 0 => return None,
            other => other,
        });
    }
    Some(PathBuf::from(OsString::from_vec(bytes)))
}

/// What follows `file://`, whose letters may be capitals.
fn strip_scheme(uri: &str) -> Option<&str> {
    const SCHEME: &str = "file://";
    let scheme = uri.get(..SCHEME.len())?;
    scheme
        .eq_ignore_ascii_case(SCHEME)
        .then(|| &uri[SCHEME.len()..])
}

fn digit(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use super::*;

    #[test]
    fn a_files_address_gives_its_path_whatever_its_bytes() {
        for (uri, expected) in [
            ("file:///tmp/a.txt", &b"/tmp/a.txt"[..]),
            ("file://localhost/tmp/a.txt", b"/tmp/a.txt"),
            ("FILE:///tmp/a%20b", b"/tmp/a b"),
            ("file:///tmp/%C3%A9t%c3%a9", "/tmp/été".as_bytes()),
            ("file:///tmp/%ff%fe", b"/tmp/\xff\xfe"),
            ("file:///tmp/100%25%3F%23", b"/tmp/100%?#"),
            ("file:///", b"/"),
        ] {
            let expected = Path::new(OsStr::from_bytes(expected));
            assert_eq!(path(uri).as_deref(), Some(expected), "{uri}");
        }
    }

    #[test]
    fn what_names_no_file_of_this_computer_is_refused() {
        for uri in [
            "",
            "file:",
            "file://",
            "file:/tmp/a",
            "file://tmp",
            "/tmp/a",
            "https://example.org/a",
            "file://server/share/a",
            "file:///tmp/a%00.txt",
            "file:///tmp%2Fa",
            "file:///tmp/a%2",
            "file:///tmp/a%",
            "file:///tmp/a%zz",
            "file:///tmp/a%+1",
            "file:///tmp/a?b",
            "file:///tmp/a#b",
            "file:///tmp/a\0",
            "é",
            "file:/é",
        ] {
            assert_eq!(path(uri), None, "{uri:?}");
        }
    }
}
