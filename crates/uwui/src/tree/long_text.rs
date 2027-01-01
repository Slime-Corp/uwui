//! Long texts, laid out where they show: what a person sees of a label or of an area, and what a caret is beside. The
//! rest waits, its height estimated, and what is seen stays where it is as that height becomes known.

use std::ops::Range;
use std::sync::Arc;

use super::{ElementId, FrameStats, Kind, Node, Ui};
use crate::Rect;
use crate::host::TargetId;
use crate::layout::{intersect, scroll_most};
use crate::style::FlexDirection;
use crate::text::{StyledText, TextBounds, TextLayout};

/// How many times a frame lays its texts out again at most: a paragraph shorter than its estimate shows the next
/// one, seldom more than twice. What is left waits for the next frame, which is asked for.
const ROUNDS: usize = 8;

/// The long texts of the interface that wait, and what a person sees beside them, which their heights do not move.
#[derive(Default)]
pub(super) struct LongTexts {
    /// The elements whose text has paragraphs that wait, some of them twice.
    waiting: Vec<ElementId>,
    /// The elements that still hold the layouts from before their text changed, until the next frame.
    changed: Vec<ElementId>,
    /// The boxes scrolled since the last frame, and how far down each was in it, in logical pixels.
    scrolled_from: Vec<(ElementId, f32)>,
    /// What stays where it is in each box that scrolls and holds a text of the frame under way.
    anchors: Vec<Anchor>,
}

/// What a person sees in the box `around`, which scrolls by as much as it moves in it.
struct Anchor {
    around: ElementId,
    /// How far down the box was scrolled before its content was last laid out, which brings it back to its end where
    /// the content ends above it, in logical pixels.
    scrolled: f32,
    /// Whether it was scrolled to its end, and that end showed: it stays there.
    at_end: bool,
    /// What stays otherwise; none where the box ends above its content's next element.
    row: Option<Row>,
}

/// An element, or the paragraph so numbered of its long text, and its place in the content of a box that scrolls, in pixels.
struct Row {
    element: ElementId,
    paragraph: Option<usize>,
    at: f32,
}

/// The box that the text of `node` is drawn in: the one that it was measured in, not rounded to whole pixels as `node`'s
/// is, or its lines would break elsewhere than where its height was taken.
pub(crate) fn drawn_in(node: &Node, scale: f32) -> TextBounds {
    let width = node.unrounded.content_box_width();
    // A box as wide as its text is a whole number of pixels wide, from which its padding, added then taken away, may
    // lose a hair: its last word would go to the next line.
    let whole = width.round();
    let width = if (width - whole).abs() < 0.01 {
        whole / scale
    } else {
        width / scale
    };
    // Measured by a sum in another order, which may end a hair away.
    let measured = node.long.as_ref().and_then(|long| long.close_to(width));
    measured.unwrap_or(TextBounds::width(width))
}

impl Ui {
    /// Lays out what changed on `t`, then the paragraphs of its long texts that show and wait, and the elements again
    /// where that changes their size, adding the lists laid out to `lists`; what a person already saw stays where it
    /// is. Gives whether some are left for the next frame.
    pub(super) fn lay_out_with_long_texts(
        &mut self,
        t: TargetId,
        stats: &mut FrameStats,
        lists: &mut Vec<ElementId>,
    ) -> bool {
        self.lay_out_changed(t, stats, lists);
        let mut left = true;
        for _ in 0..ROUNDS {
            left = self.lay_out_what_shows(t);
            if !left {
                break;
            }
            self.note_scrolled();
            self.lay_out_changed(t, stats, lists);
            if self.keep_in_sight() {
                self.lay_out_changed(t, stats, lists);
            }
        }
        self.long_texts.anchors.clear();
        let mut long_texts = std::mem::take(&mut self.long_texts);
        let elsewhere = |ui: &Self, id| ui.target_of(id).is_some_and(|on| on != t);
        (long_texts.scrolled_from).retain(|&(id, _)| elsewhere(self, id));
        // Each box that the texts that changed show in was asked for; one that nothing shows was not.
        long_texts.changed.retain(|&id| {
            let long =
                |node: &mut Node| node.long.as_mut().is_some_and(|long| !long.forget_before());
            elsewhere(self, id) || self.node_mut(id).is_some_and(long)
        });
        self.long_texts = long_texts;
        // Those of the elements that went.
        self.texts.forget_long();
        left
    }

