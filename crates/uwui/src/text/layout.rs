//! Text laid out: shaped, ordered, broken into lines, aligned, and cut with an ellipsis where its
//! box asks; paragraph by paragraph, those that nobody sees yet left to wait where the cache of texts asks so.

use std::ops::Range;
use std::sync::Arc;

use crate::Rect;

use super::fonts::{FontId, Fonts};
use super::paragraph::{
    self, Gauge, Paragraph, Paragraphs, Placed, State, starts_right_to_left, united,
};
use super::raster::{GlyphKey, Representation};
use super::selection::{TextMove, TextPiece, TextPosition, TextSelection};
use super::shaping::ShapedLine;
use super::style::{Alignment, Direction, StyledText, TextBounds, TextStyle};

/// The character that ends a text cut to its box, and what ends it when the fonts lack it.
const ELLIPSIS: &str = "…";
const FULL_STOPS: &str = "...";

/// What a laid-out text holds in memory, in bytes: a part of fixed size, then so much per byte of
/// its texts, beside what its paragraphs count. Fitted
/// to what a counting allocator measured of labels and paragraphs of seven writing systems, not
/// cut, kept within 12 % of it (SlimeEngine's `docs/measurements.md`, M6b.2).
const FIXED_MEMORY: usize = 3 << 10;
const MEMORY_PER_BYTE: usize = 50;

/// How much wider than its box a line may be, in pixels, before it is taken as wider: the widths
/// that shaping adds up are not exact.
const SLACK: f32 = 0.01;

/// The longest line of a box, in pixels, which holds millions of letters.
const LONGEST_LINE: f32 = 1e8;

/// A coordinate that a program gives, as one that parley takes: 0 for what is not a number.
fn place(at: f32) -> f32 {
    if at.is_nan() {
        0.0
    } else {
        at.clamp(-LONGEST_LINE, LONGEST_LINE)
    }
}

/// What a text costs at most to be laid out whole wherever it lies, in bytes of letters, some 1 ms: more than most
/// texts, whose box is then as wide as their lines.
const LAID_OUT_WHOLE: usize = 4096;

/// What of a longer one is laid out at once, by which the rest, which waits to be seen, is measured.
const LAID_OUT_AT_ONCE: usize = 1024;

/// What a paragraph costs beside its letters, in bytes of letters.
pub(super) const A_PARAGRAPH: usize = 16;

/// A text laid out in a box ([`Fonts::lay_out`]): shaped, put in the order that its directions
/// give, broken into lines and aligned, at a scale. Its coordinates are pixels of the screen, the
/// logical pixels of the style and the box times the scale, from the box's top left corner, y down.
///
/// A text that its box cuts shows its start and an ellipsis ([`TextLayout::shown`]): the lines,
/// the glyphs and every position that the layout gives or takes are those of the text shown.
///
/// That of a long text which an element shows may have paragraphs not laid out yet ([`TextParagraph::lines`]),
/// below or above what a person sees: their heights, and so the places of those below them, are estimates.
#[derive(Clone)]
pub struct TextLayout {
    text: Arc<str>,
    style: TextStyle,
    scale: f32,
    bounds: TextBounds,
    right_to_left: bool,
    /// The whole text, its lines broken for the box's width.
    whole: Paragraphs,
    /// What its paragraphs not laid out are taken for.
    gauge: Option<Gauge>,
    /// The text cut, when it is: where, and what is shown.
    cut: Option<Cut>,
}

/// A text cut to its box.
#[derive(Clone)]
struct Cut {
    /// The byte of the whole text where it is cut: the ellipsis replaces it and what follows, the
    /// spaces before it included.
    at: usize,
    /// The text shown: the whole text's start, then the ellipsis, or three full stops when the
    /// fonts lack it.
    text: String,
    /// The whole text's first paragraphs, then the one cut.
    paragraphs: Paragraphs,
}

/// A line of a laid-out text.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextLine {
    /// The bytes of the text shown that the line holds.
    pub text: Range<usize>,
    /// The y of its baseline.
    pub baseline: f32,
    /// The y of its top, where the line before it ends.
    pub top: f32,
    /// The y of its bottom.
    pub bottom: f32,
}

impl TextLine {
    /// The line, one of `placed`'s own, where it lies in the text.
    fn placed(&self, placed: &Placed) -> Self {
        let (start, top) = (placed.text.start, placed.top());
        Self {
            text: start + self.text.start..start + self.text.end,
            baseline: top + self.baseline,
            top: top + self.top,
            bottom: top + self.bottom,
        }
    }
}

/// A paragraph of a laid-out text ([`TextLayout::paragraphs`]).
#[derive(Clone, Copy)]
pub struct TextParagraph<'a> {
    placed: &'a Placed,
}

