//! What lets a window come to the front for a reason from outside.

use std::fmt;

/// Longer than any that a desktop makes, and far below what a message to a Wayland compositor holds.
const LONGEST: usize = 1024;

/// What the system gives beside a reason from outside the program, a notification pressed or another start of it, which lets one
/// of its windows come to the front though another program has the keyboard.
///
/// A program hands it to its host, uwui's desktop one by `Window::bring_to_front_with`, and never reads it. It is good for one
/// window, for a few seconds.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ActivationToken(Option<String>);

impl ActivationToken {
    /// The token that `text` writes, as it came from outside: on Linux, an `xdg_activation_v1` token or X11's identifier of a
    /// start. One that no desktop makes, empty, of more than 1024 bytes or with a control character, is [`none`](Self::none).
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let good = !text.is_empty() && text.len() <= LONGEST && !text.contains(char::is_control);
        Self(good.then_some(text))
    }

    /// A reason that came without a token: always on Windows, where the right to come to the front is the program's own, lent
    /// by another or taken before it is told the reason.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// Its text, for the host that gives it to the system.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl fmt::Debug for ActivationToken {
    /// Not its text, with which another program could come to the front.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() {
            "ActivationToken(..)"
        } else {
            "ActivationToken(none)"
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_that_no_desktop_makes_is_none() {
        for good in [
            "6f1c-42",
            "launcher/notes/7-0-host_TIME1234",
            &"a".repeat(LONGEST),
        ] {
            assert_eq!(ActivationToken::new(good).text(), Some(good));
        }
        for bad in ["", "a\0b", "a\nb", &"a".repeat(LONGEST + 1)] {
            assert_eq!(
                ActivationToken::new(bad),
                ActivationToken::none(),
                "{bad:?}"
            );
        }
        let shown = format!("{:?}", ActivationToken::new("secret"));
        assert!(!shown.contains("secret"), "{shown}");
    }
}
