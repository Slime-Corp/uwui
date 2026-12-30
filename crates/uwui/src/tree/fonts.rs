//! The fonts of an interface: more registered after its first frame, and which elements write a text.

use super::{Element, Fonts, Kind, TEXT_CACHE_BUDGET, TextCache, Ui};

impl Ui {
    /// The fonts that its texts are laid out with, which the program that draws its display list
    /// rasterizes them with.
    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// The fonts, to register more, never to put others in their place: who draws keeps their glyphs.
    /// The next frame then lays every text out again: one whose fonts were not there may show now.
    pub fn fonts_mut(&mut self) -> &mut Fonts {
        &mut self.fonts
    }

    /// Styles, lays out and draws every element again where fonts were registered since the last frame.
    pub(super) fn settle_fonts(&mut self) {
        if !self.fonts.take_added() {
            return;
        }
        self.problems.fonts_changed();
        self.texts = TextCache::new(TEXT_CACHE_BUDGET);
        self.style_all_again();
        for root in self.roots.clone() {
            self.mark_all(root);
            // A reader is told where each character of a field lies.
            self.mark_meaning_below(root);
        }
    }
}

impl Kind {
    /// Whether it writes no text, its own being empty, as a button of an image alone. A field always
    /// writes one: the person's.
    pub(super) fn is_textless(&self) -> bool {
        match self {
            Self::Label(text)
            | Self::Button { label: text }
            | Self::CheckBox { label: text, .. }
            | Self::ToggleButton { label: text, .. }
            | Self::Section { title: text, .. }
            | Self::FloatingPanel { title: text, .. }
            | Self::Segment { title: text }
            | Self::Tab {
                title: text,
                count: None,
            } => text.is_empty(),
            Self::MenuItem {
                label, shortcut, ..
            } => label.is_empty() && shortcut.is_empty(),
            _ => false,
        }
    }
}

/// Whether `after`, built over `before`, is styled again: its own style is another, or it writes a text
/// where there was none, and is told of the fonts that it lacks.
pub(super) fn styles_again(before: &Element, after: &Element) -> bool {
    before.style != after.style || (before.kind.is_textless() && !after.kind.is_textless())
}
