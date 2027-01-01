//! Long texts, laid out where they show: what a person sees of a label or of an area, and what a caret is beside. The
//! rest waits, its height estimated, and what is seen stays where it is as that height becomes known.

use std::ops::Range;
use std::sync::Arc;

use super::{ElementId, FrameStats, Kind, Node, Ui};
use crate::Rect;
use crate::host::TargetId;
use crate::layout::{intersect, scroll_most};
use crate::text::{StyledText, TextBounds, TextLayout};

/// How many times a frame lays its texts out again at most: a paragraph shorter than its estimate shows the next
/// one, seldom more than twice. What is left waits for the next frame, which is asked for.
const ROUNDS: usize = 8;

/// The long texts of the interface that wait, and what a person sees beside them, which their heights do not move.
#[derive(Default)]
pub(super) struct LongTexts {
    /// The elements whose text has paragraphs that wait, some of them twice.
    waiting: Vec<ElementId>,
    /// The boxes scrolled since the last frame, and how far down each was in it, in logical pixels.
    scrolled_from: Vec<(ElementId, f32)>,
    /// What stays where it is in each box that scrolls and holds a text of the frame under way.
    anchors: Vec<Anchor>,
}

/// What a person sees in the box `around`, which scrolls by as much as it moves in it.
struct Anchor {
    around: ElementId,
    stays: Stays,
}

enum Stays {
    /// The end of the content, which the box was scrolled to.
    End,
    /// An element, or a paragraph of its text, and its place in the content, in pixels.
    Row {
        element: ElementId,
        paragraph: Option<usize>,
        at: f32,
    },
    /// Nothing: the box ends above its content's next element.
    Nothing,
}

impl Ui {
    /// Lays out the paragraphs of the long texts of `t` that show and wait, and the elements again where that changes
    /// their size, adding the lists laid out to `lists`; what a person already saw stays where it is. Gives whether
    /// some are left for the next frame.
    pub(super) fn lay_out_long_texts(
        &mut self,
        t: TargetId,
        stats: &mut FrameStats,
        lists: &mut Vec<ElementId>,
    ) -> bool {
        let mut left = true;
        for _ in 0..ROUNDS {
            left = self.lay_out_what_shows(t);
            if !left {
                break;
            }
            self.lay_out_changed(t, stats, lists);
            if self.keep_in_sight() {
                self.lay_out_changed(t, stats, lists);
            }
        }
        self.long_texts.anchors.clear();
        self.long_texts.scrolled_from.clear();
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
        self.node_mut(id)?.long = held;
        Some(layout)
    }

    /// The text of `id` as it is drawn; none for what is no label.
    pub(crate) fn label_layout(&mut self, id: ElementId) -> Option<Arc<TextLayout>> {
        let node = self.node(id)?;
        if !matches!(node.element.kind, Kind::Label(_)) {
            return None;
        }
        let (width, scale) = (node.content_box().width, self.scale_of(id));
        self.long_text(id, scale, TextBounds::width(width / scale))
    }