impl std::fmt::Debug for TextParagraph<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TextParagraph")
            .field("text", &self.text())
            .field("top", &self.top())
            .field("bottom", &self.bottom())
            .finish_non_exhaustive()
    }
}

impl<'a> TextParagraph<'a> {
    /// The bytes of the text shown that it holds, the line break that ends it among them.
    pub fn text(&self) -> Range<usize> {
        self.placed.text.clone()
    }

    /// The y of its top, where the paragraph before it ends. An estimate, as its bottom is, below a paragraph
    /// that is not laid out.
    pub fn top(&self) -> f32 {
        self.placed.top()
    }

    /// The y of its bottom.
    pub fn bottom(&self) -> f32 {
        self.placed.bottom()
    }

    /// Its lines, top to bottom; none for a paragraph not laid out yet, whose height is then an estimate: one of
    /// a long text that an element shows, and that nobody saw.
    pub fn lines(&self) -> Option<impl ExactSizeIterator<Item = TextLine> + use<'a>> {
        let placed = self.placed;
        let paragraph = placed.laid_out()?;
        Some(paragraph.lines.iter().map(|line| line.placed(placed)))
    }
}

/// Glyphs of one face, size and direction, in the order they are drawn.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GlyphRun<'a> {
    /// The face that draws them.
    pub font: FontId,
    /// The size they are drawn at, in pixels of the screen.
    pub size: f32,
    /// What image their face gives them: coverage, or color for a face of color glyphs.
    pub representation: Representation,
    /// Whether the run is written from right to left.
    pub right_to_left: bool,
    /// The bytes of the text shown that the run draws.
    pub text: Range<usize>,
    /// The glyphs, from left to right, placed from the paragraph's start.
    glyphs: &'a [Glyph],
    /// Where the paragraph lies in the text.
    at: [f32; 2],
}

/// A glyph placed in a laid-out text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Glyph {
    /// The glyph's index in its face.
    pub id: u32,
    /// The x of its origin, in pixels of the screen, a fraction of a pixel included.
    pub x: f32,
    /// The y of its origin: its line's baseline, moved where its font places it, as a mark above
    /// a letter.
    pub y: f32,
}

/// A glyph as it is drawn: the key of its image, and the pixel that its image is placed from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct PlacedGlyph {
    /// The key of the glyph's image, which holds the fraction of a pixel that its origin falls
    /// on ([`GlyphKey::subpixel`]).
    pub key: GlyphKey,
    /// The whole pixel that the glyph's origin falls in, the x of the image's origin.
    pub x: i32,
    /// The row of its origin, rounded: each glyph's, so that a mark may move by up to half a
    /// pixel against its letter.
    pub y: i32,
}

impl<'a> GlyphRun<'a> {
    /// The run's glyphs, from left to right.
    pub fn glyphs(&self) -> impl ExactSizeIterator<Item = Glyph> + use<'a> {
        let [x, y] = self.at;
        self.glyphs.iter().map(move |glyph| Glyph {
            id: glyph.id,
            x: x + glyph.x,
            y: y + glyph.y,
        })
    }

    /// The run's glyphs as they are drawn, each at a whole pixel and a key that holds the rest.
    pub fn placed(&self) -> impl Iterator<Item = PlacedGlyph> + use<'a> {
        let (font, size, representation) = (self.font, self.size, self.representation);
        self.glyphs().map(move |glyph| {
            let (key, x) = GlyphKey::at(font, glyph.id, size, glyph.x, representation);
            PlacedGlyph {
                key,
                x,
                y: glyph.y.round() as i32,
            }
        })
    }
}

/// A line of a laid-out text with its clusters, where it lies.
pub(crate) struct PlacedLine<'a> {
    shaped: ShapedLine<'a>,
    /// The byte of the text that those of its clusters are counted from.
    pub(crate) start: usize,
    /// The bytes of the text that it holds.
    pub(crate) text: Range<usize>,
    /// The x of its first glyph.
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
}

impl<'a> PlacedLine<'a> {
    /// Its clusters, by runs of one direction, left to right.
    pub(crate) fn cluster_runs(&self) -> impl Iterator<Item = super::shaping::ShapedClusters<'a>> {
        self.shaped.cluster_runs()
    }
}

/// What a layout is made from, beside its text: others of the same text or of one close to it, in the same style
/// and at the same scale.
#[derive(Clone, Copy, Default)]
pub(super) struct Kin<'a> {
    /// One whose paragraphs serve again: of the same text where there is one.
    pub(super) closest: Option<&'a TextLayout>,
    /// One in the same box, whose lines serve again too.
    pub(super) in_box: Option<&'a TextLayout>,
    /// One of the same text in the same box, whose paragraphs serve where `closest` has none.
    pub(super) same: Option<&'a TextLayout>,
}

