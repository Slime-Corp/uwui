//! The library that shapes, orders and breaks text, and finds fonts: parley, and its fontique. Nothing outside
//! this module names either, so that uwui's own text takes their place here (`docs/rules/text.md`).
//!
//! It gives a [`Shaped`], one piece of text, whose lines, glyphs, carets and selections are told in uwui's own
//! types, in pixels of the screen from its top left corner. [`TextLayout`](super::TextLayout) is made of them.

use std::borrow::Cow;
use std::ops::Range;

use parley::fontique::{Blob, Collection, CollectionOptions, SourceCache};
use parley::{
    Affinity as ParleyAffinity, Alignment as ParleyAlignment, AlignmentOptions, BaseDirection,
    BoundingBox, BreakReason, Cluster, Cursor, FontContext, FontData, FontFamily, FontFamilyName,
    FontFeatures, FontStyle, FontWeight, Language, Layout, LayoutContext, Line, LineHeight,
    PositionedLayoutItem, Run, Selection, StyleProperty,
};

use super::fonts::FontBytes;
use super::selection::{Affinity, TextMove, TextPiece, TextPosition, TextSelection};
use super::style::{Alignment, Direction, StyledText};
use crate::Rect;

/// The fonts that text is shaped with, and what shaping one text leaves for the next.
pub(super) struct Shaper {
    fonts: FontContext,
    layouts: LayoutContext<()>,
}

impl Shaper {
    /// A shaper without a font, or with the system's.
    pub(super) fn new(system_fonts: bool) -> Self {
        Self {
            fonts: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts,
                }),
                source_cache: SourceCache::default(),
            },
            layouts: LayoutContext::new(),
        }
    }

    /// Adds the fonts that `bytes` hold, and gives the names of their families, each once; none where the bytes
    /// hold no font.
    pub(super) fn register(&mut self, bytes: FontBytes) -> Option<Vec<String>> {
        let collection = &mut self.fonts.collection;
        let registered = collection.register_fonts(Blob::new(bytes), None);
        if registered.is_empty() {
            return None;
        }
        let mut names = Vec::new();
        for (family, _) in registered {
            if let Some(info) = collection.family(family) {
                let name = info.name().to_owned();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Some(names)
    }

    /// Whether there is a family named `name`.
    pub(super) fn has_family(&mut self, name: &str) -> bool {
        self.fonts.collection.family_id(name).is_some()
    }

    /// `text` shaped at `scale`, in `direction`, its lines not broken yet. The fonts of a range of it are those
    /// that its style names, then, for each piece of `found`, the family that the system gave for it before.
    pub(super) fn shape(
        &mut self,
        text: StyledText<'_>,
        scale: f32,
        direction: Direction,
        found: &[(Range<usize>, String)],
    ) -> Shaped {
        let given = bounded(text.text());
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, &given, scale, true);
        builder.set_base_direction(match direction {
            Direction::Auto => BaseDirection::Auto,
            Direction::LeftToRight => BaseDirection::Ltr,
            Direction::RightToLeft => BaseDirection::Rtl,
        });
        // One style for the whole text, until several are drawn: that of a range would be pushed on it here.
        let style = text.style();
        builder.push_default(families(&style.fonts, None));
        for (range, family) in found {
            builder.push(families(&style.fonts, Some(family)), range.clone());
        }
        builder.push_default(StyleProperty::FontSize(style.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight)));
        if style.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        builder.push_default(StyleProperty::LineHeight(LineHeight::MetricsRelative(
            style.line_height,
        )));
        if let Some(locale) = &style.locale {
            builder.push_default(StyleProperty::Locale(Language::parse(locale).ok()));
        }
        if !style.features.is_empty() {
            // As CSS's `font-feature-settings` writes them, which parley reads.
            let features: Vec<String> = style
                .features
                .iter()
                .map(|tag| format!("\"{tag}\" 1"))
                .collect();
            builder.push_default(StyleProperty::FontFeatures(FontFeatures::Source(
                Cow::Owned(features.join(", ")),
            )));
        }
        Shaped(builder.build(&given))
    }
}

