//! What a bar of progress draws.

use crate::Rect;
use crate::display::{BoxPrimitive, Primitive};
use crate::host::TargetId;
use crate::tree::{ElementId, LayoutDirection, Ui};

/// How long a bar without a share takes to cross its track once, in nanoseconds of the host's clock.
const PERIOD: u64 = 1_500_000_000;

impl Ui {
    /// The track of the bar `id`, and the part of it that `share` fills from a line's start.
    ///
    /// Without a share, a third of the track crosses it every second and a half of the host's clock,
    /// read at its target's frame's time, drawn again each frame while it shows; it stays in the
    /// middle for less motion. Its phase is taken from the clock's whole nanoseconds, so that it
    /// keeps its precision however long the machine has run.
    pub(super) fn progress_primitives(
        &mut self,
        id: ElementId,
        share: Option<f32>,
    ) -> Vec<Primitive> {
        let scale = self.scale_of(id);
        let direction = self
            .root_settings(id)
            .map_or(LayoutDirection::LeftToRight, |root| root.direction);
        let Some(node) = self.node(id) else {
            return Vec::new();
        };
        let control = node.style.control;
        let content = node.content_box();
        let filled = |rect: Rect, fill| {
            Primitive::Box(BoxPrimitive {
                rect,
                radii: [control.radius * scale; 4],
                fill,
                border_width: 0.0,
                border: fill,
            })
        };
        let thickness = content.height.min(control.size * scale / 2.0).max(scale);
        let track = Rect::new(
            content.x,
            content.y + (content.height - thickness) / 2.0,
            content.width,
            thickness,
        );
        let track_drawn = filled(track, control.track);
        // Scrolled out of sight, it moves nothing: the scroll that brings it back draws it again, as
        // its box moves.
        let in_sight = !node.clip.is_some_and(|clip| track_drawn.hidden_by(clip));
        let still = self.preferences.reduced_motion == Some(true);
        let mut primitives = vec![track_drawn];
        let (from, length) = match share {
            Some(share) => (0.0, share.clamp(0.0, 1.0)),
            None if still || !in_sight || !self.shown(id) => (0.35, 0.3),
            None => {
                let at = self.frame_time(self.target_of(id).unwrap_or(TargetId::MAIN));
                let turn = (at.as_nanos() % PERIOD) as f32 / PERIOD as f32;
                self.spinning.push(id);
                (turn * 1.3 - 0.3, 0.3)
            }
        };
        let (from, to) = (from.max(0.0), (from + length).min(1.0));
        if to > from {
            let x = match direction {
                LayoutDirection::LeftToRight => track.x + from * track.width,
                LayoutDirection::RightToLeft => track.x + (1.0 - to) * track.width,
            };
            let part = Rect::new(x, track.y, (to - from) * track.width, thickness);
            primitives.push(filled(part, control.fill));
        }
        primitives
    }
}