impl Fonts {
    /// Lays out `text` at `scale` pixels of the screen per logical pixel, in the box `bounds`.
    pub fn lay_out(&mut self, text: StyledText<'_>, scale: f32, bounds: TextBounds) -> TextLayout {
        let mut layout = self.lay_out_start(text, scale, bounds, Kin::default());
        layout.lay_out_all(self);
        layout
    }

    /// Lays out the start of `text`, and what its `kin` have laid out already; the rest waits.
    pub(super) fn lay_out_start(
        &mut self,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
        kin: Kin<'_>,
    ) -> TextLayout {
        let (text, style) = (text.text(), text.style());
        self.check(&style.fonts);
        let same_text = kin.closest.filter(|closest| closest.text() == text);
        let mut layout = TextLayout {
            text: match same_text {
                Some(same) => Arc::clone(&same.text),
                None => text.into(),
            },
            style: style.clone(),
            scale,
            bounds,
            right_to_left: false,
            whole: Paragraphs::default(),
            gauge: None,
            cut: None,
        };
        // That of the whole text, which each of its paragraphs takes.
        layout.right_to_left = match style.direction {
            Direction::LeftToRight => false,
            Direction::RightToLeft => true,
            Direction::Auto => match same_text {
                Some(same) => same.right_to_left,
                None => starts_right_to_left(text),
            },
        };
        // Another direction lays out every paragraph otherwise.
        let of_same_direction = |kin: &&TextLayout| kin.right_to_left == layout.right_to_left;
        let closest = kin.closest.filter(of_same_direction);
        let in_box = kin.in_box.filter(of_same_direction);
        let width = layout.width_of_lines();
        layout.whole = Paragraphs::of(
            text,
            closest.map(|kin| (kin.text(), &kin.whole)),
            closest.is_some_and(|kin| kin.width_of_lines() == width),
        );
        if let Some(kin) = in_box {
            layout.whole.take_laid_out(text, kin.text(), &kin.whole);
        }
        if let Some(same) = kin.same {
            layout.take_these(same, &layout.whole.new.clone().collect::<Vec<_>>());
        }
        layout.gauge = closest.or(in_box).and_then(|kin| kin.gauge);
        layout.fit(self);
        layout
    }
}

/// The text shown, its scale and its box: its shaping says nothing readable.
impl std::fmt::Debug for TextLayout {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TextLayout")
            .field("shown", &self.shown())
            .field("scale", &self.scale)
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl TextLayout {
    /// The whole text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text shown: the whole text, or, cut, its start and the ellipsis.
    pub fn shown(&self) -> &str {
        self.cut.as_ref().map_or(&*self.text, |cut| &cut.text)
    }

    /// Where the whole text is cut, the byte of it that the ellipsis replaces from, if its box
    /// cuts it.
    pub fn cut(&self) -> Option<usize> {
        self.cut.as_ref().map(|cut| cut.at)
    }

    /// The style it is laid out in.
    pub fn style(&self) -> &TextStyle {
        &self.style
    }

    /// The pixels of the screen per logical pixel.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The box it is laid out in.
    pub fn bounds(&self) -> TextBounds {
        self.bounds
    }

    /// The width of its widest line, without the spaces that end a line.
    pub fn width(&self) -> f32 {
        self.paragraphs_shown().width
    }

    /// The box that its glyphs lie in, from its origin: where its lines are drawn, which an
    /// alignment and a text written from right to left move across the box it is laid out in,
    /// without moving the box ([`TextLayout::width`]), as far as their glyphs' advances reach,
    /// without the spaces that end a line. Empty for a text of no glyph but spaces.
    pub fn drawn_box(&self) -> Rect {
        // A line reaches from the first glyph of its runs to the advance of the last, less the
        // spaces that end it, at its right from left to right and its left from right to left: its
        // metrics give the width that it is aligned in, not that of its glyphs.
        let box_of = |placed: &Placed, line: ShapedLine<'_>| {
            let (mut start, mut end, spaces) = line.reach()?;
            if self.right_to_left {
                start += spaces;
            } else {
                end -= spaces;
            }
            let (top, height) = (placed.top() + line.top(), line.bottom() - line.top());
            (end > start).then(|| Rect::new(placed.x + start, top, end - start, height))
        };
        let lines = self.paragraphs_shown().list.iter().flat_map(|placed| {
            let lines = placed.laid_out().map(Paragraph::shaped_lines);
            (lines.into_iter().flatten()).filter_map(move |line| box_of(placed, line))
        });
        lines.reduce(united).unwrap_or_default()
    }