    /// Lays out the paragraphs that show and wait; whether there were any.
    fn lay_out_what_shows(&mut self, t: TargetId) -> bool {
        let mut waiting = std::mem::take(&mut self.long_texts.waiting);
        waiting.sort_unstable_by_key(|id| (id.index, id.generation));
        waiting.dedup();
        let mut any = false;
        waiting.retain(|&id| match self.target_of(id) {
            Some(on) if on == t => {
                let (waits, laid_out) = self.lay_out_shown(id);
                any |= laid_out;
                waits
            }
            on => on.is_some(),
        });
        self.long_texts.waiting.append(&mut waiting);
        any
    }

    /// Notes that paragraphs of the text of `id` wait to be seen.
    pub(crate) fn note_long_text(&mut self, id: ElementId) {
        self.long_texts.waiting.push(id);
    }

    /// The text of `id`, a label or an area, in the box `bounds`: whole where it is short, the paragraphs that nobody
    /// saw waiting where it is long. None for another element.
    pub(crate) fn long_text(
        &mut self,
        id: ElementId,
        scale: f32,
        bounds: TextBounds,
    ) -> Option<Arc<TextLayout>> {
        let mut held = self.node_mut(id)?.long.take();
        let (node, fonts, texts) = self.node_and_texts(id)?;
        let text = match &node.element.kind {
            Kind::Label(text) => text.as_str().into(),
            Kind::TextField {
                multiline: true, ..
            } => node.field.as_ref()?.shown(),
            _ => return None,
        };
        let text = StyledText::new(&text, &node.style.text.style);
        let layout = texts.get_started(fonts, text, scale, bounds, &mut held);
        if (held.as_ref()).is_some_and(|held| held.holds_before())
            && !self.long_texts.changed.contains(&id)
        {
            self.long_texts.changed.push(id);
        }
        self.node_mut(id)?.long = held;
        Some(layout)
    }

    /// The text of `id` as it is drawn; none for what is no label.
    pub(crate) fn label_layout(&mut self, id: ElementId) -> Option<Arc<TextLayout>> {
        let node = self.node(id)?;
        if !matches!(node.element.kind, Kind::Label(_)) {
            return None;
        }
        let scale = self.scale_of(id);
        self.long_text(id, scale, drawn_in(node, scale))
    }

    /// Lays out the paragraphs of the text of `id` that show; whether others still wait, and whether it laid out any.
    fn lay_out_shown(&mut self, id: ElementId) -> (bool, bool) {
        let Some(node) = self.node(id) else {
            return (false, false);
        };
        let (is_area, content) = (node.field.is_some(), node.content_box());
        let drawn = self.text_box(id, node);
        let [width, height] = (self.laid_out_size(node.drawn_on).pixels()).map(|side| side as f32);
        let window = Rect::new(0.0, 0.0, width, height);
        let shown = intersect(Some(intersect(node.clip, window)), drawn);
        if shown.width <= 0.0 || shown.height <= 0.0 {
            return (true, false);
        }
        self.note_anchors(id);
        let laid_out = if is_area {
            // Its caret placed first, which scrolls it.
            self.settle_field(id);
            self.field_layout(id)
        } else {
            let layout = self.label_layout(id);
            layout.map(|layout| (layout, [content.x, content.y]))
        };
        let Some((layout, origin)) = laid_out else {
            return (false, false);
        };
        let top = shown.y - origin[1];
        let rows = top..top + shown.height;
        let laid_out =
            self.lay_out_more(id, &layout, |layout| layout.paragraphs_in(&rows).collect());
        let now = laid_out.as_ref().unwrap_or(&layout);
        (now.waits(), laid_out.is_some())
    }

