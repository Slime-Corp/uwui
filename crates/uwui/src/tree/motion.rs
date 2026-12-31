//! Transitions (`docs/adr/0149-the-looks-foundations.md`): an element's colors and opacity going
//! from what they showed to what its new style gives, and a section growing or shrinking to its
//! height as it opens or folds, over the time that the host gives the interface each frame
//! ([`Ui::set_frame_shown`]), along the style's [`Easing`](crate::style::Easing). A transition of
//! the states that answer a person, `Hovered`, `Pressed` and `FocusVisible`, follows the host's
//! clock; any other, and a section's, follows its root's ([`Ui::set_root_clock`]), which a paused
//! game holds (`docs/adr/0227-the-time-that-motion-reads.md`).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use crate::behaviour::PartsShown;
use crate::color::Color;
use crate::signals::graph::By;

use super::clock::{Clock, Moment};
use super::{ElementId, Kind, Ui};
use crate::host::TargetId;
use crate::style::{Colors, Style};
use crate::time::RootTime;

/// The number of colors that a transition moves: every color of a style, as the derive lists them.
const COLORS: usize = <Style as Colors>::COUNT;

/// What a transition moves: a style's colors, those that the derive lists (`Colors`), those of its kind's
/// own properties, and its opacity.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    colors: [Color; COLORS],
    opacity: f32,
    own: OwnColors,
}

/// The colors of a kind's own properties, in their order; none for a kind without any, the most, which
/// allocates nothing.
#[derive(Clone, Debug, Default)]
struct OwnColors(Option<Arc<[Color]>>);

impl OwnColors {
    fn of(colors: impl Iterator<Item = Color>) -> Self {
        let mut colors = colors.peekable();
        Self(colors.peek().is_some().then(|| colors.collect()))
    }

    fn each(&self) -> impl Iterator<Item = Color> {
        self.0.iter().flat_map(|colors| colors.iter().copied())
    }

    fn bits(&self) -> impl Iterator<Item = [u32; 4]> {
        self.each().map(|color| color.to_linear().map(f32::to_bits))
    }
}

/// By their bits, as [`Shown::bits`] tells the others apart.
impl PartialEq for OwnColors {
    fn eq(&self, other: &Self) -> bool {
        self.bits().eq(other.bits())
    }
}

impl Eq for OwnColors {}

impl Hash for OwnColors {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for bits in self.bits() {
            bits.hash(state);
        }
    }
}

impl Shown {
    /// What `style` shows of what a transition moves.
    pub(crate) fn of(style: &Style) -> Self {
        let mut colors = [Color::TRANSPARENT; COLORS];
        let mut place = 0;
        style.read(&mut |color| {
            colors[place] = color;
            place += 1;
        });
        Self {
            colors,
            opacity: style.paint.opacity,
            own: OwnColors::of(style.own.colors()),
        }
    }

    /// `style`, showing these colors and this opacity.
    pub(crate) fn applied(self, style: &Style) -> Style {
        let mut style = style.clone();
        let mut colors = self.colors.into_iter();
        style.write(&mut || colors.next().expect("as many colors as the style holds"));
        style.paint.opacity = self.opacity;
        style.own.set_colors(self.own.each());
        style
    }

    /// What shows `share` of the way from these to `to`: these exactly at the start, so that the
    /// frame that starts a transition shows what showed, a transparent color's channels kept.
    fn toward(&self, to: &Self, share: f32) -> Self {
        if share <= 0.0 {
            return self.clone();
        }
        Self {
            colors: std::array::from_fn(|place| {
                between(self.colors[place], to.colors[place], share)
            }),
            opacity: self.opacity + (to.opacity - self.opacity) * share,
            own: OwnColors::of(
                (self.own.each().zip(to.own.each())).map(|(from, to)| between(from, to, share)),
            ),
        }
    }

    /// What showed as this over `old`, once `old` became `new`: what was `old` is `new`, and the rest as far from
    /// it as before.
    fn carried(&self, old: &Self, new: &Self) -> Self {
        let own = self.own.each().zip(old.own.each()).zip(new.own.each());
        Self {
            colors: std::array::from_fn(|place| {
                carried(self.colors[place], old.colors[place], new.colors[place])
            }),
            opacity: carried_by(self.opacity, old.opacity, new.opacity),
            own: OwnColors::of(own.map(|((from, old), new)| carried(from, old, new))),
        }
    }