    /// Lays out the paragraphs of the text of `id` that show; whether others still wait, and whether it laid out any.
    fn lay_out_shown(&mut self, id: ElementId) -> (bool, bool) {
        let Some(node) = self.node(id) else {
            return (false, false);
        };
        let (is_area, content) = (node.field.is_some(), node.content_box());
        let [width, height] = (self.laid_out_size(node.drawn_on).pixels()).map(|side| side as f32);
        let window = Rect::new(0.0, 0.0, width, height);
        let shown = intersect(Some(intersect(node.clip, window)), content);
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
        let laid_out = self.lay_out_more(id, &layout, |layout| {
            let shown = layout.paragraphs_in(&rows);
            let seen = layout.first_seen(shown.clone());
            (shown.collect(), seen)
        });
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
            let around = carets.map(|caret| layout.paragraphs_around(caret));
            (around.concat(), layout.paragraph_of(carets[1]))
        });
        laid_out.unwrap_or(layout)
    }

    /// What [`Ui::field_layout`] gives of the field `id`, once every paragraph of its text is laid out.
    pub(super) fn field_laid_out_whole(
        &mut self,
        id: ElementId,
    ) -> Option<(Arc<TextLayout>, [f32; 2])> {
        let (layout, _) = self.field_layout(id)?;
        let (_, caret) = self.node(id)?.field.as_ref()?.ends();
        self.lay_out_more(id, &layout, |layout| {
            let all = layout.paragraphs().count();
            ((0..all).collect(), layout.paragraph_of(caret))
        });
        self.field_layout(id)
    }

    /// Lays out the paragraphs of `layout`, the text of `id`, that `wanted` gives, with the one that is to stay where
    /// it is seen; marks the element drawn again, and laid out again where its size changed. Gives the layout; none
    /// where nothing waited.
    fn lay_out_more(
        &mut self,
        id: ElementId,
        layout: &Arc<TextLayout>,
        wanted: impl FnOnce(&TextLayout) -> (Vec<usize>, usize),
    ) -> Option<Arc<TextLayout>> {
        if !layout.waits() {
            return None;
        }
        let (wanted, looked_at) = wanted(layout);
        let more = (self.texts).lay_out_more(&mut self.fonts, layout, &wanted)?;
        let node = self.node_mut(id)?;
        node.long.get_or_insert_default().put(Arc::clone(&more));
        self.mark_paint(id);
        if let (Some(before), Some(now)) = (layout.top_of(looked_at), more.top_of(looked_at)) {
            self.follow_text(id, now - before);
        }
        if [layout.width(), layout.height()] != [more.width(), more.height()] {
            self.mark_layout(id);
        }
        Some(more)
    }

    /// Scrolls by `moved` pixels, as far as what a person sees of the text of `id` moved in it, the area itself, or
    /// the nearest box that scrolls it down. In a frame, [`Ui::keep_in_sight`] moves the box.
    fn follow_text(&mut self, id: ElementId, moved: f32) {
        if let Some(node) = self.node_mut(id)
            && let Some(field) = node.field.as_mut()
            && field.offset[1] > 0.0
        {
            field.offset[1] = (field.offset[1] + moved).max(0.0);
            return;
        }
        let around = self.scrolled_down_around(id).next();
        let noted = |around: &ElementId| {
            (self.long_texts.anchors.iter()).any(|each| each.around == *around)
        };
        if let Some(around) = around.filter(|around| moved != 0.0 && !noted(around)) {
            let scale = self.scale_of(around);
            let most = scroll_most(self, around)[1] / scale;
            if let Some(node) = self.node_mut(around) {
                let [_, y] = &mut node.scroll;
                // Kept within the content as it is next laid out.
                *y = if *y >= most - 0.5 {
                    f32::MAX
                } else {
                    (*y + moved / scale).max(0.0)
                };
            }
        }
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
            let stays = self.what_stays(around).unwrap_or(Stays::Nothing);
            self.long_texts.anchors.push(Anchor { around, stays });
        }
    }

    fn what_stays(&self, around: ElementId) -> Option<Stays> {
        let scale = self.scale_of(around);
        let node = self.node(around)?;
        let now = node.scroll[1];
        if now >= scroll_most(self, around)[1] / scale - 0.5 {
            return Some(Stays::End);
        }
        let mut from = self.long_texts.scrolled_from.iter();
        let before = from.rfind(|(id, _)| *id == around).map_or(now, |(_, y)| *y);
        let hidden = (before - now).max(0.0) * scale;
        let border = node.style.paint.border_width * scale;
        let first = if hidden < node.rect.height - 2.0 * border {
            hidden
        } else {
            0.0
        };
        let (element, paragraph) = self.first_below(around, node.rect.y + border + first)?;
        let at = self.place_in(around, element, paragraph)?;
        Some(Stays::Row {
            element,
            paragraph,
            at,
        })
    }

    /// The first element of the content of `around`, which holds no other, that ends below the row `y` of the
    /// surface, with the paragraph of its long text there.
    fn first_below(&self, around: ElementId, y: f32) -> Option<(ElementId, Option<usize>)> {
        let mut left: Vec<ElementId> = self.children(around).iter().rev().copied().collect();
        while let Some(id) = left.pop() {
            let Some(node) = self.node(id) else {
                continue;
            };
            if node.rect.height <= 0.0 || node.rect.y + node.rect.height <= y {
                continue;
            }
            // What scrolls by itself stays where its box does.
            if node.children.is_empty()
                || matches!(node.element.kind, Kind::List { .. })
                || self.scrolls_down(id)
            {
                let layout = self.long_text_drawn(id);
                let top = node.content_box().y;
                return Some((id, layout.map(|layout| layout.paragraph_at(y - top))));
            }
            left.extend(node.children.iter().rev());
        }
        None
    }

    /// The long text of `id` as it was last asked for where it is drawn; none for an area that scrolls its own.
    fn long_text_drawn(&self, id: ElementId) -> Option<&Arc<TextLayout>> {
        let node = self.node(id)?;
        if (node.field.as_ref()).is_some_and(|field| field.offset[1] > 0.0) {
            return None;
        }
        let bounds = TextBounds::width(node.content_box().width / self.scale_of(id));
        node.long.as_ref()?.in_box(bounds)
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

    /// Scrolls the boxes of the frame by as much as what they keep in sight moved; whether any did.
    fn keep_in_sight(&mut self) -> bool {
        let mut anchors = std::mem::take(&mut self.long_texts.anchors);
        let mut any = false;
        for Anchor { around, stays } in &mut anchors {
            let scale = self.scale_of(*around);
            let Some(now) = self.node(*around).map(|node| node.scroll[1]) else {
                continue;
            };
            let to = match stays {
                Stays::End => scroll_most(self, *around)[1] / scale,
                Stays::Row {
                    element,
                    paragraph,
                    at,
                } => {
                    let Some(moved_to) = self.place_in(*around, *element, *paragraph) else {
                        continue;
                    };
                    let moved = moved_to - std::mem::replace(at, moved_to);
                    (now + moved / scale).max(0.0)
                }
                Stays::Nothing => continue,
            };
            if to != now {
                any = true;
                self.node_mut(*around).expect("found above").scroll[1] = to;
                self.scrolled.push(*around);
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
        let shown = intersect(node.clip, node.content_box());
        let top = shown.y - origin[1];
        top..top + shown.height
    }
}