    /// The layout of `id` with the paragraphs around the bytes `carets` laid out.
    pub(super) fn laid_out_around(
        &mut self,
        id: ElementId,
        layout: Arc<TextLayout>,
        carets: [usize; 2],
    ) -> Arc<TextLayout> {
        let laid_out = self.lay_out_more(id, &layout, |layout| {
            carets.map(|caret| layout.paragraphs_around(caret)).concat()
        });
        laid_out.unwrap_or(layout)
    }

    /// What [`Ui::field_layout`] gives of the field `id`, once every paragraph of its text is laid out.
    pub(super) fn field_laid_out_whole(
        &mut self,
        id: ElementId,
    ) -> Option<(Arc<TextLayout>, [f32; 2])> {
        let (layout, _) = self.field_layout(id)?;
        self.lay_out_more(id, &layout, |layout| {
            (0..layout.paragraphs().count()).collect()
        });
        self.field_layout(id)
    }

    /// Lays out the paragraphs of `layout`, the text of `id`, that `wanted` gives; marks the element drawn again, and laid out again where its size changed. Gives the layout; none
    /// where nothing waited.
    fn lay_out_more(
        &mut self,
        id: ElementId,
        layout: &Arc<TextLayout>,
        wanted: impl FnOnce(&TextLayout) -> Vec<usize>,
    ) -> Option<Arc<TextLayout>> {
        if !layout.waits() {
            return None;
        }
        let more = (self.texts).lay_out_more(&mut self.fonts, layout, &wanted(layout))?;
        let node = self.node_mut(id)?;
        node.long.get_or_insert_default().put(Arc::clone(&more));
        self.mark_paint(id);
        if [layout.width(), layout.height()] != [more.width(), more.height()] {
            self.mark_layout(id);
        }
        self.follow_text(id, layout, &more);
        Some(more)
    }

    /// Scrolls by as much as what a person sees of the text of `id`, `before`, or what lies below it, moved as it became
    /// `now`: the area itself, or the nearest box that scrolls it down. In a frame, [`Ui::keep_in_sight`] moves the
    /// box.
    fn follow_text(&mut self, id: ElementId, before: &TextLayout, now: &TextLayout) {
        let Some(node) = self.node(id) else {
            return;
        };
        let offset = node.field.as_ref().map_or(0.0, |field| field.offset[1]);
        // An area cuts its text to its box.
        let end = before.height().min(node.content_box().height);
        let mut rows = self.rows_shown(id, [0.0, node.content_box().y - offset]);
        // How far the paragraph seen first in these rows moved.
        let moved = |rows: &Range<f32>| {
            let seen = before.first_seen(before.paragraphs_in(rows));
            let (before, now) = (before.top_of(seen)?, now.top_of(seen)?);
            Some(now - before)
        };
        if offset > 0.0 {
            let moved = moved(&rows).unwrap_or(0.0);
            let node = self.node_mut(id).expect("found above");
            if let Some(field) = node.field.as_mut() {
                field.offset[1] = (offset + moved).max(0.0);
            }
            return;
        }
        let Some(around) = self.scrolled_down_around(id).next() else {
            return;
        };
        if (self.long_texts.anchors.iter()).any(|each| each.around == around) {
            return;
        }
        let scale = self.scale_of(around);
        let Some((scroll, laid)) = (self.node(around)).map(|node| (node.scroll, node.laid_scroll))
        else {
            return;
        };
        // The box may have scrolled since it was laid out.
        let down = ((scroll[1] - laid[1]) * scale).round();
        rows = rows.start + down..rows.end + down;
        let moved = if rows.start < end {
            moved(&rows).unwrap_or(0.0)
        } else if self.grows_with_text(id, around, before) {
            now.height().ceil() - before.height().ceil()
        } else {
            0.0
        };
        if moved != 0.0 {
            self.scroll_to(around, [scroll[0], scroll[1] + moved / scale]);
        }
    }

