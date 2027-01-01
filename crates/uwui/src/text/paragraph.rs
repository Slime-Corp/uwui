//! The paragraphs of a text, each laid out from its own start: an edit lays out the one that it changes, and one
//! that nobody sees yet waits, its height estimated.

use std::ops::Range;
use std::sync::Arc;

use icu_properties::CodePointMapData;
use icu_properties::props::BidiClass;

use crate::Rect;

use super::fonts::{FontId, Fonts};
use super::layout::{Glyph, TextLine};
use super::raster::Representation;
use super::shaping::{Shaped, ShapedLine};
use super::style::Alignment;

/// A paragraph laid out, its bytes and its pixels counted from its own start, so that it stays as it is where the
/// text above it changes.
#[derive(Clone)]
pub(super) struct Paragraph {
    pub(super) shaped: Shaped,
    pub(super) lines: Vec<TextLine>,
    pub(super) runs: Vec<Run>,
    /// The width of its widest line, without the spaces that end a line.
    pub(super) widest: f32,
    /// The height of its lines together.
    height: f64,
    /// A box that no glyph draws past; none without a glyph.
    reach: Option<Rect>,
}

/// Glyphs of one face, size and direction, on one line.
#[derive(Clone)]
pub(super) struct Run {
    pub(super) font: FontId,
    pub(super) size: f32,
    pub(super) representation: Representation,
    pub(super) right_to_left: bool,
    pub(super) text: Range<usize>,
    pub(super) glyphs: Vec<Glyph>,
    /// Its line, among the paragraph's.
    line: usize,
}

impl Paragraph {
    /// `shaped`, the paragraph `text`, its lines broken at `width` pixels and placed by `alignment`.
    pub(super) fn new(
        fonts: &mut Fonts,
        mut shaped: Shaped,
        text: &str,
        width: Option<f32>,
        alignment: Alignment,
    ) -> Self {
        shaped.break_lines(width, alignment);
        let (mut lines, mut runs) = (Vec::new(), Vec::new());
        let (mut widest, mut height) = (0.0_f32, 0.0);
        // The edges of what the glyphs reach: left, top, right, bottom.
        let mut reached = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        // After the break that ends the paragraph, the shaping adds the line that the next one starts.
        let added = usize::from(next_break(text.as_bytes()).is_some() && shaped.len() > 1);
        for line in shaped.lines().take(shaped.len() - added) {
            // An empty text is shaped as a space, for a line of its height.
            let bytes = line.text();
            let bytes = bytes.start.min(text.len())..bytes.end.min(text.len());
            widest = widest.max(line.advance());
            height += f64::from(line.height());
            gather(fonts, &line, lines.len(), &mut runs, &mut reached);
            lines.push(TextLine {
                text: bytes,
                baseline: line.baseline(),
                top: line.top(),
                bottom: line.bottom(),
            });
        }
        let [left, top, right, bottom] = reached;
        // Two pixels more: each glyph, and the text, drawn from a whole pixel, and the pixels that an outline's
        // edges cover in part.
        let reach = (left <= right).then(|| {
            Rect::new(
                left - 2.0,
                top - 2.0,
                right - left + 4.0,
                bottom - top + 4.0,
            )
        });
        Self {
            shaped,
            lines,
            runs,
            widest,
            height,
            reach,
        }
    }

    /// Its lines as they are shaped, each of [`Paragraph::lines`].
    pub(super) fn shaped_lines(&self) -> impl Iterator<Item = ShapedLine<'_>> {
        self.shaped.lines().take(self.lines.len())
    }

    /// The runs of its lines that lie, in part, within `rows`, in pixels from its top.
    pub(super) fn runs_in(&self, rows: Range<f32>) -> &[Run] {
        let from = self.lines.partition_point(|line| line.bottom <= rows.start);
        let to = self.lines.partition_point(|line| line.top < rows.end);
        let from = self.runs.partition_point(|run| run.line < from);
        let to = self.runs.partition_point(|run| run.line < to);
        &self.runs[from..to.max(from)]
    }

    /// What it holds in memory, in bytes, its text left out ([`TextLayout::memory`](super::TextLayout::memory)).
    fn memory(&self) -> usize {
        /// What the shaping keeps, beside what is gathered here.
        const SHAPED_PER_GLYPH: usize = 4;
        const SHAPED_PER_RUN: usize = 350;
        let glyphs: usize = self.runs.iter().map(|run| run.glyphs.len()).sum();
        glyphs * (size_of::<Glyph>() + SHAPED_PER_GLYPH)
            + self.runs.len() * (size_of::<Run>() + SHAPED_PER_RUN)
            + self.lines.len() * size_of::<TextLine>()
    }
}

