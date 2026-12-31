//! The parts of a kind: the named pieces that draw it, which a style sheet reaches one by one.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use super::{Parts, StyleLeaf, is_among, is_states_name};
use crate::style::{Dimension, LayoutStyle, PaintStyle, Same as _, Style, StyleDeclaration};
use crate::tree::{Clock, Motion, Shown};

/// A named piece that draws a kind of behaviour: a slider's rail, its knob. The widget gives it its box each
/// time that it draws ([`DrawCx::part`](super::DrawCx::part)); a rule that names the kind and the part styles
/// it, `select kind=mixer.fader part=knob`, in the states of the widget. It takes no input and means nothing.
///
/// A rule may set its paint, but no backdrop, its transition, and what else it [reads](Self::reads).
#[derive(Clone, Copy, Debug)]
pub struct PartSpec {
    pub(crate) name: &'static str,
    leaves: &'static [&'static str],
    sized: bool,
}

impl PartSpec {
    /// The part `name`.
    ///
    /// # Panics
    ///
    /// Which stops the build of one written in a `static` or a `const`: for a name that is not a lowercase
    /// letter, then lowercase letters, digits or `_`.
    pub const fn new(name: &'static str) -> Self {
        assert!(
            is_states_name(name),
            "a part is named in lowercase letters, digits and `_`, a letter first"
        );
        Self {
            name,
            leaves: &[],
            sized: false,
        }
    }

    /// What it reads of a style beyond its paint and its transition, as [`StyleLeaf`] names it, `text`,
    /// `control.mark`, `icons.tick`: each is its widget's where no rule sets it.
    ///
    /// # Panics
    ///
    /// Which stops the build of one written in a `static` or a `const`: if a style has no such leaf.
    #[must_use]
    pub const fn reads(mut self, leaves: &'static [&'static str]) -> Self {
        let mut at = 0;
        while at < leaves.len() {
            assert!(
                is_among(leaves[at], StyleLeaf::COLORS) || is_among(leaves[at], StyleLeaf::OTHERS),
                "no such leaf of a style"
            );
            at += 1;
        }
        self.leaves = leaves;
        self
    }

    /// A rule may set its width and height, `layout { size 20 20; }`, which its widget asks for by
    /// [`World::part_size`](super::World::part_size).
    #[must_use]
    pub const fn sized(mut self) -> Self {
        self.sized = true;
        self
    }

    /// Whether a rule for it may set the leaf at `path`.
    pub(crate) fn takes(&self, path: &str) -> bool {
        if path.starts_with("paint.") {
            return path != "paint.backdrop";
        }
        if path.starts_with("layout.") {
            return self.sized && path.starts_with("layout.size");
        }
        let leaf = if path.starts_with("text.style.") || path == "text.color" {
            "text"
        } else {
            path
        };
        path.starts_with("transition.") || self.leaves.contains(&leaf)
    }

    /// Whether `other` is this part.
    pub(super) fn is(&self, other: &Self) -> bool {
        (self.name, self.leaves, self.sized) == (other.name, other.leaves, other.sized)
    }
}

/// How the rules style the parts, and the pieces that the look adds, of the elements that they alike select: of
/// one kind, whose widgets go to one style.
#[derive(Debug)]
pub(crate) struct PartStyles {
    /// The parts that a rule sets something of; the others are drawn as their widget has them.
    styled: Vec<PartStyle>,
    /// The style that their widgets go to, which a part takes where no rule sets it.
    widget: Arc<Style>,
    /// What the look draws it with; none for what its crate does.
    pub(super) tree: Option<&'static Parts>,
}

#[derive(Debug)]
pub(crate) struct PartStyle {
    pub(crate) name: &'static str,
    /// The style that the widget goes to, with all that the rules set but the paint.
    pub(crate) style: Arc<Style>,
    /// What they set of the colors besides the paint, over those that the widget shows on its way there.
    pub(crate) colors: Vec<StyleDeclaration>,
    /// What they set of the paint, over the one that the widget gives.
    pub(crate) paint: Vec<StyleDeclaration>,
    /// Whether they set the size of its text.
    pub(crate) sized: bool,
    /// Whether its fonts draw nothing.
    pub(crate) fontless: bool,
}

impl PartStyle {
    pub(crate) fn new(name: &'static str, widget: &Style) -> Self {
        let mut style = widget.clone();
        style.layout = LayoutStyle::default();
        Self {
            name,
            style: Arc::new(style),
            colors: Vec::new(),
            paint: Vec::new(),
            sized: false,
            fontless: false,
        }
    }
}