/// The most isolates, pieces of text whose direction is set apart, that lie within one another (Unicode's UAX #9,
/// `max_depth`): a deeper one changes nothing.
const DEEPEST_ISOLATE: usize = 125;

/// The most isolates of a text that its *overrides*, marks that force a direction on what follows, are kept with.
const MOST_ISOLATES_IN_OVERRIDES: usize = 1000;

/// `text` with no more marks of direction than parley takes in a time that grows as the text does: 0.14.0 looks
/// through the rest of the paragraph for the direction of each isolate that takes its first letter's, and for the
/// end of each one within an override, seconds for a hostile text of 100 kB. Each mark replaced gives way to another
/// of as many bytes, so that every place in the text holds:
///
/// - an isolate too deep to change anything says a direction rather than asks for it, which shows the same;
/// - past [`MOST_ISOLATES_IN_OVERRIDES`], an override is an embedding, which shows its letters in their own
///   direction: no text that a person writes has so many.
///
/// Both go with the version of parley that holds its corrections 1051 and 1052.
fn bounded(text: &str) -> Cow<'_, str> {
    const FIRST_STRONG_ISOLATE: char = '\u{2068}';
    // Each mark starts with this byte, which few texts hold as often.
    let marks = text.bytes().filter(|&byte| byte == 0xe2).count();
    if marks <= DEEPEST_ISOLATE {
        return Cow::Borrowed(text);
    }
    let is_isolate = |each: char| matches!(each, '\u{2066}'..=FIRST_STRONG_ISOLATE);
    let isolates = text.chars().filter(|&each| is_isolate(each)).count();
    if isolates <= DEEPEST_ISOLATE {
        return Cow::Borrowed(text);
    }
    let mut depth = 0_usize;
    let replaced = text.chars().map(|each| {
        let given = match each {
            FIRST_STRONG_ISOLATE if depth >= DEEPEST_ISOLATE => '\u{2066}',
            '\u{202d}' if isolates > MOST_ISOLATES_IN_OVERRIDES => '\u{202a}',
            '\u{202e}' if isolates > MOST_ISOLATES_IN_OVERRIDES => '\u{202b}',
            _ => each,
        };
        match each {
            '\u{2069}' => depth = depth.saturating_sub(1),
            // What ends a paragraph ends its isolates.
            '\n' | '\r' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2029}' => depth = 0,
            _ if is_isolate(each) => depth += 1,
            _ => {}
        }
        given
    });
    Cow::Owned(replaced.collect())
}

/// The families of `stack`, then `extra`, as parley names them.
fn families<'a>(stack: &'a [String], extra: Option<&'a String>) -> StyleProperty<'a, ()> {
    let names = stack.iter().chain(extra);
    let named = names.map(|name| FontFamilyName::Named(Cow::Borrowed(name.as_str())));
    StyleProperty::FontFamily(FontFamily::List(named.collect()))
}

/// A font of a file, as the shaper read it.
#[derive(Clone)]
pub(super) struct FontFile(FontData);

impl FontFile {
    /// The file's bytes.
    pub(super) fn data(&self) -> &[u8] {
        self.0.data.data()
    }

    /// Its place in the file.
    pub(super) fn index(&self) -> u32 {
        self.0.index
    }

    /// A number of its file's own among those read.
    pub(super) fn id(&self) -> u64 {
        self.0.data.id()
    }
}

/// A text shaped: its glyphs, their order, and the lines that it is broken into.
#[derive(Clone)]
pub(super) struct Shaped(Layout<()>);

impl Shaped {
    /// Breaks its lines at `width` pixels, or, for none, where the text does alone, and places them by
    /// `alignment` across that width, or across its widest line.
    pub(super) fn break_lines(&mut self, width: Option<f32>, alignment: Alignment) {
        let alignment = match alignment {
            Alignment::Start => ParleyAlignment::Start,
            Alignment::End => ParleyAlignment::End,
            Alignment::Center => ParleyAlignment::Center,
            Alignment::Justify => ParleyAlignment::Justify,
        };
        self.0.set_alignment(alignment, AlignmentOptions::default());
        self.0.break_all_lines(width);
    }

    /// The width of its widest line, without the spaces that end a line.
    pub(super) fn width(&self) -> f32 {
        self.0.width()
    }

