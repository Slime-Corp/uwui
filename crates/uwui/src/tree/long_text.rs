//! Long texts, laid out where they show: what a person sees of a label or of an area, and what a caret is beside. The
//! rest waits, its height estimated, and what is seen stays where it is as that height becomes known.

use std::ops::Range;
use std::sync::Arc;

use super::{ElementId, FrameStats, Kind, Ui};
use crate::Rect;
use crate::host::TargetId;
use crate::layout::{intersect, scroll_most};
use crate::text::{LaidOut, StyledText, TextBounds, TextLayout};

/// How many times a frame lays its texts out again at most: a paragraph shorter than its estimate shows the next
/// one, seldom more than twice. What is left waits for the next frame, which is asked for.
const ROUNDS: usize = 8;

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
        for _ in 0..ROUNDS {
            if !self.lay_out_what_shows(t) {
                return false;
            }
            self.lay_out_changed(t, stats, lists);
        }
        !self.long_texts.is_empty()
    }

    /// Lays out the paragraphs that show and wait; whether a text changed its size.
    fn lay_out_what_shows(&mut self, t: TargetId) -> bool {
        let mut resized = false;
        for id in std::mem::take(&mut self.long_texts) {
            match self.target_of(id) {
                Some(on) if on == t => {
                    let (waits, other_size) = self.lay_out_shown(id);
                    resized |= other_size;
                    if waits {
                        self.note_long_text(id);
                    }
                }
                Some(_) => self.note_long_text(id),
                None => {}
            }
        }
        resized
    }

    /// Notes that paragraphs of the text of `id` wait to be seen.
    pub(crate) fn note_long_text(&mut self, id: ElementId) {
        if !self.long_texts.contains(&id) {
            self.long_texts.push(id);
        }
    }

    /// Lays out the paragraphs of the text of `id` that show; whether others still wait, and whether its size
    /// changed.
    fn lay_out_shown(&mut self, id: ElementId) -> (bool, bool) {
        let Some(node) = self.node(id) else {
            return (false, false);
        };
        let clip = node.clip;
        let content = node.content_box();
        let (layout, origin) = if node.field.is_some() {
            // Its caret placed first, which scrolls it.
            self.settle_field(id);
            match self.field_layout(id) {
                Some(laid_out) => laid_out,
                None => return (false, false),
            }
        } else {
            let scale = self.scale_of(id);
            let (node, fonts, texts) = self.node_and_texts(id).expect("found above");
            let Kind::Label(text) = &node.element.kind else {
                return (false, false);
            };
            let text = StyledText::new(text, &node.style.text.style);
            let bounds = TextBounds::width(content.width / scale);
            let layout = texts.get_started(fonts, text, scale, bounds);
            (layout, [content.x, content.y])
        };
        if !layout.waits() {
            return (false, false);
        }
        let [width, height] = self.target_of(id).map_or([0.0; 2], |t| {
            self.laid_out_size(t).pixels().map(|side| side as f32)
        });
        let window = Rect::new(0.0, 0.0, width, height);
        let shown = intersect(Some(intersect(clip, window)), content);
        if shown.width <= 0.0 || shown.height <= 0.0 {
            return (true, false);
        }
        let top = shown.y - origin[1];
        let rows = top..top + shown.height;
        let laid_out = self.lay_out_more(id, &layout, |layout| {
            let shown = layout.paragraphs_in(&rows);
            let seen = layout.first_seen(shown.clone());
            (shown.collect(), seen)
        });
        match laid_out {
            Some((layout, resized)) => (layout.waits(), resized),
            None => (true, false),
        }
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
        laid_out.map_or(layout, |(layout, _)| layout)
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
    /// it is seen; marks the element drawn again, and laid out again where its size changed. Gives the layout, and
    /// whether the size did; none where nothing waited.
    fn lay_out_more(
        &mut self,
        id: ElementId,
        layout: &TextLayout,
        wanted: impl FnOnce(&TextLayout) -> (Vec<usize>, usize),
    ) -> Option<(Arc<TextLayout>, bool)> {
        if !layout.waits() {
            return None;
        }
        let (wanted, looked_at) = wanted(layout);
        let text = StyledText::new(layout.text(), layout.style());
        let LaidOut {
            layout,
            moved,
            resized,
        } = self.texts.lay_out_more(
            &mut self.fonts,
            text,
            layout.scale(),
            layout.bounds(),
            &wanted,
            looked_at,
        )?;
        self.mark_paint(id);
        if resized {
            self.keep_in_sight(id, moved);
            self.mark_layout(id);
        }
        Some((layout, resized))
    }

    /// Scrolls what holds the text of `id` by `moved` pixels, as what a person sees of it moved within it: the area
    /// itself, or the nearest box that scrolls. One scrolled to its end stays there.
    fn keep_in_sight(&mut self, id: ElementId, moved: f32) {
        if let Some(node) = self.node_mut(id)
            && let Some(field) = node.field.as_mut()
            && field.offset[1] > 0.0
        {
            field.offset[1] = (field.offset[1] + moved).max(0.0);
            return;
        }
        let parents = std::iter::successors(self.node(id).and_then(|node| node.parent), |&at| {
            self.node(at).and_then(|node| node.parent)
        });
        let scrolls = |&at: &ElementId| {
            let node = self.node(at);
            node.is_some_and(|node| matches!(node.element.kind, Kind::Scroll))
        };
        let mut parents = parents;
        let Some(around) = parents.find(scrolls) else {
            return;
        };
        let scale = self.scale_of(around);
        let most = scroll_most(self, around)[1] / scale;
        let Some(node) = self.node_mut(around) else {
            return;
        };
        let [_, y] = &mut node.scroll;
        // Kept within the content as it is next laid out.
        *y = if most > 0.0 && *y >= most - 0.5 {
            f32::MAX
        } else {
            (*y + moved / scale).max(0.0)
        };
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
