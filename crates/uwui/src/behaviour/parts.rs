//! The parts of a kind: the named pieces that draw it, which a style sheet reaches one by one.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use super::{Parts, StyleLeaf, is_among, is_states_name};
use crate::style::{Dimension, LayoutStyle, PaintStyle, Same as _, Style, StyleDeclaration};
use crate::tree::{Clock, Motion};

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
/// one kind, whose widgets take one style.
#[derive(Debug)]
pub(crate) struct PartStyles {
    /// The parts that a rule sets something of; the others are drawn as their widget has them.
    styled: Vec<PartStyle>,
    /// The style that a part takes from its widget where no rule sets it.
    widget: Arc<Style>,
    /// What the look draws it with; none for what its crate does.
    pub(super) tree: Option<&'static Parts>,
}

#[derive(Debug)]
pub(crate) struct PartStyle {
    name: &'static str,
    /// The widget's style, with all that the rules set but the paint.
    style: Arc<Style>,
    /// What they set of the paint, over the one that the widget gives.
    paint: Vec<StyleDeclaration>,
}

impl PartStyle {
    pub(crate) fn new(name: &'static str, style: Arc<Style>, paint: Vec<StyleDeclaration>) -> Self {
        Self { name, style, paint }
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

    /// The style of the part `name`, its paint aside.
    pub(super) fn style(&self, name: &str) -> &Arc<Style> {
        let styled = self.styled.iter().find(|part| part.name == name);
        styled.map_or(&self.widget, |part| &part.style)
    }

    /// The width and height that the rules give the part `name`, in logical pixels, those that they do not give
    /// taken from `without`.
    pub(super) fn size(&self, name: &str, without: [f32; 2]) -> [f32; 2] {
        let Some(part) = self.styled.iter().find(|part| part.name == name) else {
            return without;
        };
        let given = part.style.layout.size;
        std::array::from_fn(|axis| match given[axis] {
            Dimension::Pixels(length) => length.max(0.0),
            Dimension::Share(share) => (without[axis] * share).max(0.0),
            Dimension::Auto => without[axis],
        })
    }

    /// The whole style of the part `name`, whose widget paints it as `rest`.
    fn made(&self, name: &str, rest: &PaintStyle) -> Style {
        let styled = self.styled.iter().find(|part| part.name == name);
        let mut style = (**self.style(name)).clone();
        style.paint = *rest;
        if styled.is_none() {
            // Its widget's margins and size are not a piece's.
            style.layout = LayoutStyle::default();
        }
        for declaration in styled.iter().flat_map(|part| &part.paint) {
            declaration.apply(&mut style);
        }
        style
    }
}

/// What a widget keeps of each of its parts that it drew, where a rule may style them: its colors go from what
/// they showed to what they become over the transition of its style. One drawn several times, a mark at each
/// step of a scale, is kept once for each, in their order.
#[derive(Clone, Default)]
pub(crate) struct PartsShown(Vec<PartShown>);

#[derive(Clone)]
struct PartShown {
    name: &'static str,
    /// Whether the drawing under way drew it.
    drawn: bool,
    /// What its style was made of: how the rules styled it, and how its widget painted it.
    by: Rc<PartStyles>,
    rest: PaintStyle,
    /// The style that it has, or goes to.
    target: Arc<Style>,
    motion: Option<Rc<Motion>>,
    /// The time gone since its motion began.
    elapsed: Duration,
}

impl PartsShown {
    /// Whether one is on its way to its style.
    pub(crate) fn move_on(&self) -> bool {
        self.0.iter().any(|part| part.motion.is_some())
    }

    /// The clocks of the motions under way.
    pub(crate) fn clocks(&self) -> impl Iterator<Item = Clock> {
        let motions = self.0.iter().filter_map(|part| part.motion.as_ref());
        motions.map(|motion| motion.started.clock())
    }

    /// The motions under way.
    pub(crate) fn motions(&mut self) -> impl Iterator<Item = &mut Motion> {
        // One is held elsewhere only as a check draws beside, which moves nothing.
        let motions = self.0.iter_mut().filter_map(|part| part.motion.as_mut());
        motions.filter_map(Rc::get_mut)
    }

    /// Reads how far each motion is gone, `elapsed` giving the time since it began.
    pub(crate) fn read_clock(&mut self, elapsed: impl Fn(&Motion) -> Duration) {
        for part in &mut self.0 {
            if let Some(motion) = &part.motion {
                part.elapsed = elapsed(motion);
            }
        }
    }

    /// Forgets what the drawing that ends did not draw: a part drawn again later starts from nothing.
    pub(crate) fn drawn(&mut self) {
        self.0.retain_mut(|part| std::mem::take(&mut part.drawn));
    }

    /// Ends every motion at once.
    pub(crate) fn finish(&mut self) {
        for part in &mut self.0 {
            part.motion = None;
        }
    }

    /// The style that the part `name` shows now, the next of this name that this drawing draws, its widget painting it as `rest` and the rules styling it as
    /// `by` says; `start` begins a motion from the style that it showed to the one that it takes, or gives none
    /// where it takes it at once.
    pub(super) fn show(
        &mut self,
        name: &'static str,
        by: &Rc<PartStyles>,
        rest: &PaintStyle,
        start: impl FnOnce(&Style, &Arc<Style>) -> Option<Motion>,
    ) -> Arc<Style> {
        let mut before = self.0.iter_mut();
        let Some(part) = before.find(|part| part.name == name && !part.drawn) else {
            let target = Arc::new(by.made(name, rest));
            self.0.push(PartShown {
                name,
                drawn: true,
                by: Rc::clone(by),
                rest: *rest,
                target: Arc::clone(&target),
                motion: None,
                elapsed: Duration::ZERO,
            });
            return target;
        };
        part.drawn = true;
        let now = part.now();
        if Rc::ptr_eq(&part.by, by) && part.rest.same(rest) {
            return now;
        }
        (part.by, part.rest) = (Rc::clone(by), *rest);
        let target = by.made(name, rest);
        if target.same(&part.target) {
            return now;
        }
        part.target = Arc::new(target);
        part.motion = start(&now, &part.target).map(Rc::new);
        part.elapsed = Duration::ZERO;
        part.now()
    }
}

impl PartShown {
    /// The style that it shows now, its motion ended once it is there.
    fn now(&mut self) -> Arc<Style> {
        let shown = self
            .motion
            .as_ref()
            .and_then(|motion| motion.shown(self.elapsed));
        if shown.is_none() {
            self.motion = None;
        }
        shown.unwrap_or_else(|| Arc::clone(&self.target))
    }
}