    /// The height of its lines together.
    pub(super) fn height(&self) -> f32 {
        self.0.height()
    }

    /// Whether it is written from right to left.
    pub(super) fn is_right_to_left(&self) -> bool {
        self.0.is_rtl()
    }

    /// How many lines it has.
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// Its line at `index`.
    pub(super) fn line(&self, index: usize) -> Option<ShapedLine<'_>> {
        self.0.get(index).map(ShapedLine)
    }

    /// Its lines, top to bottom.
    pub(super) fn lines(&self) -> impl Iterator<Item = ShapedLine<'_>> {
        self.0.lines().map(ShapedLine)
    }

    /// Whether it has a glyph, and every one is its font's own: none stands for a character that it lacks.
    pub(super) fn is_drawn_whole(&self) -> bool {
        let clusters = (self.0.lines())
            .flat_map(|line| line.runs())
            .flat_map(|run| run.clusters());
        let mut glyphs = clusters.flat_map(|cluster| cluster.glyphs()).peekable();
        glyphs.peek().is_some() && glyphs.all(|glyph| glyph.id != 0)
    }

    /// The bytes of the cluster under a point; none where no glyph is.
    pub(super) fn cluster_at(&self, x: f32, y: f32) -> Option<Range<usize>> {
        Cluster::from_point_exact(&self.0, x, y).map(|(cluster, _)| cluster.text_range())
    }

    /// The position nearest a point.
    pub(super) fn position_at(&self, x: f32, y: f32) -> TextPosition {
        position(Cursor::from_point(&self.0, x, y))
    }

    /// The caret at `position`, one pixel wide.
    pub(super) fn caret(&self, position: TextPosition) -> Rect {
        rect(self.cursor(position).geometry(&self.0, 1.0))
    }

    /// The rectangles that show the bytes `range` selected, line by line.
    pub(super) fn selected(&self, range: Range<usize>) -> Vec<Rect> {
        let boxes = self.selection(range.start, range.end).geometry(&self.0);
        boxes.into_iter().map(|(bounds, _)| rect(bounds)).collect()
    }

    /// The box of the bytes `range` on their first line, and where their part on it ends
    /// ([`TextLayout::first_line_box`](super::TextLayout::first_line_box)).
    pub(super) fn first_line_box(&self, range: Range<usize>) -> (Rect, usize) {
        let layout = &self.0;
        let start = Cursor::from_byte_index(layout, range.start, ParleyAffinity::Downstream);
        let first = (!range.is_empty())
            .then(|| Cluster::from_byte_index(layout, range.start))
            .flatten();
        let Some(first) = first else {
            return (rect(start.geometry(layout, 1.0)), range.start);
        };
        let line = first.path().line_index();
        let rtl = first.is_rtl();
        let line_end = first.line().text_range().end;
        let end = range.end.min(line_end);
        // A caret at a line's end that a break follows stands at the next line's start: the walk
        // then boxes the line's end.
        let last_line = line + 1 == layout.len();
        // One direction on one line: the clusters between, read in logical order.
        let mut cluster = Some(first);
        let mut one_direction = end < line_end || last_line;
        while one_direction && let Some(each) = cluster.filter(|each| each.text_range().start < end)
        {
            if each.path().line_index() != line || each.is_rtl() != rtl {
                one_direction = false;
                break;
            }
            cluster = each.next_logical();
        }
        if one_direction {
            let a = start.geometry(layout, 1.0);
            let b = Cursor::from_byte_index(layout, end, ParleyAffinity::Upstream)
                .geometry(layout, 1.0);
            let bounds = BoundingBox::new(
                a.x0.min(b.x0),
                a.y0.min(b.y0),
                a.x0.max(b.x0),
                a.y1.max(b.y1),
            );
            return (rect(bounds), end);
        }
        let mut union: Option<BoundingBox> = None;
        self.selection(range.start, end)
            .geometry_with(layout, |bounds, each| {
                if each == line {
                    union = Some(union.map_or(bounds, |union| union.union(bounds)));
                }
            });
        (rect(union.unwrap_or(start.geometry(layout, 1.0))), end)
    }

    /// `position` as the text has one: at the start of the cluster that it falls in, within the text.
    pub(super) fn settled(&self, position: TextPosition) -> TextPosition {
        self::position(self.cursor(position))
    }

    /// `selection` after `step`, its anchor kept where it `extends`.
    pub(super) fn moved(
        &self,
        selection: TextSelection,
        step: TextMove,
        extends: bool,
    ) -> TextSelection {
        type Move = fn(&Selection, &Layout<()>, bool) -> Selection;
        let to: Move = match step {
            TextMove::Left => Selection::previous_visual,
            TextMove::Right => Selection::next_visual,
            TextMove::WordLeft => Selection::previous_visual_word,
            TextMove::WordRight => Selection::next_visual_word,
            TextMove::LineStart => Selection::line_start,
            TextMove::LineEnd => Selection::line_end,
            TextMove::Up | TextMove::Down => {
                return self.moved_by_line(selection, step == TextMove::Down, extends);
            }
            TextMove::TextStart | TextMove::TextEnd => {
                let (index, affinity) = match step {
                    TextMove::TextStart => (0, Affinity::Downstream),
                    _ => (self.0.text_len(), Affinity::Upstream),
                };
                let end = self.settled(TextPosition { index, affinity });
                return selection.to(end, extends);
            }
        };
        let ends = [selection.anchor(), selection.focus()].map(|end| self.cursor(end));
        let moved = to(&Selection::new(ends[0], ends[1]), &self.0, extends);
        TextSelection::new(position(moved.anchor()), position(moved.focus()))
    }

    /// `selection` with its caret on the line above or the one `below`, at the column that it kept from the line
    /// where it began to move so; at the text's start above its first line, at its end below its last.
    fn moved_by_line(&self, selection: TextSelection, below: bool, extends: bool) -> TextSelection {
        let caret = self.caret(selection.focus());
        let lines = self.0.len();
        let middle = caret.y + caret.height / 2.0;
        // The last line that starts above the caret's middle.
        let on = (0..lines)
            .rev()
            .find(|&line| {
                self.0
                    .get(line)
                    .is_some_and(|line| line.metrics().block_min_coord <= middle)
            })
            .unwrap_or(0);
        let to = if below {
            Some(on + 1).filter(|&line| line < lines)
        } else {
            on.checked_sub(1)
        };
        let Some(line) = to.and_then(|line| self.0.get(line)) else {
            let end = if below {
                TextMove::LineEnd
            } else {
                TextMove::LineStart
            };
            return self.moved(selection, end, extends);
        };
        let column = selection.column().unwrap_or(caret.x);
        let metrics = line.metrics();
        let middle = (metrics.block_max_coord + metrics.block_min_coord) / 2.0;
        selection
            .to(self.position_at(column, middle), extends)
            .keeping(column)
    }

    /// The bytes of `piece` beside the caret `focus`: none at the text's ends.
    pub(super) fn beside(&self, focus: TextPosition, piece: TextPiece) -> Range<usize> {
        let (layout, caret) = (&self.0, self.cursor(focus));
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

    fn cursor(&self, position: TextPosition) -> Cursor {
        let affinity = match position.affinity {
            Affinity::Downstream => ParleyAffinity::Downstream,
            Affinity::Upstream => ParleyAffinity::Upstream,
        };
        Cursor::from_byte_index(&self.0, position.index, affinity)
    }

    fn selection(&self, start: usize, end: usize) -> Selection {
        Selection::new(
            Cursor::from_byte_index(&self.0, start, ParleyAffinity::Downstream),
            Cursor::from_byte_index(&self.0, end, ParleyAffinity::Upstream),
        )
    }
}