    /// Whether the content of `around` grows as much as `text`, that of `id`: `id` is as tall as it, and each element
    /// that holds it in `around` as tall as what it holds.
    fn grows_with_text(&self, id: ElementId, around: ElementId, text: &TextLayout) -> bool {
        let as_tall = |one: f32, other: f32| (one - other).abs() <= 1.0;
        let bottom = |rect: Rect| rect.y + rect.height;
        let Some(mut node) =
            (self.node(id)).filter(|node| as_tall(node.content_box().height, text.height()))
        else {
            return false;
        };
        while let Some(holder) = node.parent.filter(|&holder| holder != around) {
            let Some(held_by) = self.node(holder) else {
                return false;
            };
            let children = held_by
                .children
                .iter()
                .filter_map(|&child| self.node(child));
            let lowest = children
                .map(|child| bottom(child.rect))
                .fold(f32::MIN, f32::max);
            let in_column = held_by.style.layout.direction == FlexDirection::Column;
            if !as_tall(lowest, bottom(held_by.content_box()))
                || !(in_column || as_tall(bottom(node.rect), lowest))
            {
                return false;
            }
            node = held_by;
        }
        true
    }

    /// The boxes around `id` whose content passes them downwards, the nearest first.
    fn scrolled_down_around(&self, id: ElementId) -> impl Iterator<Item = ElementId> {
        let parent = |&at: &ElementId| self.node(at).and_then(|node| node.parent);
        std::iter::successors(parent(&id), parent).filter(|&at| self.scrolls_down(at))
    }

    fn scrolls_down(&self, id: ElementId) -> bool {
        let scrolls = |node: &Node| matches!(node.element.kind, Kind::Scroll);
        self.node(id).is_some_and(scrolls) && scroll_most(self, id)[1] > 0.0
    }

    /// Notes how far the boxes that scrolled were, before their content is placed again.
    pub(super) fn note_scrolled_from(&mut self) {
        for index in 0..self.scrolled.len() {
            let id = self.scrolled[index];
            let mut noted = self.long_texts.scrolled_from.iter();
            if !noted.any(|(noted, _)| *noted == id)
                && let Some(down) = self.node(id).map(|node| node.laid_scroll[1])
            {
                self.long_texts.scrolled_from.push((id, down));
            }
        }
    }

    /// Notes what is to stay where it is in the boxes around `id`, as they stand before any height in them becomes
    /// known: their end, where they were scrolled to it; else what lies at the first row that the last frame showed
    /// too, or at their first where none did.
    fn note_anchors(&mut self, id: ElementId) {
        let noted = |around: &ElementId| {
            (self.long_texts.anchors.iter()).any(|each| each.around == *around)
        };
        let around: Vec<ElementId> = (self.scrolled_down_around(id))
            .filter(|around| !noted(around))
            .collect();
        for around in around {
            let row = self.first_row_seen(around);
            let anchor = Anchor {
                around,
                scrolled: 0.0,
                at_end: self.end_shows(around),
                // What ends within that row's first half is not seen, nor does a hair's error make it so.
                row: row.and_then(|(row, _)| self.seen_at(around, row + 0.5)),
            };
            self.long_texts.anchors.push(anchor);
        }
    }

    /// Whether `around` is scrolled to its end, and that end shows.
    fn end_shows(&self, around: ElementId) -> bool {
        let (Some(node), Some((_, bottom))) = (self.node(around), self.first_row_seen(around))
        else {
            return false;
        };
        node.scroll[1] >= scroll_most(self, around)[1] / self.scale_of(around) - 0.5
            && node.rect.y + node.rect.height <= bottom + 0.5
    }