/// Adds the glyphs of `line`, the one at `index`, to `runs`, and how far they draw to `reached`.
fn gather(
    fonts: &mut Fonts,
    line: &ShapedLine<'_>,
    index: usize,
    runs: &mut Vec<Run>,
    reached: &mut [f32; 4],
) {
    for run in line.glyph_runs() {
        let font = fonts.intern(run.font(), run.variations());
        let representation = if fonts.is_color(font) {
            Representation::Color
        } else {
            Representation::Coverage
        };
        let reach = fonts.face(font).reach;
        let size = run.size();
        let glyphs: Vec<Glyph> = run
            .glyphs()
            .map(|glyph| {
                let right = reach.right_of(glyph.advance / size) * size;
                *reached = [
                    reached[0].min(glyph.x - reach.left * size),
                    reached[1].min(glyph.y - reach.up * size),
                    reached[2].max(glyph.x + right),
                    reached[3].max(glyph.y + reach.down * size),
                ];
                Glyph {
                    id: glyph.id,
                    x: glyph.x,
                    y: glyph.y,
                }
            })
            .collect();
        runs.push(Run {
            font,
            size,
            representation,
            right_to_left: run.is_right_to_left(),
            text: run.text(),
            glyphs,
            line: index,
        });
    }
}

/// How far a paragraph is laid out.
#[derive(Clone)]
pub(super) enum State {
    /// Nobody saw it yet.
    Waiting,
    /// Laid out for a box of another width, whose shaping serves again.
    Shaped(Arc<Paragraph>),
    LaidOut(Arc<Paragraph>),
}

/// A paragraph where it lies in its text.
#[derive(Clone)]
pub(super) struct Placed {
    /// Its bytes, the line break that ends it among them.
    pub(super) text: Range<usize>,
    /// How many characters it has.
    letters: usize,
    /// The y of its top, before it is rounded to a whole pixel: the heights above it add up exactly.
    top: f64,
    /// Its height, estimated until it is laid out.
    height: f64,
    /// The x that its own are counted from: 0, but where the widest line of the text places it.
    pub(super) x: f32,
    pub(super) state: State,
}

impl Placed {
    /// The paragraph `text`, not laid out, at the start of its text.
    fn waiting(text: &str) -> Self {
        Self {
            text: 0..text.len(),
            letters: text.chars().count(),
            top: 0.0,
            height: 0.0,
            x: 0.0,
            state: State::Waiting,
        }
    }

    /// It, laid out.
    pub(super) fn laid_out(&self) -> Option<&Paragraph> {
        match &self.state {
            State::LaidOut(paragraph) => Some(paragraph),
            _ => None,
        }
    }

    /// The y of its top, on a whole pixel.
    pub(super) fn top(&self) -> f32 {
        self.top.round() as f32
    }

    /// The y of its bottom, which is the top of the one below.
    pub(super) fn bottom(&self) -> f32 {
        (self.top + self.height).round() as f32
    }
}

/// What a paragraph not laid out is taken for, from those of its text that are, and kept once known: an estimate
/// that changed would move what a person sees.
#[derive(Clone, Copy)]
pub(super) struct Gauge {
    /// The width of a character.
    letter: f32,
    /// The height of a line.
    line: f64,
}

impl Gauge {
    /// From those of `paragraphs` laid out; none while none is.
    pub(super) fn of(paragraphs: &[Placed]) -> Option<Self> {
        let (mut line, mut letters, mut width) = (None, 0, 0.0);
        for placed in paragraphs {
            if let Some(paragraph) = placed.laid_out() {
                let lines = paragraph.shaped_lines();
                width += lines.map(|line| line.advance()).sum::<f32>();
                letters += placed.letters;
                line = line.or(Some(paragraph.height / paragraph.lines.len() as f64));
            }
        }
        Some(Self {
            letter: width / letters.max(1) as f32,
            line: line?,
        })
    }

    /// The width of `placed` on one line, but for the break that ends it.
    fn width(self, placed: &Placed) -> f32 {
        placed.letters.saturating_sub(1) as f32 * self.letter
    }
}

