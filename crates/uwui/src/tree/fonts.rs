//! The fonts of an interface: more registered after its first frame, and which elements write a text.

use super::{ElementId, Fonts, Kind, Node, TEXT_CACHE_BUDGET, TextCache, Ui};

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

    /// The node of `id` beside the interface's fonts and laid-out texts, borrowed apart, so that
    /// its text is laid out without being copied.
    pub(crate) fn node_and_texts(
        &mut self,
        id: ElementId,
    ) -> Option<(&Node, &mut Fonts, &mut TextCache)> {
        let slot = self.slots.get(id.index as usize)?;
        let node = (slot.generation == id.generation)
            .then_some(slot.node.as_ref())
            .flatten()?;
        Some((node, &mut self.fonts, &mut self.texts))
    }

    /// Styles, lays out and draws every element again where fonts were registered since the last frame.
    pub(super) fn settle_fonts(&mut self) {
        if !self.fonts.take_added() {
            return;
        }
        self.problems.fonts_changed();
        self.texts = TextCache::new(TEXT_CACHE_BUDGET);
        for node in self.slots.iter_mut().filter_map(|slot| slot.node.as_mut()) {
            node.long = None;
        }
        self.style_all_again();
        self.behaviours_ask_again();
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

/// Whether an element of the kind `before`, become `after`, writes a text where there was none: it is
/// styled again, and told of the fonts that it lacks.
pub(super) fn writes_from_now(before: &Kind, after: &Kind) -> bool {
    before.is_textless() && !after.is_textless()
}
