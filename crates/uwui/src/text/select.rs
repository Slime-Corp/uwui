//! A selection moved on a text laid out, by clusters, words and lines, as a field's caret moves:
//! what a widget written outside uwui needs to edit text, without parley's own types.

use std::ops::Range;

use parley::{Affinity as ParleyAffinity, Cursor, Layout, Selection};

use super::{Affinity, TextLayout, TextPosition};

/// A selection of a text laid out, a caret when it is empty, which remembers the column that moves
/// up and down keep. It holds for the layout that made it: after an edit, it is made again by its
/// bytes ([`TextLayout::select`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSelection(Selection);

/// A move of a selection's caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextMove {
    /// To the cluster shown on the left.
    Left,
    /// To the cluster shown on the right.
    Right,
    /// To the word shown on the left.
    WordLeft,
    /// To the word shown on the right.
    WordRight,
    /// To the line above.
    Up,
    /// To the line below.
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

/// A piece of text beside a caret, in the order of the text, which a key erases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextPiece {
    /// The cluster before the caret.
    ClusterBefore,
    /// The cluster after it.
    ClusterAfter,
    /// Back to the word's start.
    WordBefore,
    /// On to the next word's start.
    WordAfter,
}

impl TextSelection {
    /// The byte where it starts, the side that stays as it grows.
    pub fn anchor(&self) -> usize {
        self.0.anchor().index()
    }

    /// The caret, the side that moves.
    pub fn focus(&self) -> TextPosition {
        let focus = self.0.focus();
        TextPosition {
            index: focus.index(),
            affinity: match focus.affinity() {
                ParleyAffinity::Downstream => Affinity::Downstream,
                ParleyAffinity::Upstream => Affinity::Upstream,
            },
        }
    }

    /// The bytes that it holds.
    pub fn range(&self) -> Range<usize> {
        self.0.text_range()
    }
}

impl TextLayout {
    /// The selection from the byte `anchor` to the byte `focus`.
    pub fn select(&self, anchor: usize, focus: usize) -> TextSelection {
        let layout = self.shown_layout();
        let affinity = |index: usize, other: usize| {
            if index > other {
                ParleyAffinity::Upstream
            } else {
                ParleyAffinity::Downstream
            }
        };
        TextSelection(Selection::new(
            Cursor::from_byte_index(layout, anchor, affinity(anchor, focus)),
            Cursor::from_byte_index(layout, focus, affinity(focus, anchor)),
        ))
    }

    /// The caret nearest the point (`x`, `y`).
    pub fn select_at(&self, x: f32, y: f32) -> TextSelection {
        TextSelection(Selection::from_point(self.shown_layout(), x, y))
    }

    /// `selection` extended to the point (`x`, `y`).
    pub fn extend_to(&self, selection: &TextSelection, x: f32, y: f32) -> TextSelection {
        TextSelection(selection.0.extend_to_point(self.shown_layout(), x, y))
    }

    /// `selection` after `step`, extended there or its caret alone moved.
    pub fn moved(&self, selection: &TextSelection, step: TextMove, extend: bool) -> TextSelection {
        type Move = fn(&Selection, &Layout<()>, bool) -> Selection;
        let layout = self.shown_layout();
        let to: Move = match step {
            TextMove::Left => Selection::previous_visual,
            TextMove::Right => Selection::next_visual,
            TextMove::WordLeft => Selection::previous_visual_word,
            TextMove::WordRight => Selection::next_visual_word,
            TextMove::Up => Selection::previous_line,
            TextMove::Down => Selection::next_line,
            TextMove::LineStart => Selection::line_start,
            TextMove::LineEnd => Selection::line_end,
            TextMove::TextStart | TextMove::TextEnd => {
                let end = layout
                    .lines()
                    .last()
                    .map_or(0, |line| line.text_range().end);
                let cursor = if step == TextMove::TextStart {
                    Cursor::from_byte_index(layout, 0, ParleyAffinity::Downstream)
                } else {
                    Cursor::from_byte_index(layout, end, ParleyAffinity::Upstream)
                };
                return TextSelection(if extend {
                    selection.0.extend(cursor)
                } else {
                    cursor.into()
                });
            }
        };
        TextSelection(to(&selection.0, layout, extend))
    }

    /// The bytes of `piece` beside the caret of `selection`: empty at the text's ends.
    pub fn beside(&self, selection: &TextSelection, piece: TextPiece) -> Range<usize> {
        let layout = self.shown_layout();
        let caret = selection.0.focus();
        let other = match piece {
            TextPiece::WordBefore => caret.previous_logical_word(layout).index(),
            TextPiece::WordAfter => caret.next_logical_word(layout).index(),
            TextPiece::ClusterBefore => caret
                .upstream_cluster(layout)
                .map_or(caret.index(), |cluster| cluster.text_range().start),
            TextPiece::ClusterAfter => caret
                .downstream_cluster(layout)
                .map_or(caret.index(), |cluster| cluster.text_range().end),
        };
        caret.index().min(other)..caret.index().max(other)
    }
}
