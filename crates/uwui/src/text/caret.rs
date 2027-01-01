//! Carets across the paragraphs of a text: where one goes, what it is drawn as, and what a selection covers. Within
//! a paragraph the shaping says it; from one to the next, this module does.
//!
//! The moves follow those of parley's `Cursor` (its `editing/cursor.rs`, version 0.14.0, MIT OR Apache-2.0), which
//! knows one paragraph after another only where all were laid out together.

use std::ops::Range;

use super::paragraph::{Paragraphs, Placed};
use super::selection::{Affinity, TextMove, TextPiece, TextPosition, TextSelection};
use super::shaping::ShapedPlace;
use crate::Rect;

/// Characters drawn together, in the paragraph that holds them.
#[derive(Clone, Copy)]
struct Place<'a> {
    /// The paragraph's number.
    paragraph: usize,
    /// The byte where the paragraph starts.
    start: usize,
    shaped: ShapedPlace<'a>,
}

impl Place<'_> {
    fn text(&self) -> Range<usize> {
        let text = self.shaped.text();
        self.start + text.start..self.start + text.end
    }

    /// The bytes at its left and at its right: where it starts and where it ends, in its own direction.
    fn edges(&self) -> [usize; 2] {
        let Range { start, end } = self.text();
        if self.shaped.is_right_to_left() {
            [end, start]
        } else {
            [start, end]
        }
    }

    fn is_right_to_left(&self) -> bool {
        self.shaped.is_right_to_left()
    }
}

/// What a caret that came there by moving right, or left, holds to, beside characters of that direction.
fn holding_to(right_to_left: bool, moving_right: bool) -> Affinity {
    if right_to_left == moving_right {
        Affinity::Downstream
    } else {
        Affinity::Upstream
    }
}