    /// Its colors' channels and its opacity by their bits, which tell two apart as `Same` does.
    fn bits(&self) -> [u32; COLORS * 4 + 1] {
        let mut bits = [0; COLORS * 4 + 1];
        for (place, color) in self.colors.iter().enumerate() {
            for (channel, value) in color.to_linear().into_iter().enumerate() {
                bits[place * 4 + channel] = value.to_bits();
            }
        }
        bits[COLORS * 4] = self.opacity.to_bits();
        bits
    }
}

/// The styles that transitions show at one frame, each made once for the elements that move alike:
/// from the same colors shown, towards the same style, started at the same time
/// (`docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md`). Emptied at
/// each frame, its room kept.
#[derive(Default)]
pub(crate) struct ShownStyles {
    /// Each style shown, with the target that it was made for, kept alive until the map is emptied
    /// so that no other style takes its place in memory, and so its key, meanwhile.
    made: HashMap<Alike, (Arc<Style>, Arc<Style>)>,
}

/// What elements that move alike share: the style that they go to, by its place, the colors that
/// they started from, by their bits, and when they started.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Alike {
    target: usize,
    from: [u32; COLORS * 4 + 1],
    own: OwnColors,
    started: Moment,
}

impl ShownStyles {
    /// The style that shows `share` of `motion`, made once for the elements that move alike.
    fn get(&mut self, motion: &Motion, share: f32) -> Arc<Style> {
        let alike = Alike {
            // The style's place, which the map keeps alive with it.
            target: Arc::as_ptr(&motion.target) as usize,
            from: motion.from.bits(),
            own: motion.from.own.clone(),
            started: motion.started,
        };
        let (_, made) = self.made.entry(alike).or_insert_with(|| {
            let shown = motion.from.toward(&Shown::of(&motion.target), share);
            (
                Arc::clone(&motion.target),
                Arc::new(shown.applied(&motion.target)),
            )
        });
        Arc::clone(made)
    }

    /// Forgets the styles of the frame before.
    pub(crate) fn clear(&mut self) {
        self.made.clear();
    }
}

/// The color `share` of the way from `from` to `to`, by their encoded numbers, as the canvas mixes
/// colors: a color goes to an opaque one through those that it shows as the other fades in over it.
/// They are premultiplied by alpha, so that a color that fades from transparent shows its own hue
/// all the way, not the hue of the transparent black.
fn between(from: Color, to: Color, share: f32) -> Color {
    // Most of a style's colors stay as they are, and to the bit.
    if from == to {
        return to;
    }
    let ([r, g, b, from], [to_r, to_g, to_b, to]) = (from.to_srgb(), to.to_srgb());
    let alpha = from + (to - from) * share;
    if alpha <= 0.0 {
        return Color::TRANSPARENT;
    }
    let channel = |a: f32, b: f32| (a * from + (b * to - a * from) * share) / alpha;
    Color::srgb(channel(r, to_r), channel(g, to_g), channel(b, to_b)).with_alpha(alpha)
}

/// What showed as `from` over `old`, once `old` became `new`: as far from it as before.
fn carried(from: Color, old: Color, new: Color) -> Color {
    if from == old {
        return new;
    }
    if old == new {
        return from;
    }
    // As `between` mixes them.
    let premultiplied = |color: Color| {
        let [r, g, b, alpha] = color.to_srgb();
        [r * alpha, g * alpha, b * alpha, alpha]
    };
    let ends = [from, new].map(Color::to_srgb);
    let [from, old, new] = [from, old, new].map(premultiplied);
    let [r, g, b, alpha] = std::array::from_fn(|at| carried_by(from[at], old[at], new[at]));
    if alpha <= 0.0 {
        return Color::TRANSPARENT;
    }
    // Its alpha held on its own, a channel could pass what either end shows: lighter than white.
    let channel = |at: usize, value: f32| {
        let shown = ends.iter().filter(|end| end[3] > 0.0).map(|end| end[at]);
        let (least, most) = shown.fold((f32::INFINITY, f32::NEG_INFINITY), |(least, most), end| {
            (least.min(end), most.max(end))
        });
        (value / alpha).max(least).min(most)
    };
    Color::srgb(channel(0, r), channel(1, g), channel(2, b)).with_alpha(alpha)
}

/// The same of a number, never past both ends of the way that is left.
fn carried_by(from: f32, old: f32, new: f32) -> f32 {
    if from == old {
        return new;
    }
    (from + (new - old)).max(from.min(new)).min(from.max(new))
}

