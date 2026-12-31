//! What reading the documents of a look gives, and the tokens that its themes lack.

use super::{Erased, Rule, Theme};
use crate::document::{DocumentError, Fault};
use crate::problem::Problem;

/// What an interface is styled with: its rules, and the tokens that the themes lacked.
pub(crate) struct Styling {
    /// The rules of the style sheets, their themes' values in them.
    pub(crate) rules: Vec<Rule>,
    /// The tokens that the themes do not give, which took their fallbacks: the colors of the prompt and
    /// the mark that they give without giving them all, then those that they lack, in the order
    /// declared. None where there is no theme: an interface without one is drawn in the fallbacks by
    /// choice.
    pub(crate) lacking: Vec<Lacking>,
}

#[cfg(test)]
impl Styling {
    /// The names of the tokens that the themes lack, as the fixtures write them.
    pub(crate) fn lacking_names(&self) -> Vec<&'static str> {
        self.lacking.iter().map(|each| each.token.name).collect()
    }
}

/// A token that took its fallback, the themes giving none that counts.
pub(crate) struct Lacking {
    pub(crate) token: Erased,
    /// Whether the themes give it, a color of the prompt and the mark, without giving the others.
    pub(super) left: bool,
    /// Where a theme gives it, or else the block where one would: the theme's place in the stack, and
    /// the byte.
    pub(super) place: Option<(usize, usize)>,
}

impl Lacking {
    /// What is wrong, in the one of `themes` that is to give it.
    pub(crate) fn problem(&self, themes: &[Theme]) -> Problem {
        let (name, kind) = (self.token.name, self.token.kind.name());
        let fault = if self.left {
            Fault::new(
                format!(
                    "the themes give `{name}` and not every color of the prompt and the mark: the \
                     fallback of each is taken, so that they stay legible together"
                ),
                "give them all, or none",
            )
        } else {
            Fault::new(
                format!("no theme gives the token `{name}`, a {kind}: its fallback is taken"),
                format!("give `{name}` a value in the block `{kind}`"),
            )
        };
        // Without a block for it, at the start of the theme that goes over the others.
        let (theme, offset) = self
            .place
            .unwrap_or_else(|| (themes.len().saturating_sub(1), 0));
        match themes.get(theme) {
            Some(theme) => DocumentError::at(&theme.name, &theme.text, offset, fault).into(),
            None => Problem::new(fault),
        }
    }
}