impl Paragraphs {
    /// What holds the byte `index`; none past the text's end, nor in a paragraph that waits.
    fn place_of(&self, index: usize) -> Option<Place<'_>> {
        let paragraph = self.holding(index);
        let placed = &self.list[paragraph];
        let within = index.checked_sub(placed.text.start)?;
        // An empty paragraph is shaped as a space, for a line of its height.
        if index >= placed.text.end {
            return None;
        }
        let shaped = placed.laid_out()?.shaped.place_of(within)?;
        Some(self.placed(paragraph, shaped))
    }

    fn placed<'a>(&'a self, paragraph: usize, shaped: ShapedPlace<'a>) -> Place<'a> {
        Place {
            paragraph,
            start: self.list[paragraph].text.start,
            shaped,
        }
    }

    /// What is drawn at the right of `place`, or first on the line below.
    fn right_of<'a>(&'a self, place: Place<'a>) -> Option<Place<'a>> {
        if let Some(next) = place.shaped.next_visual() {
            return Some(self.placed(place.paragraph, next));
        }
        let paragraph = place.paragraph + 1;
        let below = self
            .list
            .get(paragraph)
            .filter(|below| !below.text.is_empty())?;
        Some(self.placed(paragraph, below.laid_out()?.shaped.first_place()?))
    }

    /// What is drawn at the left of `place`, or last on the line above.
    fn left_of<'a>(&'a self, place: Place<'a>) -> Option<Place<'a>> {
        if let Some(previous) = place.shaped.previous_visual() {
            return Some(self.placed(place.paragraph, previous));
        }
        let paragraph = place.paragraph.checked_sub(1)?;
        let above = self.list[paragraph].laid_out()?;
        Some(self.placed(paragraph, above.shaped.last_place()?))
    }

    /// What lies at the left and at the right of a caret at `position`.
    fn beside(&self, position: TextPosition) -> [Option<Place<'_>>; 2] {
        let before = || self.place_of(position.index.checked_sub(1)?);
        let after = || self.place_of(position.index);
        if position.affinity == Affinity::Upstream {
            if let Some(place) = before() {
                return if place.is_right_to_left() {
                    [self.left_of(place), Some(place)]
                } else {
                    [Some(place), self.right_of(place)]
                };
            }
            return match after() {
                Some(place) if place.is_right_to_left() => [None, Some(place)],
                place => [place, None],
            };
        }
        if let Some(place) = after() {
            return if place.is_right_to_left() {
                [Some(place), self.right_of(place)]
            } else {
                [self.left_of(place), Some(place)]
            };
        }
        match before() {
            Some(place) if place.is_right_to_left() => [None, Some(place)],
            place => [place, None],
        }
    }

    /// `position` as the text has one: at the start of the characters drawn together that it falls in, within the
    /// text.
    pub(super) fn settled(&self, position: TextPosition) -> TextPosition {
        let TextPosition { index, affinity } = position;
        if index >= self.len() {
            return TextPosition {
                index: self.len(),
                affinity: Affinity::Upstream,
            };
        }
        let index = self
            .place_of(index)
            .map_or(index, |place| place.text().start);
        TextPosition {
            index,
            // Nothing lies before the text's start.
            affinity: if index == 0 {
                Affinity::Downstream
            } else {
                affinity
            },
        }
    }

    fn at_byte(&self, index: usize, affinity: Affinity) -> TextPosition {
        self.settled(TextPosition { index, affinity })
    }

    /// The caret one place to the left of `position`, as it is shown; itself at the start of the first line.
    fn to_the_left(&self, position: TextPosition) -> TextPosition {
        let [left, right] = self.beside(position);
        let Some(left) = left else {
            return position;
        };
        // A line that the box breaks ends where the next one starts: the caret stands at each in turn.
        if let Some(right) = right
            && left.shaped.ends_broken_line()
        {
            if left.is_right_to_left() && position.affinity == Affinity::Upstream {
                let text = left.text();
                let end = if right.is_right_to_left() {
                    text.start
                } else {
                    text.end
                };
                return self.at_byte(end, Affinity::Downstream);
            } else if !left.is_right_to_left() && position.affinity == Affinity::Downstream {
                return self.at_byte(right.edges()[0], Affinity::Upstream);
            }
        }
        let affinity = holding_to(left.is_right_to_left(), false);
        self.at_byte(left.edges()[0], affinity)
    }

    /// The caret one place to the right of `position`, as it is shown; itself at the end of the last line.
    fn to_the_right(&self, position: TextPosition) -> TextPosition {
        let [left, right] = self.beside(position);
        let Some(right) = right else {
            return position;
        };
        if let Some(left) = left
            && left.shaped.ends_broken_line()
        {
            let start = right.edges()[0];
            if left.is_right_to_left() && position.affinity == Affinity::Downstream {
                return self.at_byte(start, Affinity::Upstream);
            } else if !left.is_right_to_left() && position.affinity == Affinity::Upstream {
                return self.at_byte(start, Affinity::Downstream);
            }
        }
        let affinity = holding_to(right.is_right_to_left(), true);
        self.at_byte(right.edges()[1], affinity)
    }

    /// The caret moved on from `position` by `step` until `stops` says so of what lies at its left and at its
    /// right, or until nothing does on a side.
    fn by_words(
        &self,
        position: TextPosition,
        step: impl Fn(&Self, TextPosition) -> TextPosition,
        stops: impl Fn(ShapedPlace<'_>, ShapedPlace<'_>) -> bool,
    ) -> TextPosition {
        let mut at = position;
        loop {
            let next = step(self, at);
            if next == at {
                return at;
            }
            at = next;
            let [Some(left), Some(right)] = self.beside(at) else {
                return at;
            };
            if stops(left.shaped, right.shaped) {
                return at;
            }
        }
    }

    fn a_word_to_the_right(&self, position: TextPosition) -> TextPosition {
        self.by_words(position, Self::to_the_right, |left, right| {
            let ends = if left.is_right_to_left() { left } else { right };
            ends.is_word_boundary() && !left.is_space()
        })
    }

    fn a_word_to_the_left(&self, position: TextPosition) -> TextPosition {
        self.by_words(position, Self::to_the_left, |left, right| {
            let word = right.is_word_boundary() && !right.is_space();
            if left.is_right_to_left() {
                left.is_word_boundary() && (left.is_space() || word)
            } else {
                word
            }
        })
    }

    /// The paragraph and the line, among its own, at the height `y`: the first above it, the last below.
    fn line_at(&self, y: f32) -> (usize, usize) {
        let paragraph = self.at(y);
        let placed = &self.list[paragraph];
        let within = y - placed.top();
        let after = placed.laid_out().map_or(0, |laid_out| {
            laid_out.lines.partition_point(|line| line.top <= within)
        });
        (paragraph, after.saturating_sub(1))
    }

    /// What lies nearest the point (`x`, `y`), and whether the point is on its left half, its middle included;
    /// where `exact`, under the point only.
    fn place_at(&self, x: f32, y: f32, exact: bool) -> Option<(Place<'_>, bool)> {
        let (paragraph, line) = self.line_at(y);
        let placed = &self.list[paragraph];
        if placed.text.is_empty() {
            return None;
        }
        let shaped = &placed.laid_out()?.shaped;
        let (place, left) = shaped.place_at(x - placed.x, line, exact)?;
        Some((self.placed(paragraph, place), left))
    }

    /// The bytes drawn under a point; none where no glyph is.
    pub(super) fn cluster_at(&self, x: f32, y: f32) -> Option<Range<usize>> {
        self.place_at(x, y, true).map(|(place, _)| place.text())
    }

    /// The position nearest a point.
    pub(super) fn position_at(&self, x: f32, y: f32) -> TextPosition {
        let Some((place, left)) = self.place_at(x, y, false) else {
            let placed = &self.list[self.at(y)];
            // One that waits has its start alone; the last line of another is empty.
            return TextPosition::at(match placed.laid_out() {
                Some(_) => placed.text.end,
                None => placed.text.start,
            });
        };
        // Past a line break, the caret would show on the line below.
        let left = left || !place.is_right_to_left() && place.shaped.ends_line_by_break();
        let index = place.edges()[usize::from(!left)];
        let affinity = if index == place.text().start {
            Affinity::Downstream
        } else {
            Affinity::Upstream
        };
        TextPosition { index, affinity }
    }

    /// The caret at `position`, one pixel wide.
    pub(super) fn caret(&self, position: TextPosition) -> Rect {
        let beside = |place: Place<'_>, at_its_right: bool| {
            let placed = &self.list[place.paragraph];
            moved(place.shaped.caret(at_its_right), placed)
        };
        match self.beside(position) {
            [Some(left), Some(right)] => {
                // Of a line that the box breaks, the caret holds to its end or to the start of the next.
                let of_the_line = Affinity::Upstream == position.affinity;
                let at_its_end = !left.shaped.ends_line()
                    || left.shaped.ends_broken_line() && left.is_right_to_left() != of_the_line;
                if at_its_end {
                    beside(left, true)
                } else {
                    beside(right, false)
                }
            }
            [Some(left), None] if !left.shaped.is_line_break() => beside(left, true),
            [None, Some(right)] => beside(right, false),
            _ => self.caret_alone(position),
        }
    }

    /// The caret at `position` beside nothing: on the last line, empty, or in a paragraph that waits.
    fn caret_alone(&self, position: TextPosition) -> Rect {
        let placed = &self.list[self.holding(position.index)];
        let line = (placed.laid_out()).and_then(|paragraph| paragraph.shaped_lines().last());
        match line {
            Some(line) => moved(line.caret(), placed),
            None => Rect::new(placed.x, placed.top(), 1.0, placed.bottom() - placed.top()),
        }
    }

    /// The rectangles that show the bytes `range` selected, line by line, of the paragraphs that lie, in part,
    /// within `rows`.
    pub(super) fn selected(&self, range: Range<usize>, rows: &Range<f32>) -> Vec<Rect> {
        let mut rects = Vec::new();
        let in_rows = self.in_rows(rows);
        let from = self.holding(range.start).max(in_rows.start);
        let to = (self.holding(range.end) + 1).min(in_rows.end);
        for placed in self.list.get(from..to).unwrap_or_default() {
            let within = within(&range, placed);
            if within.is_empty() {
                continue;
            }
            match placed.laid_out() {
                Some(paragraph) => {
                    let first =
                        (paragraph.lines).partition_point(|line| line.text.end <= within.start);
                    for line in paragraph.shaped_lines().skip(first) {
                        if line.text().start >= within.end {
                            break;
                        }
                        line.selected(&within, |rect| rects.push(moved(rect, placed)));
                    }
                }
                None => {
                    let top = placed.top();
                    rects.push(Rect::new(0.0, top, self.width, placed.bottom() - top));
                }
            }
        }
        rects
    }

    /// The box of the bytes `range` on their first line, and where their part on it ends.
    pub(super) fn first_line_box(&self, range: Range<usize>) -> (Rect, usize) {
        let placed = &self.list[self.holding(range.start)];
        let within = within(&range, placed);
        match placed.laid_out() {
            Some(paragraph) if !within.is_empty() => {
                let (rect, ends) = paragraph.shaped.first_line_box(within);
                (moved(rect, placed), placed.text.start + ends)
            }
            _ => {
                let caret = self.caret(self.at_byte(range.start, Affinity::Downstream));
                (caret, range.start)
            }
        }
    }

    /// `selection` after `step`, its anchor kept where it `extends`.
    pub(super) fn moved(
        &self,
        selection: TextSelection,
        step: TextMove,
        extends: bool,
    ) -> TextSelection {
        let [anchor, focus] = [selection.anchor(), selection.focus()].map(|end| self.settled(end));
        let to = match step {
            TextMove::Left | TextMove::Right if !extends && !selection.range().is_empty() => {
                // To the end of what was selected on that side, its first line being at its left.
                let place = |end| {
                    let caret = self.caret(end);
                    (caret.y, caret.x)
                };
                let (anchored, focused) = (place(anchor), place(focus));
                let to_anchor = match step {
                    TextMove::Left => anchored < focused,
                    _ => anchored > focused,
                };
                if to_anchor { anchor } else { focus }
            }
            TextMove::Left => self.to_the_left(focus),
            TextMove::Right => self.to_the_right(focus),
            TextMove::WordLeft => self.a_word_to_the_left(focus),
            TextMove::WordRight => self.a_word_to_the_right(focus),
            TextMove::LineStart => self.line_start(focus),
            TextMove::LineEnd => self.line_end(focus),
            TextMove::Up | TextMove::Down => {
                return self.moved_by_line(selection, step == TextMove::Down, extends);
            }
            TextMove::TextStart => self.at_byte(0, Affinity::Downstream),
            TextMove::TextEnd => self.at_byte(self.len(), Affinity::Upstream),
        };
        TextSelection::new(anchor, focus).to(to, extends)
    }

    /// The paragraph and the line, among its own, that a caret at `position` shows on.
    fn line_of(&self, position: TextPosition) -> (usize, usize) {
        let caret = self.caret(position);
        self.line_at(caret.y + caret.height / 2.0)
    }

    /// The bytes of a line, and whether a break ends it.
    fn line_text(&self, (paragraph, line): (usize, usize)) -> (Range<usize>, bool) {
        let placed = &self.list[paragraph];
        let start = placed.text.start;
        let line = (placed.laid_out()).and_then(|paragraph| paragraph.shaped.line(line));
        match line {
            Some(line) if !placed.text.is_empty() => {
                let text = line.text();
                (start + text.start..start + text.end, line.ends_by_break())
            }
            _ => (placed.text.clone(), false),
        }
    }

    fn line_start(&self, position: TextPosition) -> TextPosition {
        let (text, _) = self.line_text(self.line_of(position));
        self.at_byte(text.start, Affinity::Downstream)
    }

    /// The end of its line, before the break that ends it.
    fn line_end(&self, position: TextPosition) -> TextPosition {
        let (text, by_break) = self.line_text(self.line_of(position));
        if by_break {
            self.at_byte(text.end - 1, Affinity::Downstream)
        } else {
            self.at_byte(text.end, Affinity::Upstream)
        }
    }

    /// `selection` with its caret on the line above or the one `below`, at the column that it kept from the line
    /// where it began to move so; at the text's start above its first line, at its end below its last.
    fn moved_by_line(&self, selection: TextSelection, below: bool, extends: bool) -> TextSelection {
        let (paragraph, line) = self.line_of(selection.focus());
        let lines = |paragraph: usize| {
            let laid_out = self.list[paragraph].laid_out();
            laid_out.map_or(1, |laid_out| laid_out.lines.len())
        };
        let to = if !below {
            match (line.checked_sub(1), paragraph.checked_sub(1)) {
                (Some(line), _) => Some((paragraph, line)),
                (None, Some(above)) => Some((above, lines(above) - 1)),
                (None, None) => None,
            }
        } else if line + 1 < lines(paragraph) {
            Some((paragraph, line + 1))
        } else {
            Some((paragraph + 1, 0)).filter(|&(paragraph, _)| paragraph < self.list.len())
        };
        let Some((paragraph, line)) = to else {
            let end = if below {
                TextMove::LineEnd
            } else {
                TextMove::LineStart
            };
            return self.moved(selection, end, extends);
        };
        let column = (selection.column()).unwrap_or_else(|| self.caret(selection.focus()).x);
        let placed = &self.list[paragraph];
        let middle = placed.laid_out().map_or(0.0, |laid_out| {
            let line = &laid_out.lines[line];
            (line.bottom + line.top) / 2.0
        });
        selection
            .to(self.position_at(column, placed.top() + middle), extends)
            .keeping(column)
    }

    /// The bytes of `piece` of `text` beside the caret `focus`: none at the text's ends.
    pub(super) fn piece_beside(
        &self,
        text: &str,
        focus: TextPosition,
        piece: TextPiece,
    ) -> Range<usize> {
        let at = self.settled(focus).index;
        let other = match piece {
            TextPiece::ClusterBefore => (at.checked_sub(1))
                .and_then(|before| self.place_of(before))
                .map_or(at, |place| place.text().start),
            TextPiece::ClusterAfter => self.place_of(at).map_or(at, |place| place.text().end),
            TextPiece::WordBefore => self.word_before(text, at),
            TextPiece::WordAfter => self.word_after(text, at),
        };
        at.min(other)..at.max(other)
    }

    /// Where the word that the byte `at` is in, or past, starts; the text's start before the first.
    fn word_before(&self, text: &str, at: usize) -> usize {
        let mut paragraph = self.holding(at.saturating_sub(1));
        let mut end = at;
        loop {
            let placed = &self.list[paragraph];
            let start = placed.text.start;
            // What only spaces hold has no word, laid out or not.
            let held = &text[placed.text.clone()];
            if !is_blank(&held[..end - start]) {
                let word = (placed.laid_out())
                    .and_then(|laid_out| laid_out.shaped.word_before(held, end - start));
                return word.map_or(start, |word| start + word);
            }
            let Some(above) = paragraph.checked_sub(1) else {
                return start;
            };
            (paragraph, end) = (above, start);
        }
    }

    /// Where the word after the byte `at` starts; the text's end after the last.
    fn word_after(&self, text: &str, at: usize) -> usize {
        let first = self.holding(at);
        for (paragraph, placed) in self.list.iter().enumerate().skip(first) {
            let Range { start, end } = placed.text;
            if paragraph > first && is_blank(&text[start..end]) {
                continue;
            }
            let Some(laid_out) = placed.laid_out() else {
                return end;
            };
            // Past the one that starts at the byte itself.
            let from = if paragraph == first {
                at - start + 1
            } else {
                0
            };
            if let Some(word) = laid_out.shaped.word_from(&text[start..end], from) {
                return start + word;
            }
        }
        text.len()
    }
}

/// The bytes of `range` that `placed` holds, from its start.
fn within(range: &Range<usize>, placed: &Placed) -> Range<usize> {
    let Range { start, end } = placed.text;
    let from = range.start.clamp(start, end) - start;
    from..(range.end.clamp(start, end) - start).max(from)
}

fn is_blank(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}

/// `rect`, of a paragraph's own, where `placed` puts it.
fn moved(rect: Rect, placed: &Placed) -> Rect {
    Rect::new(
        rect.x + placed.x,
        rect.y + placed.top(),
        rect.width,
        rect.height,
    )
}
