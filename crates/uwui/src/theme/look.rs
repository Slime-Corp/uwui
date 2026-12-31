//! What dresses an interface, as one value.

use std::fmt;
use std::sync::Arc;

use super::{StyleSheet, Theme, TokenError, Tokens};
use crate::behaviour::{KindError, KindSpec, Parts};
use crate::document::DocumentErrors;
use crate::preferences::{ColorScheme, Contrast, Preferences};
use crate::text::{FontError, Fonts};

/// What dresses a whole interface, as one value: its fonts, that of its icons among them, the kinds and the
/// tokens that it names, its themes, its style sheets, and the pieces that draw the widgets of a kind in place
/// of their crate's. An interface takes it by [`Ui::set_look`](crate::tree::Ui::set_look), a program gives it to
/// the host that starts it.
///
/// Its themes stack: those of every scheme first, then those of the scheme, light or dark, that the person
/// prefers, or of the first that the look gives where they prefer none or it has not that one, then, for whoever
/// wants more contrast, those that it gives for that scheme. What the person prefers changes as the interface
/// runs, and the look with it; a density is a theme that the program adds, and gives the look again to change.
///
/// ```
/// use uwui::preferences::ColorScheme;
/// use uwui::theme::{Look, StyleSheet, Theme};
///
/// let look = Look::new()
///     .theme(Theme::from_text("base", "length { space 8; }"))
///     .theme_in(ColorScheme::Dark, Theme::from_text("dark", "color { panel \"#101014\"; }"))
///     .theme_in(ColorScheme::Light, Theme::from_text("light", "color { panel \"#f4f4f8\"; }"))
///     .sheet(StyleSheet::from_text(
///         "app",
///         "panel { select kind=Container { classes panel; }; paint background=$panel; }",
///     ));
/// let ui = uwui::tree::Ui::in_look(look)?;
/// # Ok::<(), uwui::theme::LookError>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Look {
    system_fonts: bool,
    pub(crate) fonts: Vec<FontFile>,
    pub(crate) kinds: Vec<&'static KindSpec>,
    pub(crate) tokens: Vec<Tokens>,
    pub(crate) parts: Vec<&'static Parts>,
    pub(crate) sheets: Vec<StyleSheet>,
    themes: Vec<Theme>,
    /// Those that it gives, in the order that it first names them.
    schemes: Vec<Scheme>,
}

/// What a look gives for a light or a dark interface.
#[derive(Clone, Debug)]
struct Scheme {
    scheme: ColorScheme,
    themes: Vec<Theme>,
    more_contrast: Vec<Theme>,
}

/// Which of the values that a look holds an interface shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Variant {
    /// Its place among those that the look gives; none where it gives none.
    scheme: Option<usize>,
    more_contrast: bool,
}

/// The bytes of a font.
#[derive(Clone)]
pub(crate) struct FontFile(pub(crate) Arc<dyn AsRef<[u8]> + Send + Sync>);

impl fmt::Debug for FontFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FontFile({} bytes)", (*self.0).as_ref().len())
    }
}

impl Look {
    /// A look that says nothing: an interface in it draws in the core's roles.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The look, whose texts fall back on the system's fonts for what its own do not cover
    /// ([`Fonts::with_system_fonts`]). An interface reads it as it is [made](crate::tree::Ui::in_look).
    #[must_use]
    pub fn with_system_fonts(mut self) -> Self {
        self.system_fonts = true;
        self
    }

    /// The look, with the font that `bytes` hold, or their collection of fonts.
    #[must_use]
    pub fn font(mut self, bytes: impl AsRef<[u8]> + Send + Sync + 'static) -> Self {
        self.fonts.push(FontFile(Arc::new(bytes)));
        self
    }