    /// The first row of the content of `around` that shows and that the last frame showed too, or the first that shows
    /// where none did, as far as the boxes around it let it show; and the last. In pixels of the surface.
    fn first_row_seen(&self, around: ElementId) -> Option<(f32, f32)> {
        let drawn_on = self.node(around)?.drawn_on;
        let (mut shows, mut showed) = (0.0_f32, 0.0_f32);
        let mut bottom = self.laid_out_size(drawn_on).pixels()[1] as f32;
        // By how much its content moved down since, as each of them scrolled.
        let mut moved = 0.0;
        let mut at = Some(around);
        while let Some(id) = at {
            let node = self.node(id)?;
            if matches!(node.element.kind, Kind::Scroll | Kind::List { .. }) {
                let scale = self.scale_of(id);
                let mut from = self.long_texts.scrolled_from.iter();
                if let Some((_, from)) = from.find(|(noted, _)| *noted == id) {
                    // To whole pixels, as its content is placed.
                    moved += (from * scale).round() - (node.scroll[1] * scale).round();
                }
                let border = node.style.paint.border_width * scale;
                shows = shows.max(node.rect.y + border);
                showed = showed.max(node.rect.y + border + moved);
                bottom = bottom.min(node.rect.y + node.rect.height - border);
            }
            at = node.parent;
        }
        showed = showed.max(moved);
        let row = if showed < bottom {
            shows.max(showed)
        } else {
            shows
        };
        Some((row, bottom))
    }

    /// What stays where it is seen of the content of `around` at the row `y` of the surface: the paragraph of a long
    /// text that lies there; else the element, holding no other, that starts the nearest to it, there or below. Beside
    /// a text, one as tall as it says nothing of where its lines are; out of sight at a side, neither does.
    fn seen_at(&self, around: ElementId, y: f32) -> Option<Row> {
        let sides = self.node(around)?;
        let width = self.laid_out_size(sides.drawn_on).pixels()[0] as f32;
        let sides = intersect(sides.clip, sides.rect);
        let sides = sides.x.max(0.0)..(sides.x + sides.width).min(width);
        let mut nearest: Option<((bool, f32), ElementId, Option<usize>)> = None;
        let mut left: Vec<ElementId> = self.children(around).iter().rev().copied().collect();
        while let Some(id) = left.pop() {
            let Some(node) = self.node(id) else {
                continue;
            };
            let Rect { y: top, height, .. } = node.rect;
            // What scrolls by itself, or cuts what it holds, stays where its box does; another may draw below its own.
            let cuts = matches!(node.element.kind, Kind::List { .. })
                || node.field.is_some()
                || self.scrolls_down(id);
            let below = if cuts {
                height
            } else {
                height.max(node.layout.scrollable_overflow_rect.bottom + node.layout.border.top)
            };
            if below <= 0.0 || top + below <= y {
                continue;
            }
            if top <= y && !node.children.is_empty() && !cuts {
                left.extend(node.children.iter().rev());
                continue;
            }
            // Most of what lies below.
            if top > y
                && (nearest.as_ref())
                    .is_some_and(|((beside, least), ..)| !beside && *least <= top - y)
            {
                continue;
            }
            let text = self.text_box(id, node);
            let beside = text.x + text.width <= sides.start || text.x >= sides.end;
            let in_text = y - node.content_box().y;
            let paragraph = (self.long_text_drawn(id))
                .filter(|layout| top <= y && (0.0..layout.height()).contains(&in_text))
                .map(|layout| layout.paragraph_at(in_text));
            // A long text at that row comes before all but what shows where it does not.
            let away = match paragraph {
                Some(_) => -1.0,
                None => (top - y).abs(),
            };
            let away = (beside, away);
            if nearest.as_ref().is_none_or(|(least, ..)| away < *least) {
                nearest = Some((away, id, paragraph));
            }
        }
        let (_, element, paragraph) = nearest?;
        let at = self.place_in(around, element, paragraph)?;
        Some(Row {
            element,
            paragraph,
            at,
        })
    }