/// A transition of an element's colors and opacity under way.
pub(crate) struct Motion {
    /// The style that it goes to, which the rules and the element gave.
    pub(crate) target: Arc<Style>,
    /// What showed when it started.
    from: Shown,
    /// When it started, on the clock that it follows: the frame's that restyled it.
    pub(crate) started: Moment,
}

impl Motion {
    /// From `from` to `target`, begun at `started`; none where they show alike or `target` moves at once.
    pub(crate) fn begin(from: &Style, target: &Arc<Style>, started: Moment) -> Option<Self> {
        let from = Shown::of(from);
        (moves(target) && from != Shown::of(target)).then(|| Self {
            target: Arc::clone(target),
            from,
            started,
        })
    }

    /// The same, whose end moved by itself to `target`: what does not go to it by this motion shows it at once, and
    /// the rest goes on to it, by the time that it began with.
    pub(crate) fn carried(&self, target: &Arc<Style>) -> Self {
        let (old, new) = (Shown::of(&self.target), Shown::of(target));
        let mut target = Arc::clone(target);
        if target.transition != self.target.transition {
            Arc::make_mut(&mut target).transition = self.target.transition;
        }
        Self {
            target,
            from: self.from.carried(&old, &new),
            started: self.started,
        }
    }

    /// Whether it is over `elapsed` after it began.
    fn is_over(&self, elapsed: Duration) -> bool {
        progress(&self.target, elapsed) >= 1.0
    }

    /// The style that it shows `elapsed` after it began; none once it is over.
    pub(crate) fn shown(&self, elapsed: Duration) -> Option<Arc<Style>> {
        let share = progress(&self.target, elapsed);
        (share < 1.0).then(|| {
            let shown = self.from.toward(&Shown::of(&self.target), share);
            Arc::new(shown.applied(&self.target))
        })
    }
}

/// A section growing or shrinking to its height.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reveal {
    /// Its height when it started, in pixels of the screen.
    from: f32,
    /// The height that it goes to: the height that it takes open, once a layout has measured it,
    /// or folded.
    pub(crate) to: Option<f32>,
    /// Whether it opens.
    pub(crate) opening: bool,
    /// The clock that it follows, its root's.
    clock: Clock,
    /// When it started, on its clock: at the first frame after what opened or folded it, so that
    /// its first step shows; none until that frame.
    started: Option<Moment>,
    /// The agents' cause that opened or folded it, which its steps come of; none where no agent did.
    by: Option<By>,
}

impl Reveal {
    /// Its height `elapsed` after it started, in pixels of the screen; none until its open height
    /// is measured.
    fn height(&self, style: &Style, elapsed: Duration) -> Option<f32> {
        let to = self.to?;
        let share = progress(style, elapsed);
        Some(self.from + (to - self.from) * share)
    }
}

/// How far a transition of `style` has gone `elapsed` after it started, eased: 1 once its duration
/// has passed.
fn progress(style: &Style, elapsed: Duration) -> f32 {
    let duration = style.transition.duration;
    if duration <= 0.0 {
        return 1.0;
    }
    style.transition.easing.at(elapsed.as_secs_f32() / duration)
}

/// Whether `style` changes over time.
fn moves(style: &Style) -> bool {
    style.transition.duration > 0.0
}

impl Ui {
    /// Shows `style`, the new style of `id`: at once, or from what `id` shows now, over its
    /// transition, on the host's clock when a state that answers a person changed (`by_person`),
    /// else on its root's. An element styled for the first time shows its style at once.
    pub(crate) fn show_style(
        &mut self,
        id: ElementId,
        style: Arc<Style>,
        first: bool,
        by_person: bool,
    ) {
        let reduced = self.preferences.reduced_motion == Some(true);
        let Some(node) = self.node(id) else {
            return;
        };
        let from = Shown::of(&node.style);
        let same = from == Shown::of(&style);
        if first || reduced || !moves(&style) || same {
            let node = self.node_mut(id).expect("styled above");
            node.style = style;
            node.motion = None;
            if !same {
                node.led_by_motion(false);
            }
            return;
        }
        let clock = if by_person {
            Clock::Host
        } else {
            self.root_clock_of(id)
        };
        let target = self.target_of(id).unwrap_or(TargetId::MAIN);
        let now = self.moment(clock, target);
        let motion = Motion {
            target: style,
            from,
            started: now,
        };
        let shown = self.shown.get(&motion, 0.0);
        let node = self.node_mut(id).expect("styled above");
        node.style = shown;
        node.motion = Some(Box::new(motion));
        if !self.moving.contains(&id) {
            self.moving.push(id);
        }
    }