impl PartStyles {
    pub(crate) fn new(
        widget: Arc<Style>,
        styled: Vec<PartStyle>,
        tree: Option<&'static Parts>,
    ) -> Self {
        Self {
            styled,
            widget,
            tree,
        }
    }

    /// What the rules set of the part `name`; none where they say nothing of it.
    fn of(&self, name: &str) -> Option<&PartStyle> {
        self.styled.iter().find(|part| part.name == name)
    }

    /// The style of the part `name`, its paint aside, of a widget that shows `widget`, with its
    /// [`fontless`](Self::fontless).
    pub(super) fn style(&self, name: &str, widget: &Arc<Style>) -> (Arc<Style>, Option<bool>) {
        let Some(part) = self.of(name) else {
            return (Arc::clone(widget), None);
        };
        let style = if Arc::ptr_eq(widget, &self.widget) {
            Arc::clone(&part.style)
        } else {
            let mut style = Shown::of(widget).applied(&part.style);
            for declaration in &part.colors {
                declaration.apply(&mut style);
            }
            Arc::new(style)
        };
        (style, Some(part.fontless))
    }

    /// Whether the rules give the part `name` fonts that draw nothing; none where they say nothing of it.
    pub(super) fn fontless(&self, name: &str) -> Option<bool> {
        self.of(name).map(|part| part.fontless)
    }

    /// The width and height that the rules give the part `name`, in logical pixels, those that they do not give
    /// taken from `without`.
    pub(super) fn size(&self, name: &str, without: [f32; 2]) -> [f32; 2] {
        let Some(part) = self.of(name) else {
            return without;
        };
        let given = part.style.layout.size;
        std::array::from_fn(|axis| match given[axis] {
            Dimension::Pixels(length) => length.max(0.0),
            Dimension::Share(share) => (without[axis] * share).max(0.0),
            Dimension::Auto => without[axis],
        })
    }

    /// The whole style of the part `name`, whose widget shows `widget` and paints it as `rest`.
    fn made(&self, name: &str, rest: &PaintStyle, widget: &Arc<Style>) -> Style {
        let mut style = Arc::unwrap_or_clone(self.style(name, widget).0);
        style.paint = *rest;
        let Some(part) = self.of(name) else {
            // Its widget's margins and size are not a piece's.
            style.layout = LayoutStyle::default();
            return style;
        };
        for declaration in &part.paint {
            declaration.apply(&mut style);
        }
        style
    }
}

/// What a widget keeps of each of its parts that it drew, where a rule may style them: the colors of one that a
/// rule names go from what they showed to what they become over the transition of its style; another shows what
/// its widget paints, as where no rule names any. One drawn several times, a mark at each step of a scale, is kept
/// once for each, in their order.
#[derive(Clone, Default)]
pub(crate) struct PartsShown {
    parts: Vec<PartShown>,
    /// Whether the widget's own style was on its way as it was last drawn.
    widget_moved: bool,
    /// Whether it is, or was then: what the widget paints changes with it, by steps that no part goes to over a
    /// time of its own.
    follows: bool,
    /// The place after the part last drawn, where the next is looked for first, as parts are drawn in one order
    /// again and again; and how many kept from the drawing before are not drawn yet.
    next: usize,
    left: usize,
}

#[derive(Clone)]
struct PartShown {
    name: &'static str,
    /// Whether the drawing under way drew it.
    drawn: bool,
    /// What its style was made of: how the rules styled it, how its widget painted it and
    /// the style that the widget showed.
    by: Rc<PartStyles>,
    rest: PaintStyle,
    widget: Arc<Style>,
    /// The style that it has, or goes to.
    target: Arc<Style>,
    motion: Option<Rc<Motion>>,
    /// The time gone since its motion began.
    elapsed: Duration,
}

impl PartsShown {
    /// Whether one is on its way to its style.
    pub(crate) fn move_on(&self) -> bool {
        self.parts.iter().any(|part| part.motion.is_some())
    }

    /// The clocks of the motions under way.
    pub(crate) fn clocks(&self) -> impl Iterator<Item = Clock> {
        let motions = self.parts.iter().filter_map(|part| part.motion.as_ref());
        motions.map(|motion| motion.started.clock())
    }