    /// The long text of `id` as it was last asked for where it is drawn; none for an area that scrolls its own.
    fn long_text_drawn(&self, id: ElementId) -> Option<&Arc<TextLayout>> {
        let node = self.node(id)?;
        if (node.field.as_ref()).is_some_and(|field| field.offset[1] > 0.0) {
            return None;
        }
        let bounds = drawn_in(node, self.scale_of(id));
        node.long.as_ref()?.in_box(bounds)
    }

    /// Where the text of `id`, whose node is `node`, draws: an area cuts it to its box, a label lets it pass its own, at
    /// its sides and below.
    fn text_box(&self, id: ElementId, node: &Node) -> Rect {
        let content = node.content_box();
        let Some(layout) = self.long_text_drawn(id).filter(|_| node.field.is_none()) else {
            return content;
        };
        // A box of no width draws its text at its side too, before any line of it is known.
        let least = if content.width > 0.0 { 0.0 } else { 1.0 };
        let past = (layout.width() - content.width).max(least);
        Rect::new(
            content.x - past,
            content.y,
            content.width + 2.0 * past,
            content.height.max(layout.height()),
        )
    }

    /// Where `element`, or the paragraph `paragraph` of its text, lies in the content of `around`, in pixels.
    fn place_in(
        &self,
        around: ElementId,
        element: ElementId,
        paragraph: Option<usize>,
    ) -> Option<f32> {
        let top = match paragraph {
            Some(paragraph) => {
                let top = self.long_text_drawn(element)?.top_of(paragraph)?;
                self.node(element)?.content_box().y + top
            }
            None => self.node(element)?.rect.y,
        };
        let node = self.node(around)?;
        let scrolled = (node.laid_scroll[1] * self.scale_of(around)).round();
        Some(top - node.rect.y + scrolled)
    }

    /// Notes where the boxes of the frame are scrolled to, before their content is laid out.
    fn note_scrolled(&mut self) {
        let mut anchors = std::mem::take(&mut self.long_texts.anchors);
        for anchor in &mut anchors {
            if let Some(node) = self.node(anchor.around) {
                anchor.scrolled = node.scroll[1];
            }
        }
        self.long_texts.anchors = anchors;
    }

    /// Scrolls the boxes of the frame by as much as what they keep in sight moved; whether any did.
    fn keep_in_sight(&mut self) -> bool {
        let mut anchors = std::mem::take(&mut self.long_texts.anchors);
        let mut any = false;
        for anchor in &mut anchors {
            let around = anchor.around;
            let Some(now) = self.node(around).map(|node| node.scroll[1]) else {
                continue;
            };
            let scale = self.scale_of(around);
            let to = if anchor.at_end {
                scroll_most(self, around)[1] / scale
            } else if let Some(row) = &mut anchor.row
                && let Some(moved_to) = self.place_in(around, row.element, row.paragraph)
            {
                let moved = moved_to - std::mem::replace(&mut row.at, moved_to);
                (anchor.scrolled + moved / scale).max(0.0)
            } else {
                continue;
            };
            if to != now {
                any = true;
                self.node_mut(around).expect("found above").scroll[1] = to;
                self.scrolled.push(around);
            }
        }
        self.long_texts.anchors = anchors;
        any
    }

    /// The rows of the text of `id`, drawn from `origin`, that its box and those around it let show, in pixels.
    pub(super) fn rows_shown(&self, id: ElementId, origin: [f32; 2]) -> Range<f32> {
        let Some(node) = self.node(id) else {
            return 0.0..0.0;
        };
        let shown = intersect(node.clip, self.text_box(id, node));
        let top = shown.y - origin[1];
        top..top + shown.height
    }
}