    /// Starts `id`, a section, growing to its open height or shrinking to its folded one, over its
    /// transition, from the height that it was laid out at; nothing where its style does not move
    /// or it was never laid out.
    pub(crate) fn reveal(&mut self, id: ElementId, opening: bool) {
        let reduced = self.preferences.reduced_motion == Some(true);
        let clock = self.root_clock_of(id);
        let graph = &self.lives.graph;
        let by = graph.an_agent_acts().then(|| graph.acts_now());
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let target = node.motion.as_ref().map_or_else(
            || Arc::clone(&node.style),
            |motion| Arc::clone(&motion.target),
        );
        let from = node.layout.size.height;
        if reduced
            || !moves(&target)
            || !matches!(node.element.kind, Kind::Section { .. })
            || from <= 0.0
        {
            node.reveal = None;
            return;
        }
        // Folded, it keeps its padding, the header in it, and its border.
        let layout = node.layout;
        let folded =
            layout.padding.top + layout.padding.bottom + layout.border.top + layout.border.bottom;
        node.reveal = Some(Reveal {
            from,
            to: (!opening).then_some(folded),
            opening,
            clock,
            started: None,
            by,
        });
        self.mark_layout(id);
        if !self.moving.contains(&id) {
            self.moving.push(id);
        }
    }

    /// Moves the transitions under way of `t`'s elements on to its frame's time, each on its clock:
    /// their elements drawn again, a section laid out again at its height, each ended once its
    /// duration has passed. A section's growing or shrinking that waited for its first frame
    /// starts at it. Another target's wait for its own frame.
    pub(crate) fn step_motions(&mut self, t: TargetId) {
        self.shown.clear();
        for id in std::mem::take(&mut self.moving) {
            let Some(node) = self.node(id) else {
                continue;
            };
            if node.drawn_on != t {
                self.moving.push(id);
                continue;
            }
            let elapsed = node
                .motion
                .as_ref()
                .map(|motion| self.elapsed(motion.started, t));
            let reveal_clock = node
                .reveal
                .and_then(|reveal| reveal.started.is_none().then_some(reveal.clock));
            let reveal_start = reveal_clock.map(|clock| self.moment(clock, t));
            // A motion whose clock is paused keeps what it shows, drawn and laid out as it was.
            let paused = node
                .motion
                .as_ref()
                .is_some_and(|motion| !self.runs(motion.started.clock()));
            let node = self.node_mut(id).expect("moving above");
            if let (Some(reveal), Some(start)) = (node.reveal.as_mut(), reveal_start) {
                reveal.started = Some(start);
            }
            let mut going = self.step_parts(id, t);
            let node = self.node_mut(id).expect("moving above");
            if paused {
                going = true;
            } else if let Some(motion) = node.motion.take() {
                let share = progress(&motion.target, elapsed.unwrap_or_default());
                node.led_by_motion(true);
                let node = if share >= 1.0 {
                    node.style = Arc::clone(&motion.target);
                    node
                } else {
                    let shown = self.shown.get(&motion, share);
                    let node = self.node_mut(id).expect("moving above");
                    node.style = shown;
                    node.motion = Some(motion);
                    going = true;
                    node
                };
                node.changed.paint = true;
            }
            let reveal = self.node(id).and_then(|node| node.reveal);
            let reveal_elapsed = reveal
                .and_then(|reveal| reveal.started)
                .map_or(Duration::ZERO, |started| self.elapsed(started, t));
            let node = self.node_mut(id).expect("moving above");
            if let Some(reveal) = reveal {
                let ended = reveal.to.is_some() && progress(&node.style, reveal_elapsed) >= 1.0;
                if reveal.started.is_some() && !self.runs(reveal.clock) {
                    going = true;
                } else if ended {
                    self.end_reveal(id);
                } else {
                    self.because_of(reveal.by, |ui| ui.mark_layout(id));
                    going = true;
                }
            }
            if going {
                self.moving.push(id);
            }
        }
    }