/// The paragraphs of a text, one below the other.
#[derive(Clone, Default)]
pub(super) struct Paragraphs {
    pub(super) list: Vec<Placed>,
    /// The width of the widest line, estimated where one waits.
    pub(super) width: f32,
    height: f64,
    /// A box that no glyph draws past; none without a glyph.
    pub(super) reach: Option<Rect>,
    /// How far glyphs draw above the top of their paragraph, or below its bottom, at most.
    overhang: f32,
    /// Whether one waits.
    pub(super) waits: bool,
    /// Those that the text was made with, the others being those of another text that it was edited from.
    pub(super) new: Range<usize>,
}

impl Paragraphs {
    /// Those of `text`, none laid out. Those that the text of `from`, `before`, holds too, before and after what
    /// changed, are taken from it, as they are in it where the box has the same width.
    pub(super) fn of(text: &str, from: Option<(&str, &Self)>, same_width: bool) -> Self {
        let Some((before, held)) = from else {
            let list: Vec<Placed> = divided(text, 0..text.len(), true).collect();
            return Self {
                new: 0..list.len(),
                list,
                ..Self::default()
            };
        };
        let mut paragraphs = Self::default();
        if before == text {
            paragraphs.list = held.list.clone();
            // In another box, each is laid out anew.
            paragraphs.new = 0..held.list.len();
        } else {
            let common = Common::of(before, text, held);
            let middle =
                common.start_of_middle(held)..text.len() - common.bytes_after(before, held);
            let to_end = common.after == held.list.len();
            let list = &mut paragraphs.list;
            list.reserve(held.list.len() + 1);
            list.extend_from_slice(&held.list[..common.before]);
            list.extend(divided(text, middle, to_end));
            paragraphs.new = common.before..list.len();
            let moved = |at: usize| at + text.len() - before.len();
            list.extend(held.list[common.after..].iter().map(|placed| Placed {
                text: moved(placed.text.start)..moved(placed.text.end),
                ..placed.clone()
            }));
        }
        if !same_width {
            paragraphs.keep_shaping();
        }
        paragraphs
    }

    /// Takes each that is laid out as shaped alone: the box has another width.
    pub(super) fn keep_shaping(&mut self) {
        for placed in &mut self.list {
            placed.state = match std::mem::replace(&mut placed.state, State::Waiting) {
                State::LaidOut(paragraph) => State::Shaped(paragraph),
                state => state,
            };
        }
    }

    /// The first `count`, then `last`, which is `text` laid out.
    pub(super) fn cut(&self, count: usize, text: &str, last: Paragraph) -> Self {
        let mut list = self.list[..count].to_vec();
        let start = self.list[count].text.start;
        list.push(Placed {
            text: start..start + text.len(),
            state: State::LaidOut(Arc::new(last)),
            ..Placed::waiting(text)
        });
        Self {
            list,
            ..Self::default()
        }
    }

    /// Takes from `other`, of the text `before` in a box of the same width, each paragraph of `text` laid out there
    /// and not here.
    pub(super) fn take_laid_out(&mut self, text: &str, before: &str, other: &Self) {
        let common = Common::of(before, text, other);
        let after = other.list.len() - common.after;
        let count = self.list.len();
        let here = (0..common.before).chain(count - after..count);
        let there = (0..common.before).chain(common.after..other.list.len());
        for (here, there) in here.zip(there) {
            let (here, there) = (&mut self.list[here], &other.list[there]);
            if here.laid_out().is_none() && there.laid_out().is_some() {
                here.state = there.state.clone();
            }
        }
    }

    /// The height of the paragraphs together.
    pub(super) fn height(&self) -> f32 {
        self.height as f32
    }

    /// The bytes of the text.
    pub(super) fn len(&self) -> usize {
        self.list.last().map_or(0, |placed| placed.text.end)
    }