    /// A box that no glyph draws past, from its origin, larger than what they draw: each glyph where
    /// it is placed, a mark stacked far above its line too, with the farthest that its face draws from
    /// an origin. None for a text of no glyph.
    pub(crate) fn reach(&self) -> Option<Rect> {
        self.paragraphs_shown().reach
    }

    /// The height of its lines together.
    pub fn height(&self) -> f32 {
        self.paragraphs_shown().height()
    }

    /// Whether the text is written from right to left, as its style's direction or its first
    /// letter that has a direction says.
    pub fn is_right_to_left(&self) -> bool {
        self.right_to_left
    }

    /// Its paragraphs, top to bottom: what lies between two line breaks of its text, a text without one being a
    /// single paragraph. U+2028 and the like break a line within a paragraph.
    pub fn paragraphs(&self) -> impl Iterator<Item = TextParagraph<'_>> {
        let list = self.paragraphs_shown().list.iter();
        list.map(|placed| TextParagraph { placed })
    }

    /// The lines of its paragraphs laid out, top to bottom.
    pub fn lines(&self) -> impl Iterator<Item = TextLine> {
        let lines = self.paragraphs().map(|paragraph| paragraph.lines());
        lines.flat_map(|lines| lines.into_iter().flatten())
    }

    /// The glyphs of its paragraphs laid out, by runs of one face, size and direction, line by line, left to right
    /// in each.
    pub fn runs(&self) -> impl Iterator<Item = GlyphRun<'_>> {
        self.runs_in(f32::NEG_INFINITY..f32::INFINITY)
    }

    /// Those of [`TextLayout::runs`] that may draw in the rows `rows`, in pixels from its top, and few others: what
    /// a long text costs to draw is what shows of it.
    pub fn runs_in(&self, rows: Range<f32>) -> impl Iterator<Item = GlyphRun<'_>> {
        self.paragraphs_shown().runs_in(rows).map(|(placed, run)| {
            let start = placed.text.start;
            GlyphRun {
                font: run.font,
                size: run.size,
                representation: run.representation,
                right_to_left: run.right_to_left,
                text: start + run.text.start..start + run.text.end,
                glyphs: &run.glyphs,
                at: [placed.x, placed.top()],
            }
        })
    }

    /// An estimate of the memory it holds, in bytes: its texts, the whole one and the one shown
    /// when cut, what its shaping keeps of each, its glyphs and its runs. Within some 12 % of what a
    /// text not cut holds, as measured; a cut text's whole layout is counted by its text alone.
    pub fn memory(&self) -> usize {
        let text = self.text.len() + self.cut.as_ref().map_or(0, |cut| cut.text.len());
        FIXED_MEMORY + text * MEMORY_PER_BYTE + self.paragraphs_shown().memory()
    }

    /// Lays the text out again in the box `bounds`, with the fonts that laid it out. The text is
    /// not shaped again, but when the box cuts it: then its start, up to the cut, is laid out
    /// again with the ellipsis.
    pub fn set_bounds(&mut self, fonts: &mut Fonts, bounds: TextBounds) {
        if bounds == self.bounds {
            return;
        }
        let before = self.width_of_lines();
        self.bounds = bounds;
        if self.width_of_lines() != before {
            self.whole.keep_shaping();
            self.whole.new = 0..self.whole.list.len();
        }
        self.fit(fonts);
        self.lay_out_all(fonts);
    }

    /// The bytes of the cluster under the point (`x`, `y`): the characters that one or more
    /// glyphs draw together, a letter and its marks, a ligature, an emoji sequence. None where no
    /// glyph is.
    pub fn cluster_at(&self, x: f32, y: f32) -> Option<Range<usize>> {
        self.paragraphs_shown().cluster_at(place(x), place(y))
    }

    /// The position nearest the point (`x`, `y`), where a click puts a caret: before or after the
    /// cluster under it, whichever side is nearer, in the cluster's direction. A number that is not one is taken as 0.
    pub fn position_at(&self, x: f32, y: f32) -> TextPosition {
        self.paragraphs_shown().position_at(place(x), place(y))
    }

    /// The caret at `position`: one pixel wide, as tall as its line.
    pub fn caret(&self, position: TextPosition) -> Rect {
        let paragraphs = self.paragraphs_shown();
        paragraphs.caret(paragraphs.settled(position))
    }

    /// The rectangles that show the bytes `range` selected, one per line and direction's piece.
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        self.selection_in(range, &(f32::NEG_INFINITY..f32::INFINITY))
    }

    /// Those of [`TextLayout::selection`] of the paragraphs that lie, in part, within `rows`, in pixels.
    pub(crate) fn selection_in(&self, range: Range<usize>, rows: &Range<f32>) -> Vec<Rect> {
        let paragraphs = self.paragraphs_shown();
        let at = |index| paragraphs.settled(TextPosition::at(index)).index;
        paragraphs.selected(at(range.start)..at(range.end), rows)
    }

    /// The box of the bytes `range` on their first line, and the byte where their part on it
    /// ends: `range`'s end when it lies on one line. An empty range gives the caret there, one
    /// pixel wide. A range of one direction on one line is boxed from its ends' carets rather than
    /// by a selection's walk of the whole line, a sixth of its cost on a line of 4,000 bytes
    /// (SlimeEngine's `docs/measurements.md`, M6d.5c2).
    pub fn first_line_box(&self, range: Range<usize>) -> (Rect, usize) {
        self.paragraphs_shown().first_line_box(range)
    }

    /// `position` as the text shown has one: at the start of the cluster that it falls in, within the text.
    pub(super) fn settled(&self, position: TextPosition) -> TextPosition {
        self.paragraphs_shown().settled(position)
    }

    pub(super) fn selection_moved(
        &self,
        selection: TextSelection,
        step: TextMove,
        extends: bool,
    ) -> TextSelection {
        self.paragraphs_shown().moved(selection, step, extends)
    }

    pub(super) fn piece_beside(&self, focus: TextPosition, piece: TextPiece) -> Range<usize> {
        self.paragraphs_shown()
            .piece_beside(self.shown(), focus, piece)
    }

    /// The lines of its paragraphs laid out, with their clusters, which a screen reader is told of.
    pub(crate) fn placed_lines(&self) -> impl Iterator<Item = PlacedLine<'_>> {
        let placed = self.paragraphs_shown().list.iter();
        placed.flat_map(|placed| {
            let paragraph = placed.laid_out();
            let lines = paragraph.into_iter().flat_map(|paragraph| {
                let lines = paragraph.lines.iter().map(|line| line.placed(placed));
                paragraph.shaped_lines().zip(lines)
            });
            lines.map(|(shaped, line)| PlacedLine {
                start: placed.text.start,
                left: placed.x + shaped.left(),
                text: line.text,
                top: line.top,
                bottom: line.bottom,
                shaped,
            })
        })
    }

    /// The paragraphs of the text shown.
    fn paragraphs_shown(&self) -> &Paragraphs {
        self.cut.as_ref().map_or(&self.whole, |cut| &cut.paragraphs)
    }

    /// The width that its lines are broken at, in pixels; none where the text alone breaks them.
    fn width_of_lines(&self) -> Option<f32> {
        // Shares of shares of a parent's width may pass what a number holds, and the shaping panics at a
        // line of no finite width: what is not a number takes the longest.
        self.bounds.width.map(|width| match width * self.scale {
            width if width.is_finite() => width.clamp(0.0, LONGEST_LINE),
            _ => LONGEST_LINE,
        })
    }

    /// Lays out the start of what is new in the text, or as much as the box shows, cuts it if the box asks, and
    /// places its paragraphs.
    fn fit(&mut self, fonts: &mut Fonts) {
        self.cut = match (self.width_of_lines(), self.bounds.max_lines) {
            (Some(width), Some(max)) => self.cut_to(fonts, width, max.get()),
            _ => None,
        };
        if self.cut.is_none() && !self.may_wait() {
            for index in 0..self.whole.list.len() {
                self.lay_out_one(fonts, index);
            }
        } else if self.cut.is_none() {
            let mut left = LAID_OUT_AT_ONCE;
            // Those of another text that wait there wait here too, or those below them would move.
            for index in self.whole.new.clone() {
                let placed = &self.whole.list[index];
                if placed.laid_out().is_none() {
                    let cost = placed.text.len() + A_PARAGRAPH;
                    // One at least, by which those that wait are measured.
                    if cost > left && left < LAID_OUT_AT_ONCE {
                        break;
                    }
                    left = left.saturating_sub(cost);
                    self.lay_out_one(fonts, index);
                }
            }
        }
        self.place();
    }

    /// Lays out its paragraph `index`, if it is not.
    fn lay_out_one(&mut self, fonts: &mut Fonts, index: usize) {
        let (width, direction) = (self.width_of_lines(), self.direction());
        let placed = &mut self.whole.list[index];
        let text = &self.text[placed.text.clone()];
        let shaped = match std::mem::replace(&mut placed.state, State::Waiting) {
            laid_out @ State::LaidOut(_) => {
                placed.state = laid_out;
                return;
            }
            State::Shaped(paragraph) => match Arc::try_unwrap(paragraph) {
                Ok(paragraph) => paragraph.shaped,
                Err(shared) => shared.shaped.clone(),
            },
            State::Waiting => {
                fonts.shape(StyledText::new(text, &self.style), self.scale, direction)
            }
        };
        let paragraph = Paragraph::new(fonts, shaped, text, width, self.style.alignment);
        fonts.note_fallback(text, &self.style, &paragraph);
        placed.state = State::LaidOut(Arc::new(paragraph));
    }

    /// Whether some of its paragraphs are not laid out.
    pub(crate) fn waits(&self) -> bool {
        self.cut.is_none() && self.whole.waits
    }

    /// Whether its text is one whose paragraphs may wait, whatever it has laid out: it takes the whole width of a
    /// box, which would otherwise change as a person goes through it.
    pub(crate) fn may_wait(&self) -> bool {
        let paragraphs = self.whole.list.len();
        paragraphs > 1 && self.text.len() + paragraphs * A_PARAGRAPH > LAID_OUT_WHOLE
    }

    /// Whether its paragraph `index` is not laid out.
    pub(super) fn is_waiting(&self, index: usize) -> bool {
        self.cut.is_none() && self.whole.list[index].laid_out().is_none()
    }

    /// The paragraphs that lie, in part, within `rows`, in pixels.
    pub(crate) fn paragraphs_in(&self, rows: &Range<f32>) -> Range<usize> {
        self.paragraphs_shown().in_rows(rows)
    }

    /// The first of the paragraphs `these` that is laid out, which a person saw, or the first of them.
    pub(crate) fn first_seen(&self, these: Range<usize>) -> usize {
        let list = &self.paragraphs_shown().list;
        let mut seen = these.clone();
        seen.find(|&index| list[index].laid_out().is_some())
            .unwrap_or(these.start)
            .min(list.len() - 1)
    }

    /// The paragraphs that an edit or a move of a caret at the byte `index` reads: its own, those beside it, and
    /// the nearest on each side that hold more than spaces, where a word is looked for.
    pub(crate) fn paragraphs_around(&self, index: usize) -> Vec<usize> {
        let paragraphs = self.paragraphs_shown();
        let own = paragraphs.holding(index);
        let Range { start, end } = paragraphs.list[own].text.clone();
        let text = self.shown();
        // The last letter above it, and the first below it.
        let above = text[..start].trim_end().len().checked_sub(1);
        let below = text.len() - text[end..].trim_start().len();
        let mut around = vec![own];
        around.extend(own.checked_sub(1));
        around.extend(above.map(|above| paragraphs.holding(above)));
        around.extend(Some(own + 1).filter(|&next| next < paragraphs.list.len()));
        around.extend(
            Some(below)
                .filter(|&at| at < text.len())
                .map(|at| paragraphs.holding(at)),
        );
        around
    }

    /// The y of the top of its paragraph `index`; none where it has fewer.
    pub(crate) fn top_of(&self, index: usize) -> Option<f32> {
        self.paragraphs_shown().list.get(index).map(Placed::top)
    }

    /// The paragraph at the height `y`: the first above it, the last below.
    pub(crate) fn paragraph_at(&self, y: f32) -> usize {
        self.paragraphs_shown().at(y)
    }

    /// The paragraph that is the one `index` of `before`, which may hold the text as it was before an edit: counted from
    /// the start above what changed, from the end below it.
    pub(crate) fn same_paragraph(&self, before: &Self, index: usize) -> usize {
        let (list, old) = (
            &self.paragraphs_shown().list,
            &before.paragraphs_shown().list,
        );
        let above = |each: &Placed| {
            each.text.start <= paragraph::same_start(self.text.as_bytes(), before.text.as_bytes())
        };
        if Arc::ptr_eq(&self.text, &before.text) || old.get(index).is_none_or(above) {
            return index;
        }
        list.len().saturating_sub(old.len() - index)
    }

    /// How many bytes its text shares with the start and the end of `text`.
    pub(super) fn bytes_shared(&self, text: &str) -> usize {
        paragraph::bytes_shared(&self.text, text)
    }

    /// How many of its paragraphs laid out are not `before`'s.
    #[cfg(test)]
    pub(super) fn laid_out_anew(&self, before: &Self) -> usize {
        let made = |placed: &Placed| match &placed.state {
            State::LaidOut(paragraph) => Some(Arc::as_ptr(paragraph)),
            _ => None,
        };
        let before: std::collections::HashSet<_> =
            before.whole.list.iter().filter_map(made).collect();
        let now = self.whole.list.iter().filter_map(made);
        now.filter(|each| !before.contains(each)).count()
    }

    /// Takes from `other`, the same text, its paragraphs `these` that wait here: as they are laid out in a box as
    /// wide, or their shaping alone.
    pub(super) fn take_these(&mut self, other: &Self, these: &[usize]) {
        let same_width = self.width_of_lines() == other.width_of_lines();
        for &index in these {
            let placed = &mut self.whole.list[index];
            if placed.laid_out().is_none()
                && let State::LaidOut(paragraph) = &other.whole.list[index].state
            {
                placed.state = if same_width {
                    State::LaidOut(Arc::clone(paragraph))
                } else {
                    State::Shaped(Arc::clone(paragraph))
                };
            }
        }
    }

    /// Lays out every paragraph shown.
    pub(super) fn lay_out_all(&mut self, fonts: &mut Fonts) {
        if self.waits() {
            self.lay_out_these(fonts, 0..self.whole.list.len());
        }
    }

    /// Lays out those of the paragraphs `these` that wait, and places all.
    pub(super) fn lay_out_these(
        &mut self,
        fonts: &mut Fonts,
        these: impl IntoIterator<Item = usize>,
    ) {
        for index in these {
            self.lay_out_one(fonts, index);
        }
        self.place();
    }

    /// Puts its paragraphs one below the other.
    fn place(&mut self) {
        self.gauge = self.gauge.or_else(|| Gauge::of(&self.whole.list));
        let (width, across, gauge) = (self.width_of_lines(), self.across(), self.gauge);
        self.whole.place(width, across, gauge);
    }

    /// Of what the widest line leaves beside a narrower one, the share that goes at the left of this one.
    fn across(&self) -> f32 {
        match self.style.alignment {
            Alignment::Center => 0.5,
            Alignment::End if !self.right_to_left => 1.0,
            Alignment::Start | Alignment::Justify if self.right_to_left => 1.0,
            _ => 0.0,
        }
    }

    fn direction(&self) -> Direction {
        if self.right_to_left {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        }
    }

    /// The text cut to `max` lines of `width` pixels, if it holds more, or if its last line
    /// shown is wider.
    fn cut_to(&mut self, fonts: &mut Fonts, width: f32, max: usize) -> Option<Cut> {
        // The paragraph that the last line shown is in, how many lines lie above it, and whether the text goes on
        // below that line.
        let (mut above, mut paragraph) = (0, 0);
        let (line, goes_on) = loop {
            self.lay_out_one(fonts, paragraph);
            let lines = self.whole.list[paragraph].laid_out()?.lines.len();
            // A text that ends in a line break ends in an empty line, which shows nothing.
            let rest = &self.whole.list[paragraph + 1..];
            let is_last = match rest {
                [] => true,
                [last] => last.text.is_empty(),
                _ => false,
            };
            if above + lines >= max {
                break (max - above - 1, above + lines > max || !is_last);
            }
            if is_last {
                break (lines - 1, false);
            }
            above += lines;
            paragraph += 1;
        };
        let start = self.whole.list[paragraph].text.start;
        let last = self.whole.list[paragraph].laid_out()?.shaped.line(line)?;
        if !goes_on && last.advance() <= width + SLACK {
            return None;
        }
        let range = last.text();
        let range = start + range.start..start + range.end.min(self.text.len() - start);
        // A cut falls between clusters, never within one, which would part a letter from its
        // marks.
        let mut ends: Vec<usize> = last
            .cluster_runs()
            .flat_map(|run| run.clusters().map(|cluster| start + cluster.text.start))
            .filter(|&start| start > range.start)
            .chain([range.end])
            .collect();
        ends.sort_unstable();
        ends.dedup();
        let direction = self.direction();
        let ellipsis = ellipsis(fonts, &self.style, self.scale, direction);
        // The longest start of the line that fits with the ellipsis, laid out alone: shaped again,
        // since a letter of Arabic before a cut takes its final form.
        let fits = |layout: &Self, fonts: &mut Fonts, end: usize| {
            let piece = cut_text(&layout.text[range.start..end], ellipsis);
            let mut alone = fonts.shape(
                StyledText::new(&piece, &layout.style),
                layout.scale,
                direction,
            );
            alone.break_lines(None, Alignment::Start);
            alone.width() <= width + SLACK
        };
        let mut low = 0;
        let mut high = ends.len();
        while low < high {
            let middle = (low + high) / 2;
            if fits(self, fonts, ends[middle]) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        // Where none fits, the line shows the ellipsis alone.
        let mut end = low.checked_sub(1).map_or(range.start, |index| ends[index]);
        loop {
            let at = self.text[..end].trim_end().len();
            // What the spaces before the cut leave may end in a paragraph above.
            let cut = self.whole.holding(at.saturating_sub(1));
            let start = self.whole.list[cut].text.start;
            let text = cut_text(&self.text[start..at], ellipsis);
            let shaped = fonts.shape(StyledText::new(&text, &self.style), self.scale, direction);
            let last = Paragraph::new(fonts, shaped, &text, Some(width), self.style.alignment);
            let above = self.whole.list[..cut].iter().filter_map(Placed::laid_out);
            let lines: usize = above.map(|paragraph| paragraph.lines.len()).sum();
            // Shaped again, the start may break into more lines than it did in the whole text.
            if lines + last.lines.len() <= max || end <= range.start {
                fonts.note_fallback(&text, &self.style, &last);
                let mut paragraphs = self.whole.cut(cut, &text, last);
                paragraphs.place(Some(width), self.across(), None);
                return Some(Cut {
                    at,
                    text: self.text[..start].to_owned() + &text,
                    paragraphs,
                });
            }
            end = ends
                .iter()
                .rev()
                .find(|&&candidate| candidate < end)
                .copied()
                .unwrap_or(range.start);
        }
    }
}