    /// Has the widget of `id`, which `t` draws, drawn again where one of its parts is on its way to its style;
    /// gives whether one still is. A widget hidden draws nothing, and its motions end as another's.
    fn step_parts(&mut self, id: ElementId, t: TargetId) -> bool {
        let Some(living) = self.node_mut(id).and_then(|node| node.living.as_mut()) else {
            return false;
        };
        if !living.parts_move_on(|_| true) {
            return false;
        }
        let mut parts = std::mem::take(living.parts_shown());
        // A motion whose clock is paused keeps what it shows.
        let runs = parts.clocks().any(|clock| self.runs(clock));
        parts.end_those(|motion| {
            self.runs(motion.started.clock()) && motion.is_over(self.elapsed(motion.started, t))
        });
        let going = parts.move_on();
        let node = self.node_mut(id).expect("moves");
        let living = node.living.as_mut().expect("moves");
        *living.parts_shown() = parts;
        if runs {
            living.draw_again();
            self.touch(id);
        }
        going
    }

    /// Ends at once what moves in `root`, which goes to a target that shows another time.
    pub(super) fn finish_motions_of(&mut self, root: ElementId) {
        for id in self.moving.clone() {
            if self.root_of(id) == Some(root) {
                self.finish_motion(id);
            }
        }
    }

    /// Ends the transition of `id` at once: its style's end shown, a section at its height.
    pub(super) fn finish_motion(&mut self, id: ElementId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        if let Some(living) = &mut node.living
            && living.parts_shown().move_on()
        {
            living.parts_shown().finish();
            living.draw_again();
            self.touch(id);
        }
        let Some(node) = self.node_mut(id) else {
            return;
        };
        if let Some(motion) = node.motion.take() {
            node.style = motion.target;
            node.led_by_motion(true);
            self.mark_paint(id);
        }
        if self.node(id).is_some_and(|node| node.reveal.is_some()) {
            self.end_reveal(id);
        }
    }

    /// Ends the section `id`'s growing or shrinking: laid out at the height of its content again, and
    /// what it holds hidden once it has folded.
    fn end_reveal(&mut self, id: ElementId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let children = node.children.clone();
        let Some(reveal) = node.reveal.take() else {
            return;
        };
        self.because_of(reveal.by, |ui| {
            ui.mark_layout(id);
            if !reveal.opening {
                for child in children {
                    ui.mark_style(child);
                }
            }
        });
    }

    /// The height that `id`, a section that grows or shrinks, is laid out at now, in pixels of the
    /// screen; none for another element, or a section whose open height is not measured yet.
    pub(crate) fn reveal_height(&self, id: ElementId) -> Option<f32> {
        let node = self.node(id)?;
        let reveal = node.reveal?;
        let elapsed = reveal.started.map_or(Duration::ZERO, |started| {
            self.elapsed(started, node.drawn_on)
        });
        reveal.height(node.target(), elapsed)
    }

    /// Whether a transition under way of `t`'s elements goes on at its next frame: one whose clock
    /// runs, a paused root's holding where it is.
    pub(crate) fn motions_go_on(&self, t: TargetId) -> bool {
        self.moving.iter().any(|&id| {
            self.node(id).is_some_and(|node| {
                node.drawn_on == t
                    && (node
                        .motion
                        .as_ref()
                        .is_some_and(|motion| self.runs(motion.started.clock()))
                        || node.reveal.is_some_and(|reveal| self.runs(reveal.clock))
                        || (node.living.as_ref())
                            .is_some_and(|living| living.parts_move_on(|clock| self.runs(clock))))
            })
        })
    }

    /// Starts again at `now` the transitions that follow `root`'s clock, which jumped from
    /// `before`, each carrying the time that it had gone, so that each keeps how far it had gone.
    pub(crate) fn re_anchor(&mut self, root: ElementId, before: RootTime, now: RootTime) {
        let back = |moment: &mut Moment| {
            if let Moment::Root {
                root: each,
                at,
                carried,
            } = moment
                && *each == root
            {
                *carried += before - *at;
                *at = now;
            }
        };
        for id in self.moving.clone() {
            if let Some(node) = self.node_mut(id) {
                if let Some(motion) = node.motion.as_mut() {
                    back(&mut motion.started);
                }
                if let Some(started) = node
                    .reveal
                    .as_mut()
                    .and_then(|reveal| reveal.started.as_mut())
                {
                    back(started);
                }
                let parts = node.living.iter_mut().map(|living| living.parts_shown());
                for motion in parts.flat_map(PartsShown::motions) {
                    back(&mut motion.started);
                }
            }
        }
    }