/// A line of a [`Shaped`].
pub(crate) struct ShapedLine<'a>(Line<'a, ()>);

impl<'a> ShapedLine<'a> {
    /// The bytes of the text that it holds.
    pub(crate) fn text(&self) -> Range<usize> {
        self.0.text_range()
    }

    /// Whether the text breaks the line, rather than the width: a paragraph ends with it.
    pub(super) fn ends_paragraph(&self) -> bool {
        self.0.break_reason() == BreakReason::Explicit
    }

    /// The y of its baseline.
    pub(super) fn baseline(&self) -> f32 {
        self.0.metrics().baseline
    }

    /// The y of its top.
    pub(crate) fn top(&self) -> f32 {
        self.0.metrics().block_min_coord
    }

    /// The y of its bottom.
    pub(crate) fn bottom(&self) -> f32 {
        self.0.metrics().block_max_coord
    }

    /// The x of its first glyph.
    pub(crate) fn left(&self) -> f32 {
        let metrics = self.0.metrics();
        metrics.offset + metrics.inline_min_coord
    }

    /// The width of its glyphs, without the spaces that end it.
    pub(super) fn advance(&self) -> f32 {
        let metrics = self.0.metrics();
        metrics.advance - metrics.hanging_advance
    }

    /// From which x to which its glyphs lie, the spaces that end it among them, and how wide those are; none
    /// for a line without a glyph.
    pub(super) fn reach(&self) -> Option<(f32, f32, f32)> {
        let (start, end) = self
            .glyph_runs()
            .map(|run| (run.0.offset(), run.0.offset() + run.0.advance()))
            .reduce(|(start, end), (from, to)| (start.min(from), end.max(to)))?;
        Some((start, end, self.0.metrics().hanging_advance))
    }