    /// Puts each below the one before it, and, without a box, as `across` says of the widest line: a share of what
    /// it leaves beside a narrower paragraph. One that waits takes the height that `gauge` gives it in a box
    /// `width` pixels wide.
    pub(super) fn place(&mut self, width: Option<f32>, across: f32, gauge: Option<Gauge>) {
        let (mut top, mut widest, mut overhang) = (0.0, 0.0_f32, 0.0_f32);
        let mut waits = false;
        for placed in &mut self.list {
            placed.top = top;
            if let State::LaidOut(paragraph) = &placed.state {
                placed.height = paragraph.height;
                widest = widest.max(paragraph.widest);
                if let Some(reach) = paragraph.reach {
                    let below = reach.y + reach.height - paragraph.height as f32;
                    overhang = overhang.max(-reach.y).max(below);
                }
            } else {
                waits = true;
                if let Some(gauge) = gauge {
                    let long = gauge.width(placed);
                    let room = width.unwrap_or(f32::MAX).max(gauge.letter).max(1.0);
                    placed.height = f64::from((long / room).ceil().max(1.0)) * gauge.line;
                    widest = widest.max(long.min(width.unwrap_or(f32::MAX)));
                }
            }
            top += placed.height;
        }
        (self.width, self.height, self.overhang, self.waits) = (widest, top, overhang, waits);
        let mut reached: Option<Rect> = None;
        for placed in &mut self.list {
            let State::LaidOut(paragraph) = &placed.state else {
                placed.x = 0.0;
                continue;
            };
            placed.x = match width {
                None => (widest - paragraph.widest) * across,
                Some(_) => 0.0,
            };
            if let Some(reach) = paragraph.reach {
                let (x, y) = (reach.x + placed.x, reach.y + placed.top());
                let reach = Rect::new(x, y, reach.width, reach.height);
                reached = Some(reached.map_or(reach, |reached| united(reached, reach)));
            }
        }
        self.reach = reached;
    }

    /// Which one holds the byte `index`; the last for one past the end.
    pub(super) fn holding(&self, index: usize) -> usize {
        let after = self.list.partition_point(|each| each.text.start <= index);
        after.saturating_sub(1)
    }

    /// Which one lies at the height `y`: the first above it, the last below.
    pub(super) fn at(&self, y: f32) -> usize {
        let after = self.list.partition_point(|each| each.top() <= y);
        after.saturating_sub(1)
    }

    /// Those that lie, in part, within `rows`, in pixels.
    pub(super) fn in_rows(&self, rows: &Range<f32>) -> Range<usize> {
        let from = (self.list).partition_point(|each| each.bottom() <= rows.start);
        let to = self.list.partition_point(|each| each.top() < rows.end);
        from..to.max(from)
    }

    /// The runs of glyphs that may draw within `rows`, each with its paragraph.
    pub(super) fn runs_in(&self, rows: Range<f32>) -> impl Iterator<Item = (&Placed, &Run)> {
        let rows = rows.start - self.overhang..rows.end + self.overhang;
        self.list[self.in_rows(&rows)].iter().flat_map(move |each| {
            let top = each.top();
            let runs = each
                .laid_out()
                .map(|paragraph| paragraph.runs_in(rows.start - top..rows.end - top));
            runs.into_iter().flatten().map(move |run| (each, run))
        })
    }

    /// What those laid out hold in memory, in bytes, their texts left out.
    pub(super) fn memory(&self) -> usize {
        let of_each = (self.list.iter()).map(|each| match &each.state {
            State::LaidOut(paragraph) | State::Shaped(paragraph) => paragraph.memory(),
            State::Waiting => 0,
        });
        // The list of a text of one paragraph is counted in what every text takes.
        self.list.len().saturating_sub(1) * size_of::<Placed>() + of_each.sum::<usize>()
    }
}

pub(super) fn united(one: Rect, other: Rect) -> Rect {
    let (x, y) = (one.x.min(other.x), one.y.min(other.y));
    let right = (one.x + one.width).max(other.x + other.width);
    let bottom = (one.y + one.height).max(other.y + other.height);
    Rect::new(x, y, right - x, bottom - y)
}

/// The paragraphs that two texts share, those before what changed and those after it.
struct Common {
    /// How many, from the start of both.
    before: usize,
    /// The first of those that end both, among the first text's.
    after: usize,
}

impl Common {
    /// Those that `text` shares with `held`, the paragraphs of `before`.
    fn of(before: &str, text: &str, held: &Paragraphs) -> Self {
        let list = &held.list;
        let (old, new) = (before.as_bytes(), text.as_bytes());
        let start = same_start(old, new);
        if start == old.len() && start == new.len() {
            return Self {
                before: list.len(),
                after: list.len(),
            };
        }
        // The last, which no break ends, goes on in the other text; so may one that ends where what is shared does, if
        // it ends in a carriage return, which a line feed may now follow.
        let before = list[..list.len() - 1].partition_point(|each| {
            let end = each.text.end;
            end < start || end == start && old[end - 1] != b'\r'
        });
        let most = old.len().min(new.len()) - start;
        let end = same_end(&old[old.len() - most..], &new[new.len() - most..]);
        // The break before it lies in what is shared, whole, so that it starts one in both.
        let after = list.partition_point(|each| each.text.start < old.len() - end + LONGEST_BREAK);
        Self {
            before,
            after: after.max(before),
        }
    }

