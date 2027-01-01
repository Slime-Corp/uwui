//! Text laid out: shaped, ordered, broken into lines, aligned, and cut with an ellipsis where its
//! box asks.

use std::ops::Range;

use crate::Rect;

use super::fonts::{FontId, Fonts};
use super::raster::{GlyphKey, Representation};
use super::selection::TextPosition;
use super::shaping::{Shaped, ShapedLine};
use super::style::{Direction, StyledText, TextBounds, TextStyle};

/// The character that ends a text cut to its box, and what ends it when the fonts lack it.
const ELLIPSIS: &str = "…";
const FULL_STOPS: &str = "...";

/// What a laid-out text holds in memory, in bytes: a part of fixed size, then so much per byte of
/// its texts, per glyph and per run beyond the glyphs and runs that [`TextLayout`] gathers. Fitted
/// to what a counting allocator measured of labels and paragraphs of seven writing systems, not
/// cut, kept within 12 % of it (SlimeEngine's `docs/measurements.md`, M6b.2).
const FIXED_MEMORY: usize = 3 << 10;
const MEMORY_PER_BYTE: usize = 50;
const SHAPED_PER_GLYPH: usize = 4;
const SHAPED_PER_RUN: usize = 350;

/// How much wider than its box a line may be, in pixels, before it is taken as wider: the widths
/// that shaping adds up are not exact.
const SLACK: f32 = 0.01;

/// The longest line of a box, in pixels, which holds millions of letters.
const LONGEST_LINE: f32 = 1e8;

/// A text laid out in a box ([`Fonts::lay_out`]): shaped, put in the order that its directions
/// give, broken into lines and aligned, at a scale. Its coordinates are pixels of the screen, the
/// logical pixels of the style and the box times the scale, from the box's top left corner, y down.
///
/// A text that its box cuts shows its start and an ellipsis ([`TextLayout::shown`]): the lines,
/// the glyphs and every position that the layout gives or takes are those of the text shown.
#[derive(Clone)]
pub struct TextLayout {
    text: String,
    style: TextStyle,
    scale: f32,
    bounds: TextBounds,
    /// The whole text, shaped, broken into lines for the box's width.
    whole: Shaped,
    /// The text cut, when it is: where, and what is shown.
    cut: Option<Cut>,
    lines: Vec<TextLine>,
    runs: Vec<GlyphRun>,
    /// What [`TextLayout::reach`] gives.
    reach: Option<Rect>,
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
    layout: Shaped,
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
    /// Whether the text breaks it, rather than the box: its paragraph ends there.
    ends_paragraph: bool,
    /// How many runs of glyphs it has.
    runs: usize,
}

/// A paragraph of a laid-out text ([`TextLayout::paragraphs`]).
#[derive(Clone, Copy, Debug)]
pub struct TextParagraph<'a> {
    /// At least one.
    lines: &'a [TextLine],
    runs: &'a [GlyphRun],
}

impl<'a> TextParagraph<'a> {
    /// The bytes of the text shown that it holds, the line break that ends it among them.
    pub fn text(&self) -> Range<usize> {
        self.lines[0].text.start..self.lines[self.lines.len() - 1].text.end
    }

    /// The y of its top, where the paragraph before it ends. An estimate, as its bottom is, below a paragraph
    /// that is not laid out.
    pub fn top(&self) -> f32 {
        self.lines[0].top
    }

    /// The y of its bottom.
    pub fn bottom(&self) -> f32 {
        self.lines[self.lines.len() - 1].bottom
    }

    /// Its lines, top to bottom; none for a paragraph not laid out yet, whose height is then an estimate. Every
    /// one is laid out today; those of a long text that nobody sees will wait.
    pub fn lines(&self) -> Option<&'a [TextLine]> {
        Some(self.lines)
    }

    /// Its glyphs, by runs of one face, size and direction, line by line, left to right in each; none for a
    /// paragraph not laid out yet.
    pub fn runs(&self) -> Option<&'a [GlyphRun]> {
        Some(self.runs)
    }
}