    /// Its glyphs, by runs of one face and direction, left to right.
    pub(super) fn glyph_runs(&self) -> impl Iterator<Item = ShapedGlyphs<'a>> {
        self.0.items().filter_map(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => Some(ShapedGlyphs(run)),
            PositionedLayoutItem::InlineBox(_) => None,
        })
    }

    /// Its clusters, by runs of one direction, left to right.
    pub(crate) fn cluster_runs(&self) -> impl Iterator<Item = ShapedClusters<'a>> {
        self.0.runs().map(ShapedClusters)
    }
}

/// Glyphs of one face, size and direction.
pub(super) struct ShapedGlyphs<'a>(parley::GlyphRun<'a, ()>);

/// A glyph where it is placed.
pub(super) struct ShapedGlyph {
    pub(super) id: u32,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) advance: f32,
}

impl ShapedGlyphs<'_> {
    /// The font that draws them.
    pub(super) fn font(&self) -> FontFile {
        FontFile(self.0.run().font().clone())
    }

    /// The point of the font's variations, as its tables give it.
    pub(super) fn variations(&self) -> Vec<i16> {
        let coords = self.0.run().normalized_coords();
        coords.iter().map(|coord| coord.to_bits()).collect()
    }

    /// Their size, in pixels.
    pub(super) fn size(&self) -> f32 {
        self.0.run().font_size()
    }

    /// Whether they are written from right to left.
    pub(super) fn is_right_to_left(&self) -> bool {
        self.0.run().is_rtl()
    }

    /// The bytes of the text that they draw.
    pub(super) fn text(&self) -> Range<usize> {
        self.0.run().text_range()
    }

    /// The glyphs, left to right.
    pub(super) fn glyphs(&self) -> impl Iterator<Item = ShapedGlyph> {
        self.0.positioned_glyphs().map(|glyph| ShapedGlyph {
            id: glyph.id,
            x: glyph.x,
            y: glyph.y,
            advance: glyph.advance,
        })
    }
}

/// Clusters of one direction.
pub(crate) struct ShapedClusters<'a>(Run<'a, ()>);

/// The characters that one or more glyphs draw together.
pub(crate) struct ShapedCluster {
    /// Their bytes.
    pub(crate) text: Range<usize>,
    /// Their width.
    pub(crate) advance: f32,
    /// Whether a word starts there, where moves by words stop.
    pub(crate) starts_word: bool,
}

impl<'a> ShapedClusters<'a> {
    /// Whether they are written from right to left.
    pub(crate) fn is_right_to_left(&self) -> bool {
        self.0.is_rtl()
    }

    /// The clusters, left to right.
    pub(crate) fn clusters(&self) -> impl Iterator<Item = ShapedCluster> + use<'a> {
        self.0.visual_clusters().map(|cluster| ShapedCluster {
            text: cluster.text_range(),
            advance: cluster.advance(),
            starts_word: cluster.is_word_boundary() && !cluster.is_space_or_nbsp(),
        })
    }
}

