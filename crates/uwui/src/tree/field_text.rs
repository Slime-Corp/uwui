//! A field's text as a screen reader reads it, by runs.

use crate::Rect;

/// The most characters that a [`TextRun`] holds: screen readers count the characters where its
/// words start in a byte, so a longer piece of one line, of one direction, is cut into several
/// runs.
pub const RUN_CHARACTERS: usize = 255;

/// A field's text as a screen reader reads it ([`Ui::field_runs`](super::Ui::field_runs)): by runs, each a piece of a
/// line of one direction, which a screen reader moves through by characters, words and lines, and
/// the selection within them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FieldText {
    /// The runs, in the order of the text, line by line: their texts, end to end, are what the
    /// field holds. An empty line, the field's when its text is empty, or the last after a line
    /// break, is one empty run.
    pub runs: Vec<TextRun>,
    /// Where the selection starts, the side that stays as it grows; collapsed, the caret, with
    /// [`focus`](Self::focus) at the same place: a run's place in [`runs`](Self::runs) and a
    /// character's place in that run, or the run's count of characters at its end. A place at the
    /// end of a line that a line break ends lies on the line break; one where a line breaks within
    /// the text, at the start of the next line.
    pub anchor: (usize, usize),
    /// Where the selection ends, the side that moves as it grows, as [`anchor`](Self::anchor).
    pub focus: (usize, usize),
}

/// A run of a field's text: a piece of one line, of one direction, of up to [`RUN_CHARACTERS`]
/// characters.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextRun {
    /// The number that names it, as [`MeaningNode::number`](super::MeaningNode::number): the field's runs keep theirs while its
    /// text changes, the first run's for the first run.
    pub number: u64,
    /// Its text, in the order it is read; a line break, when it ends a line, at its end.
    pub text: String,
    /// Where its text starts in what the field holds, in bytes.
    pub start: usize,
    /// Whether it is written from right to left.
    pub right_to_left: bool,
    /// Its box, in pixels of the surface: its line's height, from the left of its first character
    /// to the right of its last, as they lie; where the field scrolls its text, out of the field's
    /// box too.
    pub bounds: Rect,
    /// Its characters, in the order they are read: the clusters that the field's selection moves
    /// by, a letter and its marks, an emoji sequence; a cluster of more than 255 bytes, which only
    /// marks heaped on one letter make, is cut into several, the first advancing, as screen readers
    /// count a character's length in a byte.
    pub characters: Vec<RunCharacter>,
    /// The places in [`characters`](Self::characters) where its words start, as the field moves by
    /// words: a word holds the spaces after it.
    pub word_starts: Vec<usize>,
}

/// A character of a [`TextRun`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RunCharacter {
    /// Its length, in bytes.
    pub length: usize,
    /// Where it starts, in pixels from the run's start, its left for a run written from left to
    /// right and its right otherwise, towards its end.
    pub position: f32,
    /// How far it advances, in pixels.
    pub width: f32,
}

/// The place of the byte `byte` of a field's text among its runs `runs`: the run whose text holds
/// it and the character that it starts, or falls in; at the text's end, the last run's end.
pub(super) fn place_in(runs: &[TextRun], byte: usize) -> (usize, usize) {
    for (index, run) in runs.iter().enumerate() {
        let mut at = run.start;
        for (place, character) in run.characters.iter().enumerate() {
            if byte < at + character.length {
                if byte >= run.start {
                    return (index, place);
                }
                break;
            }
            at += character.length;
        }
    }
    let last = runs.len().saturating_sub(1);
    (last, runs.last().map_or(0, |run| run.characters.len()))
}