/// `start` with `ellipsis`, the spaces before it left out.
fn cut_text(start: &str, ellipsis: &str) -> String {
    let mut text = start.trim_end().to_owned();
    text.push_str(ellipsis);
    text
}

/// The ellipsis, or three full stops when the fonts of `style` have no glyph for it but have one
/// for the full stop, as some fonts of games; the ellipsis, missing, when they have neither.
fn ellipsis(
    fonts: &mut Fonts,
    style: &TextStyle,
    scale: f32,
    direction: Direction,
) -> &'static str {
    let mut drawn = |text: &str| {
        let mut alone = fonts.shape(StyledText::new(text, style), scale, direction);
        alone.break_lines(None, Alignment::Start);
        alone.is_drawn_whole()
    };
    if drawn(ELLIPSIS) || !drawn(FULL_STOPS) {
        ELLIPSIS
    } else {
        FULL_STOPS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test font of Latin, Noto Sans, registered alone.
    fn latin(fonts: &mut Fonts) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
        fonts
            .register(std::fs::read(path).expect("a test font"))
            .expect("a font");
    }

    fn style(family: &str) -> TextStyle {
        TextStyle {
            fonts: vec![family.to_owned()],
            locale: Some("en".to_owned()),
            ..TextStyle::default()
        }
    }

    #[test]
    fn without_the_system_s_fonts_what_no_font_has_is_missing() {
        let mut fonts = Fonts::new();
        latin(&mut fonts);
        let style = style("Noto Sans");
        // Georgian, which Noto Sans does not hold.
        let layout = fonts.lay_out(
            StyledText::new("ქართული", &style),
            1.0,
            TextBounds::default(),
        );
        let glyphs: Vec<u32> = layout
            .runs()
            .flat_map(|run| run.glyphs().map(|glyph| glyph.id))
            .collect();
        assert_eq!(glyphs, [0; 7]);
        assert!(fonts.found("ქართული", &style.fonts, Some("en")).is_empty());
    }

    #[test]
    fn a_stack_of_families_that_the_fonts_lack_draws_nothing() {
        let mut fonts = Fonts::new();
        latin(&mut fonts);
        let layout = fonts.lay_out(
            StyledText::new("Docked", &style("Noto Sanss")),
            1.0,
            TextBounds::default(),
        );
        assert!(layout.runs().next().is_none());
        assert_eq!(layout.width(), 0.0);
    }

    /// The family of the first run of `text`, laid out in a stack that names no font.
    fn fallen_back(fonts: &mut Fonts, text: &str) -> Option<String> {
        let layout = fonts.lay_out(
            StyledText::new(text, &style("No Such Family")),
            1.0,
            TextBounds::default(),
        );
        let run = layout.runs().next()?;
        run.glyphs()
            .all(|glyph| glyph.id != 0)
            .then(|| fonts.family(run.font).to_owned())
    }

    /// Where the system has fonts for Greek and Japanese: fontconfig's on Linux, which the dev
    /// shell loads, and DirectWrite's on Windows. Without them, the test says so and checks
    /// nothing.
    #[test]
    fn the_system_s_font_for_a_writing_system_is_found_once_whatever_came_before() {
        let greek = "Ελληνικά";
        let mut alone = Fonts::with_system_fonts();
        let Some(family) = fallen_back(&mut alone, greek) else {
            eprintln!("the system gives no font for Greek here: nothing to fall back on");
            return;
        };
        let mut after = Fonts::with_system_fonts();
        if fallen_back(&mut after, "日本語のテキスト").is_none() {
            eprintln!("the system gives no font for Japanese here: nothing to fall back on");
            return;
        }
        assert_eq!(fallen_back(&mut after, greek).as_ref(), Some(&family));
        // Named for Greek from then on, for that language: the system is not asked again.
        let stack = ["No Such Family".to_owned()];
        assert_eq!(
            after.found(greek, &stack, Some("en")),
            [(0..greek.len(), family)]
        );
        assert!(after.found(greek, &stack, Some("de")).is_empty());
    }
}