fn position(cursor: Cursor) -> TextPosition {
    TextPosition {
        index: cursor.index(),
        affinity: match cursor.affinity() {
            ParleyAffinity::Downstream => Affinity::Downstream,
            ParleyAffinity::Upstream => Affinity::Upstream,
        },
    }
}

fn rect(bounds: BoundingBox) -> Rect {
    Rect::new(
        bounds.x0 as f32,
        bounds.y0 as f32,
        (bounds.x1 - bounds.x0) as f32,
        (bounds.y1 - bounds.y0) as f32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Fonts, TextBounds, TextLayout, TextStyle};

    /// A number below `most`, another at each call.
    fn random(seed: &mut u64, most: usize) -> usize {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed % most as u64) as usize
    }

    /// Fonts for Latin, Hebrew and Arabic, and a style that names them.
    fn fonts() -> (Fonts, TextStyle) {
        let mut fonts = Fonts::new();
        let mut names = Vec::new();
        for file in ["NotoSans.ttf", "NotoSansHebrew.ttf", "NotoSansArabic.ttf"] {
            let path = format!("{}/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            names.extend(
                fonts
                    .register(std::fs::read(path).expect("a test font"))
                    .expect("a font"),
            );
        }
        (fonts, TextStyle::new(names, 14.0))
    }

    fn layout(text: &str, width: f32) -> TextLayout {
        let (mut fonts, style) = fonts();
        fonts.lay_out(StyledText::new(text, &style), 1.0, TextBounds::width(width))
    }

    /// What uwui keeps of a selection, its two ends and a column, loses nothing that the library keeps: any
    /// sequence of moves ends where its own does.
    #[test]
    fn a_selection_moved_at_random_goes_where_the_librarys_own_does() {
        const MOVES: [TextMove; 10] = [
            TextMove::Left,
            TextMove::Right,
            TextMove::WordLeft,
            TextMove::WordRight,
            TextMove::Up,
            TextMove::Down,
            TextMove::LineStart,
            TextMove::LineEnd,
            TextMove::TextStart,
            TextMove::TextEnd,
        ];
        let texts = [
            "",
            "\n",
            "Every panel can be docked, and each of them moved.\n\nThen closed\n",
            "של העצים shadows של trees צל ועוד, the end שלום",
            "office e\u{301}te\u{301} الظلال of the أشجار 12 345\nשלום world",
        ];
        let mut seed = 0x1234_5678_9abc_def1;
        for text in texts {
            for width in [40.0, 90.0, 1000.0] {
                let layout = layout(text, width);
                let library = &layout.shaped().0;
                for _ in 0..12 {
                    let start = random(&mut seed, text.len() + 1);
                    let mut own = layout.select(start, start);
                    let mut theirs: Selection =
                        Cursor::from_byte_index(library, start, ParleyAffinity::Downstream).into();
                    for _ in 0..40 {
                        let extends = random(&mut seed, 2) == 0;
                        if random(&mut seed, 8) == 0 {
                            let x = random(&mut seed, 1100) as f32 - 20.0;
                            let y = random(&mut seed, 200) as f32 - 20.0;
                            own = layout.moved_to(own, x, y, extends);
                            theirs = if extends {
                                theirs.extend_to_point(library, x, y)
                            } else {
                                Selection::from_point(library, x, y)
                            };
                        } else {
                            let step = MOVES[random(&mut seed, MOVES.len())];
                            own = layout.moved(own, step, extends);
                            theirs = library_moved(&theirs, library, step, extends);
                        }
                        let caret = |position| layout.caret(position);
                        assert_eq!(own.range(), theirs.text_range(), "{text:?} at {width}");
                        assert_eq!(
                            [own.anchor(), own.focus()].map(caret),
                            [theirs.anchor(), theirs.focus()]
                                .map(|end| rect(end.geometry(library, 1.0))),
                            "{text:?} at {width}"
                        );
                    }
                }
            }
        }
    }

    fn library_moved(
        selection: &Selection,
        layout: &Layout<()>,
        step: TextMove,
        extends: bool,
    ) -> Selection {
        let end = match step {
            TextMove::Left => return selection.previous_visual(layout, extends),
            TextMove::Right => return selection.next_visual(layout, extends),
            TextMove::WordLeft => return selection.previous_visual_word(layout, extends),
            TextMove::WordRight => return selection.next_visual_word(layout, extends),
            TextMove::Up => return selection.previous_line(layout, extends),
            TextMove::Down => return selection.next_line(layout, extends),
            TextMove::LineStart => return selection.line_start(layout, extends),
            TextMove::LineEnd => return selection.line_end(layout, extends),
            TextMove::TextStart => Cursor::from_byte_index(layout, 0, ParleyAffinity::Downstream),
            TextMove::TextEnd => {
                Cursor::from_byte_index(layout, layout.text_len(), ParleyAffinity::Upstream)
            }
        };
        if extends {
            selection.extend(end)
        } else {
            end.into()
        }
    }

    /// The characters of `text` on their one line, left to right, by their places among its own.
    fn shown_order(fonts: &mut Fonts, text: &str, style: &TextStyle) -> Vec<usize> {
        let layout = fonts.lay_out(StyledText::new(text, style), 1.0, TextBounds::default());
        let mut order = Vec::new();
        for run in layout
            .shaped_lines()
            .flat_map(|line| line.cluster_runs().collect::<Vec<_>>())
        {
            for cluster in run.clusters() {
                let start = text[..cluster.text.start].chars().count();
                let mut each: Vec<usize> =
                    (start..start + text[cluster.text].chars().count()).collect();
                if run.is_right_to_left() {
                    each.reverse();
                }
                order.extend(each);
            }
        }
        order
    }

    /// Unicode's own cases of its algorithm of directions, its file `BidiCharacterTest.txt`, which
    /// `UNICODE_BIDI_TEST` names: too large to hold here.
    #[test]
    #[ignore = "reads Unicode's file of cases, by hand"]
    fn unicodes_cases_of_directions_are_laid_out_in_their_order() {
        let path = std::env::var("UNICODE_BIDI_TEST").expect("the file's path");
        let cases = std::fs::read_to_string(path).expect("the cases");
        let (mut fonts, style) = fonts();
        let (mut ran, mut wrong) = (0, Vec::new());
        for case in cases
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let fields: Vec<&str> = case.split(';').collect();
            let text: String = (fields[0].split(' '))
                .filter_map(|code| char::from_u32(u32::from_str_radix(code, 16).ok()?))
                .collect();
            // On a line of their own each, which the file counts as one.
            if text.contains([
                '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
            ]) {
                continue;
            }
            let style = style.clone().direction(match fields[1] {
                "0" => Direction::LeftToRight,
                "1" => Direction::RightToLeft,
                _ => Direction::Auto,
            });
            let expected: Vec<usize> = (fields[4].split(' '))
                .filter_map(|place| place.parse().ok())
                .collect();
            let mut order = shown_order(&mut fonts, &text, &style);
            order.retain(|place| expected.contains(place));
            ran += 1;
            if order != expected {
                wrong.push(format!("{case}: {order:?}"));
            }
        }
        assert!(
            ran > 50_000 && wrong.is_empty(),
            "{} wrong of {ran}:\n{}",
            wrong.len(),
            wrong[..wrong.len().min(20)].join("\n")
        );
    }

    /// UAX #9's L1: the spaces that end a line go to the end of the paragraph's direction, once its lines are broken.
    #[test]
    fn the_spaces_that_end_a_line_lie_at_the_end_of_its_paragraphs_direction() {
        // Hebrew in a paragraph from left to right: its last space, where the line breaks, is at the right.
        let text = "ab \u{5d0}\u{5d1}\u{5d2} \u{5d3}\u{5d4}\u{5d5}";
        let (mut fonts, style) = fonts();
        let style = style.direction(Direction::LeftToRight);
        let whole = fonts.lay_out(StyledText::new(text, &style), 1.0, TextBounds::default());
        let bounds = TextBounds::width(whole.width() * 0.7);
        let broken = fonts.lay_out(StyledText::new(text, &style), 1.0, bounds);
        let first = broken.shaped_lines().next().expect("a line");
        assert_eq!(&text[first.text()], "ab \u{5d0}\u{5d1}\u{5d2} ");
        let runs: Vec<_> = first.cluster_runs().collect();
        let last = runs
            .last()
            .expect("a run")
            .clusters()
            .last()
            .expect("a cluster");
        assert_eq!(&text[last.text], " ");
    }

    #[test]
    fn a_hostile_text_loses_the_marks_that_cost_and_keeps_its_places() {
        let deep = "\u{2068}".repeat(DEEPEST_ISOLATE + 1);
        let given = bounded(&deep);
        assert_eq!(given.len(), deep.len());
        assert_eq!(given.matches('\u{2068}').count(), DEEPEST_ISOLATE);
        assert!(given.ends_with('\u{2066}'));
        // One beside the other, or in paragraphs of their own, none is deep.
        for beside in ["\u{2068}a\u{2069}", "\u{2068}\u{1c}"] {
            let beside = beside.repeat(2 * DEEPEST_ISOLATE);
            assert_eq!(bounded(&beside), beside);
        }
        let isolates = "\u{2067}a\u{2069}".repeat(MOST_ISOLATES_IN_OVERRIDES);
        let person = format!("\u{202e}{isolates}");
        assert_eq!(bounded(&person), person);
        let hostile = format!("\u{202d}{isolates}{isolates}");
        let given = bounded(&hostile);
        assert_eq!(given.len(), hostile.len());
        assert!(given.starts_with('\u{202a}') && given.ends_with(&isolates));
    }

    /// Beside a text of as many marks that cost nothing, measured just before on the same machine: without
    /// [`bounded`], fifteen to thirty times as long at this length, and more at each letter added.
    #[test]
    fn a_hostile_text_is_laid_out_about_as_fast_as_another() {
        const MARKS: usize = 40_000;
        let (mut fonts, style) = fonts();
        let mut time = |text: &str| {
            let start = std::time::Instant::now();
            fonts.lay_out(StyledText::new(text, &style), 1.0, TextBounds::width(500.0));
            start.elapsed()
        };
        let plain = time(&"a\u{2066}".repeat(MARKS)).max(time(&"\u{2066}a\u{2069}".repeat(MARKS)));
        let nested = time(&"\u{2068}".repeat(MARKS));
        let overridden = time(&format!("\u{202d}{}", "\u{2066}a\u{2069}".repeat(MARKS)));
        assert!(
            nested < 8 * plain && overridden < 8 * plain,
            "{nested:?} and {overridden:?} beside {plain:?}"
        );
    }

    /// Each paragraph ends with its line break, holds its own lines, and begins where the one before
    /// it ends, whatever its lines are broken into.
    #[test]
    fn a_text_is_made_of_the_paragraphs_that_its_line_breaks_end() {
        let text = "Every panel can be docked\n\nshadows של trees\nlast";
        for (width, lines) in [(1000.0, [1, 1, 1, 1]), (60.0, [3, 1, 2, 1])] {
            let layout = layout(text, width);
            let paragraphs: Vec<_> = layout.paragraphs().collect();
            let texts: Vec<&str> = paragraphs.iter().map(|each| &text[each.text()]).collect();
            assert_eq!(texts, text.split_inclusive('\n').collect::<Vec<_>>());
            let of_each: Vec<usize> = (paragraphs.iter())
                .map(|each| each.lines().expect("laid out").len())
                .collect();
            assert!(
                of_each.iter().zip(lines).all(|(got, least)| *got >= least),
                "{of_each:?}"
            );
            assert_eq!(of_each.iter().sum::<usize>(), layout.lines().count());
            assert_eq!(paragraphs[0].top(), 0.0);
            for pair in paragraphs.windows(2) {
                assert_eq!(pair[0].bottom(), pair[1].top());
            }
            assert_eq!(paragraphs[3].bottom(), layout.height());
        }
        let layout = layout("", 60.0);
        let mut empty = layout.paragraphs().map(|each| each.text());
        assert_eq!(
            (empty.next(), empty.next()),
            (Some(0..0), None),
            "a line, of no byte"
        );
        assert!(layout.height() > 0.0);
    }
}