    /// The look, whose sheets, and the program's, may name `kinds`: a crate's kinds of widgets,
    /// `uwui_components::KINDS` ([`Ui::declare_kinds`](crate::tree::Ui::declare_kinds)).
    #[must_use]
    pub fn kinds(mut self, kinds: &[&'static KindSpec]) -> Self {
        self.kinds.extend(kinds);
        self
    }

    /// The look, whose themes give their values to `tokens`, a crate's list
    /// ([`Ui::declare_tokens`](crate::tree::Ui::declare_tokens)).
    #[must_use]
    pub fn tokens(mut self, tokens: Tokens) -> Self {
        self.tokens.push(tokens);
        self
    }

    /// The look, `parts` drawing the widgets of their kind, which its sheets then name: whole, in place of those
    /// that their crate draws or that the look gave before.
    #[must_use]
    pub fn parts(mut self, parts: &'static Parts) -> Self {
        self.parts.push(parts);
        self
    }

    /// The look, with `sheet` after its others: of two rules that set a field, the later wins.
    #[must_use]
    pub fn sheet(mut self, sheet: StyleSheet) -> Self {
        self.sheets.push(sheet);
        self
    }

    /// The look, with `theme` over those that it gives for every scheme.
    #[must_use]
    pub fn theme(mut self, theme: Theme) -> Self {
        self.themes.push(theme);
        self
    }

    /// The look, with `theme` over those that it gives for `scheme`.
    #[must_use]
    pub fn theme_in(mut self, scheme: ColorScheme, theme: Theme) -> Self {
        self.scheme(scheme).themes.push(theme);
        self
    }

    /// The look, with `theme` over those that it gives for `scheme` to whoever wants more contrast.
    #[must_use]
    pub fn theme_of_more_contrast(mut self, scheme: ColorScheme, theme: Theme) -> Self {
        self.scheme(scheme).more_contrast.push(theme);
        self
    }

    fn scheme(&mut self, scheme: ColorScheme) -> &mut Scheme {
        let given = self.schemes.iter().position(|each| each.scheme == scheme);
        let at = given.unwrap_or_else(|| {
            self.schemes.push(Scheme {
                scheme,
                themes: Vec::new(),
                more_contrast: Vec::new(),
            });
            self.schemes.len() - 1
        });
        &mut self.schemes[at]
    }

    /// The fonts that an interface in it begins with, none of its own yet.
    pub(crate) fn new_fonts(&self) -> Fonts {
        if self.system_fonts {
            Fonts::with_system_fonts()
        } else {
            Fonts::new()
        }
    }

    /// Those of its values that are not the same.
    pub(crate) fn variants(&self) -> Vec<Variant> {
        if self.schemes.is_empty() {
            return vec![Variant::default()];
        }
        let each = self.schemes.iter().enumerate().flat_map(|(at, scheme)| {
            let variant = |more_contrast| Variant {
                scheme: Some(at),
                more_contrast,
            };
            let more = (!scheme.more_contrast.is_empty()).then(|| variant(true));
            std::iter::once(variant(false)).chain(more)
        });
        each.collect()
    }

    /// Which of [its values](Self::variants) the person's `preferences` choose.
    pub(crate) fn variant(&self, preferences: &Preferences) -> Variant {
        let preferred = preferences.color_scheme.and_then(|preferred| {
            let mut given = self.schemes.iter();
            given.position(|each| each.scheme == preferred)
        });
        let first = (!self.schemes.is_empty()).then_some(0);
        let scheme = preferred.or(first);
        let more = scheme.is_some_and(|at| !self.schemes[at].more_contrast.is_empty());
        Variant {
            scheme,
            more_contrast: more && preferences.contrast == Some(Contrast::More),
        }
    }

    /// Its themes for `variant`, stacked.
    pub(crate) fn themes_of(&self, variant: Variant) -> impl Iterator<Item = &Theme> {
        let scheme = variant.scheme.map(|at| &self.schemes[at]);
        let themes = scheme.into_iter().flat_map(|scheme| &scheme.themes);
        let more = scheme.filter(|_| variant.more_contrast);
        let more = more.into_iter().flat_map(|scheme| &scheme.more_contrast);
        self.themes.iter().chain(themes).chain(more)
    }
}

/// Why an interface refuses a look ([`Ui::set_look`](crate::tree::Ui::set_look)).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LookError {
    /// Its style sheets or its themes do not read, each fault at its line: for one scheme at least, whatever the
    /// person prefers now.
    #[error(transparent)]
    Documents(#[from] DocumentErrors),
    /// Two of its kinds have one name, or one has that of a kind declared before.
    #[error(transparent)]
    Kinds(#[from] KindError),
    /// A list of its tokens is refused.
    #[error(transparent)]
    Tokens(#[from] TokenError),
    /// One of its fonts holds none.
    #[error(transparent)]
    Font(#[from] FontError),
}
