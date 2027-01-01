//! A place in a text laid out, and a selection of it, moved as the keys and the pointer move a caret.

use std::ops::Range;

use super::layout::TextLayout;

/// A position in a text: between two characters, attached to the one that follows it,
/// downstream, or to the one before it, upstream. The two differ where the text's direction
/// changes, or at the end of a line that breaks within the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(
    clippy::exhaustive_structs,
    reason = "a place between two characters is an index and the side it holds to"
)]
pub struct TextPosition {
    /// The byte of the text before which the position is.
    pub index: usize,
    /// Which side the position is attached to.
    pub affinity: Affinity,
}

impl TextPosition {
    /// Before the byte `index`, attached to what follows it.
    pub(crate) fn at(index: usize) -> Self {
        Self {
            index,
            affinity: Affinity::Downstream,
        }
    }
}

/// The character that a [`TextPosition`] is attached to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(
    clippy::exhaustive_enums,
    reason = "a caret leans to the text before it or to the text after it"
)]
pub enum Affinity {
    /// The character that follows it.
    #[default]
    Downstream,
    /// The character before it.
    Upstream,
}

/// A selection of a text laid out, a caret where it is empty. It holds for the [`TextLayout`] that gave it: once
/// the text changed, [`TextLayout::select`] makes another from its bytes.
///
/// ```
/// use uwui::text::{Fonts, StyledText, TextBounds, TextMove, TextStyle};
///
/// let mut fonts = Fonts::new();
/// let families = fonts.register(std::fs::read("tests/fonts/NotoSans.ttf")?)?;
/// let style = TextStyle::new(families, 14.0);
/// let text = StyledText::new("Every panel", &style);
/// let layout = fonts.lay_out(text, 1.0, TextBounds::default());
/// // Shift, Ctrl and the right arrow.
/// let word = layout.moved(layout.select(0, 0), TextMove::WordRight, true);
/// assert_eq!(&layout.text()[word.range()], "Every");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSelection {
    anchor: TextPosition,
    focus: TextPosition,
    /// The x that moves from line to line keep, once one began.
    column: Option<f32>,
}

/// A move of a selection's caret ([`TextLayout::moved`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextMove {
    /// To the left by a character, as it is shown.
    Left,
    /// To the right by a character, as it is shown.
    Right,
    /// To the left by a word.
    WordLeft,
    /// To the right by a word.
    WordRight,
    /// To the line above, or to the start of the first.
    Up,
    /// To the line below, or to the end of the last.
    Down,
    /// To the line's start.
    LineStart,
    /// To the line's end.
    LineEnd,
    /// To the text's start.
    TextStart,
    /// To the text's end.
    TextEnd,
}

/// A piece of text beside a caret, in the order that it is read, which a key erases ([`TextLayout::beside`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextPiece {
    /// The characters before the caret that are drawn together, a letter and its marks.
    ClusterBefore,
    /// Those after it.
    ClusterAfter,
    /// Back to the start of the word, or of the one before.
    WordBefore,
    /// On to the start of the next word.
    WordAfter,
}

impl TextSelection {
    pub(super) fn new(anchor: TextPosition, focus: TextPosition) -> Self {
        Self {
            anchor,
            focus,
            column: None,
        }
    }

    /// Where it starts, the side that stays as it grows.
    pub fn anchor(&self) -> TextPosition {
        self.anchor
    }

    /// The caret, the side that moves.
    pub fn focus(&self) -> TextPosition {
        self.focus
    }

    /// The bytes that it holds, from the first to the last, whichever side is its caret.
    pub fn range(&self) -> Range<usize> {
        let (anchor, focus) = (self.anchor.index, self.focus.index);
        anchor.min(focus)..anchor.max(focus)
    }

    pub(super) fn column(&self) -> Option<f32> {
        self.column
    }

    /// The selection, its caret at `focus`, alone or, where it `extends`, with its anchor kept.
    pub(super) fn to(self, focus: TextPosition, extends: bool) -> Self {
        Self::new(if extends { self.anchor } else { focus }, focus)
    }

    /// The selection, whose next move from line to line goes to `column`.
    pub(super) fn keeping(mut self, column: f32) -> Self {
        self.column = Some(column);
        self
    }
}

impl TextLayout {
    /// The selection from the byte `anchor` to the byte `focus` of the text shown, each brought back to the start
    /// of the characters drawn together that it falls in, and within the text. Its ends hold to what is selected.
    pub fn select(&self, anchor: usize, focus: usize) -> TextSelection {
        let end = |index: usize, other: usize| {
            self.settled(TextPosition {
                index,
                affinity: if index > other {
                    Affinity::Upstream
                } else {
                    Affinity::Downstream
                },
            })
        };
        TextSelection::new(end(anchor, focus), end(focus, anchor))
    }

    /// `selection` with its caret at the point (`x`, `y`), where a press puts it: alone, or, where it `extends`,
    /// as a drag does, with its anchor kept.
    pub fn moved_to(
        &self,
        selection: TextSelection,
        x: f32,
        y: f32,
        extends: bool,
    ) -> TextSelection {
        selection.to(self.position_at(x, y), extends)
    }

    /// `selection` after `step`, its caret alone, or, where it `extends`, as Shift does, with its anchor kept.
    /// A caret that leaves a selection by [`TextMove::Left`] or [`TextMove::Right`] goes to its end on that side.
    pub fn moved(&self, selection: TextSelection, step: TextMove, extends: bool) -> TextSelection {
        self.selection_moved(selection, step, extends)
    }

    /// The bytes of `piece` beside the caret of `selection`; an empty range at the text's ends.
    pub fn beside(&self, selection: TextSelection, piece: TextPiece) -> Range<usize> {
        self.piece_beside(selection.focus(), piece)
    }
}