/// Glyphs of one face, size and direction, in the order they are drawn.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GlyphRun {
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
    /// The glyphs, from left to right.
    pub glyphs: Vec<Glyph>,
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

impl GlyphRun {
    /// The run's glyphs as they are drawn, each at a whole pixel and a key that holds the rest.
    pub fn placed(&self) -> impl Iterator<Item = PlacedGlyph> + '_ {
        self.glyphs.iter().map(|glyph| {
            let (key, x) =
                GlyphKey::at(self.font, glyph.id, self.size, glyph.x, self.representation);
            PlacedGlyph {
                key,
                x,
                y: glyph.y.round() as i32,
            }
        })
    }
}

impl Fonts {
    /// Lays out `text` at `scale` pixels of the screen per logical pixel, in the box `bounds`.
    pub fn lay_out(&mut self, text: StyledText<'_>, scale: f32, bounds: TextBounds) -> TextLayout {
        let style = text.style();
        self.check(&style.fonts);
        let whole = self.shape(text, scale, style.direction);
        let mut layout = TextLayout {
            text: text.text().to_owned(),
            style: style.clone(),
            scale,
            bounds,
            whole,
            cut: None,
            lines: Vec::new(),
            runs: Vec::new(),
            reach: None,
        };
        layout.fit(self);
        self.note_fallback(
            layout.shown(),
            &style.fonts,
            style.locale.as_deref(),
            &layout.runs,
        );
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
        self.cut.as_ref().map_or(&self.text, |cut| &cut.text)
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
        self.shaped().width()
    }