    /// The motions under way.
    pub(crate) fn motions(&mut self) -> impl Iterator<Item = &mut Motion> {
        // One is held elsewhere only as a check draws beside, which moves nothing.
        let motions = self
            .parts
            .iter_mut()
            .filter_map(|part| part.motion.as_mut());
        motions.filter_map(Rc::get_mut)
    }

    /// Reads how far each motion is gone, `elapsed` giving the time since it began.
    pub(crate) fn read_clock(&mut self, elapsed: impl Fn(&Motion) -> Duration) {
        for part in &mut self.parts {
            if let Some(motion) = &part.motion {
                part.elapsed = elapsed(motion);
            }
        }
    }

    /// Ends each motion that is `over`, its part drawn or not.
    pub(crate) fn end_those(&mut self, over: impl Fn(&Motion) -> bool) {
        for part in &mut self.parts {
            part.motion.take_if(|motion| over(motion));
        }
    }

    /// A drawing begins, of a widget whose own style is on its way or not.
    pub(crate) fn begin(&mut self, widget_moves: bool) {
        self.follows = widget_moves || self.widget_moved;
        self.widget_moved = widget_moves;
        (self.next, self.left) = (0, self.parts.len());
    }

    /// Forgets what the drawing that ends did not draw: a part drawn again later starts from nothing.
    pub(crate) fn drawn(&mut self) {
        self.parts
            .retain_mut(|part| std::mem::take(&mut part.drawn));
    }

    /// Ends every motion at once.
    pub(crate) fn finish(&mut self) {
        for part in &mut self.parts {
            part.motion = None;
        }
    }

    /// What is kept of the part `name` that this drawing draws now; none where the one before drew no more of them.
    fn kept(&mut self, name: &str) -> Option<&mut PartShown> {
        if self.left == 0 {
            return None;
        }
        let same = |part: &PartShown| part.name == name && !part.drawn;
        let after = self.parts[self.next..].iter().position(same);
        let at = match after {
            Some(after) => self.next + after,
            None => self.parts[..self.next].iter().position(same)?,
        };
        (self.next, self.left) = (at + 1, self.left - 1);
        Some(&mut self.parts[at])
    }

    /// The style that the part `name` shows now, the next of this name that this drawing draws, its widget, which
    /// shows `widget`, painting it as `rest` and the rules styling it as `by` says; `start` begins a motion from
    /// the style that it showed to the one that it takes, or gives none where it takes it at once.
    pub(super) fn show(
        &mut self,
        name: &'static str,
        by: &Rc<PartStyles>,
        (rest, widget): (&PaintStyle, &Arc<Style>),
        start: impl FnOnce(&Style, &Arc<Style>) -> Option<Motion>,
    ) -> Arc<Style> {
        let follows = self.follows;
        let Some(part) = self.kept(name) else {
            let target = Arc::new(by.made(name, rest, widget));
            self.parts.push(PartShown {
                name,
                drawn: true,
                by: Rc::clone(by),
                rest: *rest,
                widget: Arc::clone(widget),
                target: Arc::clone(&target),
                motion: None,
                elapsed: Duration::ZERO,
            });
            return target;
        };
        part.drawn = true;
        let now = part.now();
        let same_rules = Rc::ptr_eq(&part.by, by);
        if same_rules && part.rest.same(rest) && Arc::ptr_eq(&part.widget, widget) {
            return now;
        }
        let target = by.made(name, rest, widget);
        let changed = !target.same(&part.target);
        // What the rules change starts a motion; what its widget changes, where a rule names the part, and where the
        // widget is not on its own way, whose steps these are.
        let starts = changed && {
            let named = by.of(name).is_some() || part.by.of(name).is_some();
            let ruled = || !by.made(name, &part.rest, &part.widget).same(&part.target);
            named && (!follows || (!same_rules && ruled()))
        };
        (part.by, part.rest, part.widget) = (Rc::clone(by), *rest, Arc::clone(widget));
        if !changed {
            return now;
        }
        part.target = Arc::new(target);
        if starts {
            part.motion = start(&now, &part.target).map(Rc::new);
            part.elapsed = Duration::ZERO;
        } else if let Some(motion) = &mut part.motion {
            // It goes on to where its widget now leads it.
            *motion = Rc::new(motion.toward(&part.target));
        }
        part.now()
    }
}

impl PartShown {
    /// The style that it shows now.
    fn now(&self) -> Arc<Style> {
        let shown = self
            .motion
            .as_ref()
            .and_then(|motion| motion.shown(self.elapsed));
        shown.unwrap_or_else(|| Arc::clone(&self.target))
    }
}
