//! The name by which a system knows a program.

use std::fmt;

/// The longest that every system takes: Windows' AppUserModelID.
const LONGEST: usize = 128;

/// The name by which a system knows a program: `org.example.Notes`.
///
/// It is the name of the program's desktop file on Linux, without `.desktop`, and the one that its windows give as their
/// application's. It stays the same from one version to the next. A program tried beside the one that the person uses takes
/// another: `org.example.Notes.Trial`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Identity(String);

impl Identity {
    /// The identity that `name` writes: two elements at least, parted by dots, each of letters without accents, digits
    /// and `_`, none beginning with a digit; `-` in the last alone; 128 characters at most.
    ///
    /// # Errors
    ///
    /// When it breaks one of these rules, which a system would refuse later without a word.
    pub fn new(name: impl Into<String>) -> Result<Self, IdentityError> {
        let name = name.into();
        let known = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        // Counted from the last, in which alone the portals take a `-`.
        let good = |(place, element): (usize, &str)| {
            element
                .bytes()
                .all(|byte| known(byte) || (byte == b'-' && place == 0))
                && element
                    .bytes()
                    .next()
                    .is_some_and(|first| !first.is_ascii_digit())
        };
        if name.len() <= LONGEST && name.contains('.') && name.rsplit('.').enumerate().all(good) {
            Ok(Self(name))
        } else {
            Err(IdentityError { name })
        }
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A name that is no [`Identity`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "{name:?} names no program for every system: write two elements at least, parted by dots, of letters without accents, \
     digits and `_`, none beginning with a digit, `-` in the last alone, 128 characters at most, as `org.example.Notes`"
)]
pub struct IdentityError {
    name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_a_system_would_refuse_is_refused_here() {
        let long = format!("org.{}", "a".repeat(LONGEST - 4));
        for good in ["org.example.Notes", "a.b", "_x.y-z", &long] {
            assert_eq!(Identity::new(good).expect(good).as_str(), good);
        }
        for bad in [
            "",
            "notes",
            ".",
            "org.",
            ".org",
            "org..notes",
            "org.7zip",
            "org.my-example.Notes",
            "a-b.c.a-b",
            "org.example.My Notes",
            "org.example.Écrits",
            "org/example.Notes",
            "org.example\0.Notes",
            &format!("{long}a"),
        ] {
            assert!(Identity::new(bad).is_err(), "{bad:?}");
        }
    }
}