    /// Measures the open height of the sections of `root` that started to open, as the layout that
    /// just ran laid them out, open and at the height of their content, and marks them laid out
    /// again at the height that they start from. Gives whether any was.
    pub(crate) fn measure_reveals(&mut self, root: ElementId) -> bool {
        let mut measured = Vec::new();
        for &id in &self.moving {
            if self.root_of(id) != Some(root) {
                continue;
            }
            if let Some(node) = self.node(id)
                && let Some(reveal) = node.reveal
                && reveal.opening
                && reveal.to.is_none()
            {
                measured.push((id, node.layout.size.height));
            }
        }
        for &(id, height) in &measured {
            if let Some(reveal) = self.node_mut(id).and_then(|node| node.reveal.as_mut()) {
                reveal.to = Some(height);
            }
            self.mark_layout(id);
        }
        !measured.is_empty()
    }

    /// Whether `id` is a section that shrinks as it folds: what it holds shows until it has.
    pub(crate) fn folding(&self, id: ElementId) -> bool {
        self.node(id)
            .and_then(|node| node.reveal)
            .is_some_and(|reveal| !reveal.opening)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_that_fades_from_transparent_shows_its_own_hue() {
        let orange = Color::srgb(1.0, 0.5, 0.25);
        let shown = between(Color::TRANSPARENT, orange, 0.5).to_srgb();
        for (shown, expected) in shown.into_iter().zip([1.0, 0.5, 0.25, 0.5]) {
            assert!((shown - expected).abs() < 1e-6, "{shown} for {expected}");
        }
    }

    #[test]
    fn a_color_that_does_not_change_is_kept_to_the_bit() {
        for grey in 0..=255 {
            let color = Color::srgb8(grey, grey, grey).with_alpha(0.7);
            assert_eq!(between(color, color, 0.3), color);
        }
    }

    #[test]
    fn a_color_on_its_way_stays_as_far_from_an_end_that_moves() {
        let grey = |light: f32, alpha: f32| Color::srgb(light, light, light).with_alpha(alpha);
        let red = Color::srgb(1.0, 0.0, 0.0);
        assert_eq!(carried(red, red, grey(0.4, 0.3)), grey(0.4, 0.3));
        assert_eq!(carried(grey(0.4, 0.3), red, red), grey(0.4, 0.3));
        let moved = carried(grey(0.8, 1.0), grey(0.5, 1.0), grey(0.3, 1.0)).to_srgb();
        assert!(
            (moved[0] - 0.6).abs() < 1e-3 && moved[3] == 1.0,
            "{moved:?}"
        );
        assert!((carried_by(0.8, 0.5, 0.3) - 0.6).abs() < 1e-6);
        // Never past what one of the ends of the way left shows, whatever their alphas.
        let steps = [0.0, 0.2, 0.5, 1.0];
        let each = || {
            steps
                .map(|light| steps.map(|alpha| grey(light, alpha)))
                .into_iter()
                .flatten()
        };
        for (from, old) in each().flat_map(|from| each().map(move |old| (from, old))) {
            for new in each() {
                let moved = carried(from, old, new).to_srgb();
                let ends = [from, new].map(Color::to_srgb);
                for at in [0, 3] {
                    let shown = ends.iter().filter(|end| at == 3 || end[3] > 0.0);
                    let within = shown.map(|end| end[at]);
                    let (least, most) = within.fold((1.0_f32, 0.0_f32), |(least, most), end| {
                        (least.min(end), most.max(end))
                    });
                    let holds =
                        moved[3] == 0.0 || (least - 1e-3..=most + 1e-3).contains(&moved[at]);
                    assert!(holds, "{from:?} over {old:?}, then {new:?}: {moved:?}");
                }
            }
        }
    }

    #[test]
    fn what_a_transition_shows_is_carried_whole() {
        let shown = |light: f32, opacity| Shown {
            colors: [Color::srgb(light, light, light); COLORS],
            opacity,
            own: OwnColors::of([Color::srgb(light, 0.0, 0.0)].into_iter()),
        };
        let moved = shown(0.8, 0.8).carried(&shown(0.5, 0.5), &shown(0.3, 0.3));
        assert!((moved.opacity - 0.6).abs() < 1e-6);
        let own = moved.own.each().next().expect("one");
        for color in moved.colors.into_iter().chain([own]) {
            assert!((color.to_srgb()[0] - 0.6).abs() < 1e-3, "{color:?}");
        }
    }
}