    /// The box that its glyphs lie in, from its origin: where its lines are drawn, which an
    /// alignment and a text written from right to left move across the box it is laid out in,
    /// without moving the box ([`TextLayout::width`]), as far as their glyphs' advances reach,
    /// without the spaces that end a line. Empty for a text of no glyph but spaces.
    pub fn drawn_box(&self) -> Rect {
        let layout = self.shaped();
        let right_to_left = layout.is_right_to_left();
        // A line reaches from the first glyph of its runs to the advance of the last, less the
        // spaces that end it, at its right from left to right and its left from right to left: its
        // metrics give the width that it is aligned in, not that of its glyphs.
        let box_of = |line: ShapedLine<'_>| {
            let (mut start, mut end, spaces) = line.reach()?;
            if right_to_left {
                start += spaces;
            } else {
                end -= spaces;
            }
            let (top, bottom) = (line.top(), line.bottom());
            (end > start).then(|| Rect::new(start, top, end - start, bottom - top))
        };
        layout
            .lines()
            .filter_map(box_of)
            .reduce(|box_of, line| {
                let x = box_of.x.min(line.x);
                let y = box_of.y.min(line.y);
                Rect::new(
                    x,
                    y,
                    (box_of.x + box_of.width).max(line.x + line.width) - x,
                    (box_of.y + box_of.height).max(line.y + line.height) - y,
                )
            })
            .unwrap_or_default()
    }

    /// A box that no glyph draws past, from its origin, larger than what they draw: each glyph where
    /// it is placed, a mark stacked far above its line too, with the farthest that its face draws from
    /// an origin. None for a text of no glyph.
    pub(crate) fn reach(&self) -> Option<Rect> {
        self.reach
    }

    /// The height of its lines together.
    pub fn height(&self) -> f32 {
        self.shaped().height()
    }

    /// Whether the text is written from right to left, as its style's direction or its first
    /// letter that has a direction says.
    pub fn is_right_to_left(&self) -> bool {
        self.shaped().is_right_to_left()
    }

    /// Its paragraphs, top to bottom: what lies between two line breaks of its text, a text without one being a
    /// single paragraph.
    pub fn paragraphs(&self) -> impl Iterator<Item = TextParagraph<'_>> {
        let mut runs = self.runs.as_slice();
        self.lines
            .chunk_by(|line, _| !line.ends_paragraph)
            .map(move |lines| {
                let held = lines.iter().map(|line| line.runs).sum();
                let (own, rest) = runs.split_at(held);
                runs = rest;
                TextParagraph { lines, runs: own }
            })
    }

    /// The lines of its paragraphs laid out, top to bottom.
    pub fn lines(&self) -> impl Iterator<Item = &TextLine> {
        self.lines.iter()
    }

    /// The glyphs of its paragraphs laid out, by runs of one face, size and direction, line by line, left to right
    /// in each.
    pub fn runs(&self) -> impl Iterator<Item = &GlyphRun> {
        self.runs.iter()
    }

    /// An estimate of the memory it holds, in bytes: its texts, the whole one and the one shown
    /// when cut, what its shaping keeps of each, its glyphs and its runs. Within some 12 % of what a
    /// text not cut holds, as measured; a cut text's whole layout is counted by its text alone.
    pub fn memory(&self) -> usize {
        let glyphs: usize = self.runs.iter().map(|run| run.glyphs.len()).sum();
        let text = self.text.len() + self.cut.as_ref().map_or(0, |cut| cut.text.len());
        FIXED_MEMORY
            + text * MEMORY_PER_BYTE
            + glyphs * (size_of::<Glyph>() + SHAPED_PER_GLYPH)
            + self.runs.len() * (size_of::<GlyphRun>() + SHAPED_PER_RUN)
            + self.lines.len() * size_of::<TextLine>()
    }

    /// Lays the text out again in the box `bounds`, with the fonts that laid it out. The text is
    /// not shaped again, but when the box cuts it: then its start, up to the cut, is laid out
    /// again with the ellipsis.
    pub fn set_bounds(&mut self, fonts: &mut Fonts, bounds: TextBounds) {
        if bounds != self.bounds {
            self.bounds = bounds;
            self.fit(fonts);
        }
    }

    /// The bytes of the cluster under the point (`x`, `y`): the characters that one or more
    /// glyphs draw together, a letter and its marks, a ligature, an emoji sequence. None where no
    /// glyph is.
    pub fn cluster_at(&self, x: f32, y: f32) -> Option<Range<usize>> {
        self.shaped().cluster_at(x, y)
    }

    /// The position nearest the point (`x`, `y`), where a click puts a caret: before or after the
    /// cluster under it, whichever side is nearer, in the cluster's direction.
    pub fn position_at(&self, x: f32, y: f32) -> TextPosition {
        self.shaped().position_at(x, y)
    }

    /// The caret at `position`: one pixel wide, as tall as its line.
    pub fn caret(&self, position: TextPosition) -> Rect {
        self.shaped().caret(position)
    }

    /// The rectangles that show the bytes `range` selected, one per line and direction's piece.
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        self.shaped().selected(range)
    }

    /// The box of the bytes `range` on their first line, and the byte where their part on it
    /// ends: `range`'s end when it lies on one line. An empty range gives the caret there, one
    /// pixel wide. A range of one direction on one line is boxed from its ends' carets rather than
    /// by a selection's walk of the whole line, a sixth of its cost on a line of 4,000 bytes
    /// (SlimeEngine's `docs/measurements.md`, M6d.5c2).
    pub fn first_line_box(&self, range: Range<usize>) -> (Rect, usize) {
        self.shaped().first_line_box(range)
    }

    /// The lines of its paragraphs laid out, with their clusters, which a screen reader is told of.
    pub(crate) fn shaped_lines(&self) -> impl Iterator<Item = ShapedLine<'_>> {
        self.shaped().lines()
    }

    /// The shaping of the text shown.
    pub(super) fn shaped(&self) -> &Shaped {
        self.cut.as_ref().map_or(&self.whole, |cut| &cut.layout)
    }

    /// Breaks the lines for the box, cuts the text if the box asks, aligns, and gathers the
    /// lines and the glyphs shown.
    fn fit(&mut self, fonts: &mut Fonts) {
        // Shares of shares of a parent's width may pass what a number holds, and the shaping panics at a
        // line of no finite width: what is not a number takes the longest.
        let width = self.bounds.width.map(|width| match width * self.scale {
            width if width.is_finite() => width.clamp(0.0, LONGEST_LINE),
            _ => LONGEST_LINE,
        });
        self.whole.break_lines(width);
        self.whole.align(self.style.alignment);
        self.cut = match (width, self.bounds.max_lines) {
            (Some(width), Some(max)) => self.cut_to(fonts, width, max.get()),
            _ => None,
        };
        self.gather(fonts);
    }

    /// The text cut to `max` lines of `width` pixels, if it holds more, or if its last line
    /// shown is wider.
    fn cut_to(&mut self, fonts: &mut Fonts, width: f32, max: usize) -> Option<Cut> {
        let mut lines = self.whole.len();
        // A text that ends in a line break ends in an empty line, which shows nothing.
        if lines > 1 && (self.whole.line(lines - 1)).is_some_and(|line| line.text().is_empty()) {
            lines -= 1;
        }
        let last = self.whole.line(lines.min(max).checked_sub(1)?)?;
        if lines <= max && last.advance() <= width + SLACK {
            return None;
        }
        let range = last.text();
        // A cut falls between clusters, never within one, which would part a letter from its
        // marks.
        let mut ends: Vec<usize> = last
            .cluster_runs()
            .flat_map(|run| {
                run.clusters()
                    .map(|cluster| cluster.text.start)
                    .collect::<Vec<_>>()
            })
            .filter(|&start| start > range.start)
            .chain([range.end])
            .collect();
        ends.sort_unstable();
        ends.dedup();
        let direction = if self.whole.is_right_to_left() {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        let ellipsis = ellipsis(fonts, &self.style, self.scale, direction);
        // The longest start of the line that fits with the ellipsis, laid out alone: shaped again,
        // since a letter of Arabic before a cut takes its final form.
        let fits = |layout: &mut Self, fonts: &mut Fonts, end: usize| {
            let piece = cut_text(&layout.text[range.start..end], ellipsis);
            let mut alone = fonts.shape(
                StyledText::new(&piece, &layout.style),
                layout.scale,
                direction,
            );
            alone.break_lines(None);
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
            let text = cut_text(&self.text[..end], ellipsis);
            let mut layout =
                fonts.shape(StyledText::new(&text, &self.style), self.scale, direction);
            layout.break_lines(Some(width));
            layout.align(self.style.alignment);
            // Shaped again, the start may break into more lines than it did in the whole text.
            if layout.len() <= max || end <= range.start {
                return Some(Cut {
                    at: self.text[..end].trim_end().len(),
                    text,
                    layout,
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

    /// The lines and glyph runs of the text shown.
    fn gather(&mut self, fonts: &mut Fonts) {
        let layout = self.cut.as_ref().map_or(&self.whole, |cut| &cut.layout);
        self.lines.clear();
        self.runs.clear();
        // The edges of what the glyphs reach: left, top, right, bottom.
        let mut reached = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for line in layout.lines() {
            let before = self.runs.len();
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
                        reached = [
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
                self.runs.push(GlyphRun {
                    font,
                    size,
                    representation,
                    right_to_left: run.is_right_to_left(),
                    text: run.text(),
                    glyphs,
                });
            }
            self.lines.push(TextLine {
                text: line.text(),
                baseline: line.baseline(),
                top: line.top(),
                bottom: line.bottom(),
                ends_paragraph: line.ends_paragraph(),
                runs: self.runs.len() - before,
            });
        }
        let [left, top, right, bottom] = reached;
        // Two pixels more: each glyph, and the text, drawn from a whole pixel, and the pixels that an
        // outline's edges cover in part.
        self.reach = (left <= right).then(|| {
            Rect::new(
                left - 2.0,
                top - 2.0,
                right - left + 4.0,
                bottom - top + 4.0,
            )
        });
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
        alone.break_lines(None);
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
            .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id))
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
        run.glyphs
            .iter()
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