    /// The byte where what is not shared starts, in both texts.
    fn start_of_middle(&self, held: &Paragraphs) -> usize {
        let before = self.before.checked_sub(1);
        before.map_or(0, |last| held.list[last].text.end)
    }

    /// How many bytes the paragraphs that end both take, `before` being the first text.
    fn bytes_after(&self, before: &str, held: &Paragraphs) -> usize {
        let first = held.list.get(self.after);
        first.map_or(0, |first| before.len() - first.text.start)
    }
}

/// How many bytes `one` and `other` share, at their start, then at their end.
pub(super) fn bytes_shared(one: &str, other: &str) -> usize {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    let start = same_start(one, other);
    start + same_end(&one[start..], &other[start..])
}

/// How many bytes `one` and `other` start with that are the same.
pub(super) fn same_start(one: &[u8], other: &[u8]) -> usize {
    const PIECE: usize = 256;
    let (pieces_of_one, pieces_of_other) =
        (one.as_chunks::<PIECE>().0, other.as_chunks::<PIECE>().0);
    let pieces = pieces_of_one.iter().zip(pieces_of_other);
    let same = PIECE * pieces.take_while(|(one, other)| one == other).count();
    let rest = one[same..].iter().zip(&other[same..]);
    same + rest.take_while(|(one, other)| one == other).count()
}

/// How many bytes `one` and `other` end with that are the same.
fn same_end(one: &[u8], other: &[u8]) -> usize {
    const PIECE: usize = 256;
    let pieces = one.rchunks_exact(PIECE).zip(other.rchunks_exact(PIECE));
    let same = PIECE * pieces.take_while(|(one, other)| one == other).count();
    let rest = (one[..one.len() - same].iter().rev()).zip(other[..other.len() - same].iter().rev());
    same + rest.take_while(|(one, other)| one == other).count()
}

/// The bytes of the longest line break that ends a paragraph, U+2029.
const LONGEST_BREAK: usize = 3;

/// The paragraphs of the bytes `piece` of `text`, which start one, each with the line break that ends it; where the
/// text ends with them, `to_end`, the last is the one that no break ends, empty after a break.
fn divided(text: &str, piece: Range<usize>, to_end: bool) -> impl Iterator<Item = Placed> {
    let (mut at, end) = (piece.start, piece.end);
    let mut ended = !to_end;
    std::iter::from_fn(move || {
        let start = at;
        if start == end {
            if ended {
                return None;
            }
            ended = true;
        }
        at = match next_break(&text.as_bytes()[start..end]) {
            Some(after) => start + after,
            None => {
                ended = true;
                end
            }
        };
        Some(Placed {
            text: start..at,
            ..Placed::waiting(&text[start..at])
        })
    })
}

/// Where the first paragraph of `text` ends, past the line break that ends it; none for a text without one. What
/// ends a paragraph both breaks a line and ends its directions: a line feed, a carriage return, with the line feed
/// that follows it, and U+2029.
fn next_break(text: &[u8]) -> Option<usize> {
    let mut from = 0;
    loop {
        // U+2029 starts with the byte E2.
        let found = text[from..]
            .iter()
            .position(|byte| matches!(byte, b'\n' | b'\r' | 0xe2))?;
        let at = from + found;
        match &text[at..] {
            [b'\r', b'\n', ..] => return Some(at + 2),
            [b'\n' | b'\r', ..] => return Some(at + 1),
            [0xe2, 0x80, 0xa9, ..] => return Some(at + 3),
            _ => from = at + 1,
        }
    }
}

/// Whether the first letter of `text` that has a direction, in any of its paragraphs, is written from right to
/// left; what an *isolate* sets apart is left out (Unicode's UAX #9, P2 and P3).
pub(super) fn starts_right_to_left(text: &str) -> bool {
    let classes = CodePointMapData::<BidiClass>::new();
    let mut isolates = 0_usize;
    for character in text.chars() {
        match classes.get(character) {
            BidiClass::LeftToRightIsolate
            | BidiClass::RightToLeftIsolate
            | BidiClass::FirstStrongIsolate => isolates += 1,
            BidiClass::PopDirectionalIsolate => isolates = isolates.saturating_sub(1),
            BidiClass::ParagraphSeparator => isolates = 0,
            BidiClass::LeftToRight if isolates == 0 => return false,
            BidiClass::RightToLeft | BidiClass::ArabicLetter if isolates == 0 => return true,
            _ => {}
        }
    }
    false
}
