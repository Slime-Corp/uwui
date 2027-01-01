//! The contexts through which a behaviour's calls reach the world.

use std::fmt;
use std::panic::Location;
use std::sync::Arc;

use super::reads::{Facts, Reads, bit, with_bit};
use super::{Group, PartsShown, Properties};
use crate::Rect;
use crate::action::{ActionKind, FieldValue, Origin};
use crate::color::Color;
use crate::display::{BoxPrimitive, Primitive, TextPrimitive};
use crate::input::Modifiers;
use crate::style::{ControlStyle, Icons, PaintStyle, Style, TextLook};
use crate::text::{Fonts, Locale, StyledText, Text, TextBounds, TextCache, TextLayout, TextStyle};
use crate::theme::{Token, TokenKind, unwrapped};
use crate::tree::{LayoutDirection, Moment, Motion, Role, ValueRange};
use sealed::Context as _;

/// What a call asked, done once it has ended.
#[derive(Debug)]
pub(crate) enum Ask {
    Checked(bool),
    /// A state of its kind's own, by its bit.
    State(u32, bool),
    Tell(ActionKind),
}

/// What a behaviour drew, each with the rectangle that it is cut to, from its box's top left corner.
pub(crate) type Drawn = Vec<(Primitive, Option<Rect>)>;

/// What each context reaches: the texts, and what the call reads, asks and draws, which stays in its place as the
/// contexts are made and dropped, being large.
pub(crate) struct Core<'a> {
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) texts: &'a mut TextCache,
    pub(crate) held: &'a mut Held,
}

/// What a call reads, asks and draws, kept for the tree that makes it.
pub(crate) struct Held {
    pub(crate) reads: Reads,
    pub(crate) asks: Vec<Ask>,
    pub(crate) drawn: Drawn,
    /// What it drew of its parts, where a look lays them among its own pieces.
    pub(crate) groups: Vec<Group>,
    /// What its parts show, for a call that draws.
    pub(crate) parts: PartsShown,
    /// When a motion of theirs that begins now does; none where nothing moves.
    pub(crate) moment: Option<Moment>,
    pub(crate) clip: Option<Rect>,
    pub(crate) modifiers: Modifiers,
    pub(crate) origin: Origin,
    /// Whether it laid out a text that shows something, in the element's own fonts.
    pub(crate) wrote_text: bool,
    /// The styles of its parts that it laid such a text out in, where the rules give the part fonts that draw
    /// nothing.
    pub(crate) fontless: Vec<Arc<Style>>,
    /// Whether the description was given to a behaviour that has no [`given`](super::Behaviour::given) of its own.
    pub(crate) kept_nothing: bool,
}

impl Held {
    pub(crate) fn new(facts: Facts, modifiers: Modifiers, origin: Origin) -> Self {
        Self {
            reads: Reads::new(facts),
            asks: Vec::new(),
            drawn: Drawn::new(),
            groups: Vec::new(),
            parts: PartsShown::default(),
            moment: None,
            clip: None,
            modifiers,
            origin,
            wrote_text: false,
            fontless: Vec::new(),
            kept_nothing: false,
        }
    }
}

pub(crate) mod sealed {
    use std::sync::Arc;

    use super::super::reads::{Facts, Reads, Within};
    use crate::style::Style;

    pub trait Context {
        fn reads_mut(&mut self) -> &mut Reads;

        /// The world, `bit` of it written down as read.
        fn noted(&mut self, bit: u16) -> &Facts {
            let reads = self.reads_mut();
            reads.mask |= bit;
            &reads.facts
        }

        /// Runs `run` as if the element's style were `style`, that of one of its parts, where there is one, with
        /// whether the rules give it fonts that draw nothing.
        fn in_style<R>(
            &mut self,
            style: Option<(Arc<Style>, Option<bool>)>,
            run: impl FnOnce(&mut Self) -> R,
        ) -> R
        where
            Self: Sized,
        {
            let Some((style, fontless)) = style else {
                return run(self);
            };
            let reads = self.reads_mut();
            let widget = Arc::clone(reads.widgets_style());
            let within = reads.within.replace(Within { widget, fontless });
            let around = std::mem::replace(&mut reads.facts.style, style);
            let done = run(self);
            let reads = self.reads_mut();
            (reads.facts.style, reads.within) = (around, within);
            done
        }
    }
}

/// What a context reads of the world, each read written down. A widget's own functions take any context
/// by this trait.
pub trait World: sealed::Context {
    /// The style of its text: fonts, size, weight, alignment.
    fn text_style(&mut self) -> &TextStyle {
        &self.noted(bit::TEXT_STYLE).style.text.style
    }

    /// Its text's style with its colors.
    fn text_look(&mut self) -> &TextLook {
        &self.noted(bit::TEXT_LOOK).style.text
    }

    /// The parts of its control: a size, a radius, in logical pixels, and colors.
    fn control(&mut self) -> ControlStyle {
        self.noted(bit::CONTROL).style.control
    }

    /// The glyphs of its look's font of icons.
    fn icons(&mut self) -> &Icons {
        &self.noted(bit::ICONS).style.icons
    }

    /// The properties that its kind has of its own, as the sheets, the element's own style and a transition
    /// make them: `P` is the struct that the kind names ([`KindSpec::own`](super::KindSpec::own)). It is read
    /// whole: once one of them changes, the call is made again, a color that moves in a transition at each frame.
    ///
    /// # Panics
    ///
    /// If its kind names another struct, or none.
    #[track_caller]
    fn own<P: Properties>(&mut self) -> P {
        self.noted(bit::OWN).style.own.read()
    }

    /// The value that the themes give `token`, one of a list that its crate declared
    /// ([`Ui::declare_tokens`](crate::tree::Ui::declare_tokens)), or its fallback: the call is made again once
    /// a change of theme gives it another. What a style sheet should be able to set for one element alone is a
    /// property of the kind's own instead ([`World::own`]), which takes a token too.
    #[track_caller]
    fn token<K: TokenKind>(&mut self, token: &Token<K>) -> K::Value {
        let value = self.reads_mut().token(token.erased(), Location::caller());
        unwrapped::<K>(value).expect("a token's value is of its kind")
    }

    /// Whether the person asked for less motion ([`Ui::set_preferences`](crate::tree::Ui::set_preferences)):
    /// what moves by itself is drawn where it ends.
    fn reduced_motion(&mut self) -> bool {
        self.noted(bit::REDUCED_MOTION).reduced_motion
    }

    /// The locale of the application ([`Ui::set_locale`](crate::tree::Ui::set_locale)), by which its context writes
    /// the [texts](Text) given to it: for a widget that reads a number, or orders names. Every call is made again
    /// once it changes.
    fn locale(&mut self) -> &Locale {
        &self.reads_mut().facts.locale
    }

    /// The pixels of the screen in a logical pixel.
    fn scale(&mut self) -> f32 {
        self.noted(bit::SCALE).scale
    }

    /// Whether its lines are laid out from right to left.
    fn right_to_left(&mut self) -> bool {
        self.noted(bit::DIRECTION).right_to_left
    }

    /// Whether it holds the focus.
    fn focused(&mut self) -> bool {
        self.noted(bit::FOCUSED).state.focused
    }

    /// Whether it holds a focus that shows ([`ElementState::focus_visible`]).
    ///
    /// [`ElementState::focus_visible`]: crate::tree::ElementState::focus_visible
    fn focus_visible(&mut self) -> bool {
        self.noted(bit::FOCUS_VISIBLE).state.focus_visible
    }

    /// Whether the pointer is over it.
    fn hovered(&mut self) -> bool {
        self.noted(bit::HOVERED).state.hovered
    }

    /// Whether it is pressed.
    fn pressed(&mut self) -> bool {
        self.noted(bit::PRESSED).state.pressed
    }

    /// Whether it is checked: what a context's `set_checked` said last, or what the program did since
    /// ([`Ui::set_state`](crate::tree::Ui::set_state)). The element keeps it: a widget that kept its own beside
    /// would show another than it means.
    fn checked(&mut self) -> bool {
        self.noted(bit::CHECKED).state.checked
    }

    /// Whether it is in `state`, one of its kind's own ([`KindSpec::states`](super::KindSpec::states)): what a
    /// context's `set_state` said last.
    ///
    /// # Panics
    ///
    /// If its kind has no such state.
    #[track_caller]
    fn state(&mut self, state: &str) -> bool {
        let reads = self.reads_mut();
        let bit = reads.facts.kind.state_bit(state);
        reads.own_states |= bit;
        reads.facts.state.own & bit != 0
    }

    /// The width and height of its part `part`, in logical pixels, those of `without` that no rule gives: a rule
    /// sets them for a part that is [sized](super::PartSpec::sized), a share, `(%)50`, of these.
    ///
    /// # Panics
    ///
    /// If its kind has no such part.
    #[track_caller]
    fn part_size(&mut self, part: &str, without: [f32; 2]) -> [f32; 2] {
        let facts = self.noted(bit::PARTS);
        let part = facts.kind.part(part);
        let styles = facts.parts.as_ref();
        styles.map_or(without, |styles| styles.size(part.name, without))
    }

    /// Runs `run`, in which the context reads the text, the control and the icons of its part `part`: what a
    /// label is measured with, that [`DrawCx::part`] draws.
    ///
    /// # Panics
    ///
    /// If its kind has no such part.
    #[track_caller]
    fn within_part<R>(&mut self, part: &str, run: impl FnOnce(&mut Self) -> R) -> R
    where
        Self: Sized,
    {
        self.noted(bit::PARTS);
        let reads = self.reads_mut();
        let (facts, widget) = (&reads.facts, reads.widgets_style());
        let part = facts.kind.part(part);
        let styles = facts.parts.as_ref();
        let style = styles.map(|styles| styles.style(part.name, widget));
        self.in_style(style, run)
    }

    /// Whether it takes no input.
    fn disabled(&mut self) -> bool {
        self.noted(bit::DISABLED).state.shows_disabled()
    }
}

/// What a context that lays texts out gives besides.
pub trait LayOut: World {
    /// `text`, as the application's locale writes it, laid out in `style` within `bounds`, in logical pixels, at
    /// the scale of the screen; kept by the interface from one call to the next.
    fn lay_out(&mut self, text: &Text, style: &TextStyle, bounds: TextBounds) -> Arc<TextLayout>;

    /// `text` laid out in the element's own style.
    fn lay_out_own(&mut self, text: &Text, bounds: TextBounds) -> Arc<TextLayout>;
}

/// What a context whose element has a box gives besides, in pixels of the screen.
pub trait Boxed: World {
    /// The width and height of its box.
    fn size(&mut self) -> [f32; 2] {
        self.noted(bit::BOX).size
    }

    /// The part of its box inside its padding.
    fn content(&mut self) -> Rect {
        self.noted(bit::BOX).content
    }

    /// The box of what the program put in its slot `slot`, from its box's top left corner; none where it put
    /// nothing there.
    ///
    /// # Panics
    ///
    /// If its kind has no such slot ([`KindSpec::slots`](super::KindSpec::slots)).
    #[track_caller]
    fn slot(&mut self, slot: &str) -> Option<Rect> {
        let facts = self.noted(bit::BOX);
        assert!(
            facts.kind.has_slot(slot),
            "`{}` has no slot `{slot}`: `KindSpec::slots` gives its own",
            facts.kind.name
        );
        let mut slots = facts.slots.iter();
        slots.find(|(name, _)| *name == slot).map(|&(_, rect)| rect)
    }
}

macro_rules! context {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        pub struct $name<'a>(pub(crate) Core<'a>);

        impl fmt::Debug for $name<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }
    };
}

macro_rules! reads_the_world {
    ($($name:ident),*) => {$(
        impl sealed::Context for $name<'_> {
            fn reads_mut(&mut self) -> &mut Reads {
                &mut self.0.held.reads
            }
        }

        impl World for $name<'_> {}

        impl LayOut for $name<'_> {
            fn lay_out(
                &mut self,
                text: &Text,
                style: &TextStyle,
                bounds: TextBounds,
            ) -> Arc<TextLayout> {
                let scale = self.scale();
                let core = &mut self.0;
                let text = text.written(&core.held.reads.facts.locale);
                core.texts.get(core.fonts, StyledText::new(&text, style), scale, bounds)
            }

            fn lay_out_own(&mut self, text: &Text, bounds: TextBounds) -> Arc<TextLayout> {
                let style = Arc::clone(&self.noted(bit::TEXT_STYLE).style);
                if !text.is_empty() {
                    let held = &mut *self.0.held;
                    let fonts = &style.text.style.fonts;
                    match held.reads.within.as_ref().and_then(|within| within.fontless) {
                        None => held.wrote_text = true,
                        Some(true) if !held.fontless.iter().any(|told| told.text.style.fonts == *fonts) => {
                            held.fontless.push(Arc::clone(&style));
                        }
                        Some(_) => {}
                    }
                }
                self.lay_out(text, &style.text.style, bounds)
            }
        }
    )*};
}

context!(
    /// What [`Behaviour::mount`](super::Behaviour::mount) reaches: nothing of the world, since the element has
    /// no style yet and the call is not made again.
    MountCx
);
context!(
    /// What [`Behaviour::given`](super::Behaviour::given) reaches: nothing of the world, since the next frame
    /// may give the element another style and the call is not made again.
    GivenCx
);
context!(
    /// What [`Behaviour::measure`](super::Behaviour::measure) reaches.
    MeasureCx
);
context!(
    /// What [`Behaviour::laid_out`](super::Behaviour::laid_out) reaches.
    LaidCx
);
context!(
    /// What [`Behaviour::draw`](super::Behaviour::draw) reaches.
    DrawCx
);
context!(
    /// What [`Behaviour::input`](super::Behaviour::input) reaches.
    InputCx
);
context!(
    /// What [`Behaviour::act`](super::Behaviour::act) and
    /// [`Behaviour::unmount`](super::Behaviour::unmount) reach.
    ActCx
);

reads_the_world!(MeasureCx, LaidCx, DrawCx, InputCx, ActCx);

impl Boxed for LaidCx<'_> {}
impl Boxed for DrawCx<'_> {}
impl Boxed for InputCx<'_> {}
impl Boxed for ActCx<'_> {}

macro_rules! states {
    ($($name:ident),*) => {$(
        impl $name<'_> {
            /// Says whether the element is checked from now on
            /// ([`ElementState::checked`](crate::tree::ElementState::checked)): what the rules of a style sheet
            /// select it by, and what it means.
            pub fn set_checked(&mut self, checked: bool) {
                self.0.held.reads.facts.state.checked = checked;
                self.0.held.asks.push(Ask::Checked(checked));
            }

            /// Says whether the element is in `state` from now on, one of its kind's own
            /// ([`KindSpec::states`](super::KindSpec::states)): what the rules of a style sheet select it by.
            ///
            /// # Panics
            ///
            /// If its kind has no such state.
            #[track_caller]
            pub fn set_state(&mut self, state: &str, holds: bool) {
                let facts = &mut self.0.held.reads.facts;
                let bit = facts.kind.state_bit(state);
                facts.state.own = with_bit(facts.state.own, bit, holds);
                self.0.held.asks.push(Ask::State(bit, holds));
            }
        }
    )*};
}

macro_rules! tells {
    ($($name:ident),*) => {$(
        impl $name<'_> {
            /// Tells the program that the value that the element holds changed
            /// ([`ActionKind::Changed`]).
            pub fn changed(&mut self, value: FieldValue) {
                self.0.held.asks.push(Ask::Tell(ActionKind::Changed(value)));
            }

            /// Tells the program the value that the element holds, settled ([`ActionKind::Committed`]). A call
            /// that does begins no other value: whoever writes the state next is held for its one author.
            pub fn committed(&mut self, value: FieldValue) {
                self.0.held.asks.push(Ask::Tell(ActionKind::Committed(value)));
            }

            /// Who does this.
            pub fn origin(&self) -> Origin {
                self.0.held.origin
            }
        }
    )*};
}

states!(MountCx, GivenCx, InputCx, ActCx);
tells!(InputCx, ActCx);

impl InputCx<'_> {
    /// The modifiers held.
    pub fn modifiers(&self) -> Modifiers {
        self.0.held.modifiers
    }
}

impl DrawCx<'_> {
    /// Draws `rect` filled with `color`, its corners rounded by `radius`.
    pub fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        let mut filled = BoxPrimitive::new(rect, color);
        filled.radii = [radius; 4];
        // The color of a border of no width shows nowhere, but counts where two drawings are compared.
        filled.border = color;
        self.push(Primitive::Box(filled));
    }

    /// Draws `layout` with its top left corner at `origin`.
    pub fn text(&mut self, origin: [f32; 2], layout: Arc<TextLayout>, color: Color) {
        self.push(Primitive::Text(TextPrimitive {
            origin,
            layout,
            color,
        }));
    }

    /// Draws `glyph` of its look's font of icons, `size` pixels tall, in the middle of `rect`; gives whether
    /// it did: not where the look names no such font, or `glyph` is empty.
    pub fn icon(&mut self, glyph: &str, rect: Rect, size: f32, color: Color) -> bool {
        let font = self.icons().font.clone();
        if font.is_empty() || glyph.is_empty() {
            return false;
        }
        let style = TextStyle {
            fonts: vec![font],
            size: size / self.scale(),
            ..TextStyle::default()
        };
        let scale = self.scale();
        let core = &mut self.0;
        let glyph = StyledText::new(glyph, &style);
        let layout = (core.texts).get(core.fonts, glyph, scale, TextBounds::default());
        let drawn = layout.drawn_box();
        let origin = [
            rect.x + (rect.width - drawn.width) / 2.0 - drawn.x,
            rect.y + (rect.height - layout.height()) / 2.0,
        ];
        self.text(origin, layout, color);
        true
    }

    /// Draws `primitive`.
    pub fn push(&mut self, primitive: Primitive) {
        self.0.held.drawn.push((primitive, self.0.held.clip));
    }

    /// Draws its part `part` in `rect`: its box, painted as `rest` where no rule of a style sheet says otherwise,
    /// then what `draw` draws, in which the context reads the text, the control and the icons of the part. A
    /// rule sets each field of the paint in place of the one of `rest`. The colors of a part that a rule names
    /// then go from one to another over its transition, its widget's where no rule gives it one; another shows
    /// `rest` at once, as does each what its widget's own transition changes of it.
    ///
    /// # Panics
    ///
    /// If its kind has no such part ([`KindSpec::parts`](super::KindSpec::parts)).
    #[track_caller]
    pub fn part(&mut self, part: &str, rect: Rect, rest: PaintStyle, draw: impl FnOnce(&mut Self)) {
        let facts = self.noted(bit::PARTS);
        let part = facts.kind.part(part).name;
        let laid = facts
            .parts
            .as_ref()
            .is_some_and(|parts| parts.tree.is_some());
        let style = self.part_style(part, &rest);
        let paint = style.as_ref().map_or(rest, |style| style.paint);
        let opacity = paint.opacity.clamp(0.0, 1.0);
        // Apart where a look's pieces lie between, the place kept of one drawn within another.
        let place = self.0.held.groups.len();
        let outer = laid.then(|| {
            self.0.held.groups.push(Group::default());
            std::mem::take(&mut self.0.held.drawn)
        });
        self.push_box(&paint, rect, opacity);
        let boxes = self.0.held.drawn.len();
        let styles = self.0.held.reads.facts.parts.as_ref();
        let fontless = styles.and_then(|styles| styles.fontless(part));
        self.in_style(style.map(|style| (style, fontless)), draw);
        if opacity < 1.0 {
            let fade = |drawn: &mut [(Primitive, Option<Rect>)]| {
                for (primitive, _) in drawn {
                    *primitive = primitive.clone().faded(opacity);
                }
            };
            fade(&mut self.0.held.drawn[boxes..]);
            // The parts drawn within this one, which stand apart.
            for group in self.0.held.groups.iter_mut().skip(place + 1) {
                group.opacity *= opacity;
                fade(&mut group.boxes);
                fade(&mut group.content);
            }
        }
        if let Some(outer) = outer {
            let content = self.0.held.drawn.split_off(boxes);
            self.0.held.groups[place] = Group {
                name: part,
                rect,
                clip: self.0.held.clip,
                opacity,
                boxes: std::mem::replace(&mut self.0.held.drawn, outer),
                content,
            };
        }
    }

    /// Draws what `paint` draws of a box at `rect`, seen through `opacity`.
    pub(super) fn push_box(&mut self, paint: &PaintStyle, rect: Rect, opacity: f32) {
        let direction = if self.right_to_left() {
            LayoutDirection::RightToLeft
        } else {
            LayoutDirection::LeftToRight
        };
        let scale = self.scale();
        crate::paint::box_primitives(paint, rect, scale, direction, |drawn| {
            self.push(drawn.faded(opacity));
        });
    }

    /// The style that the part or the piece `name` shows now, painted as `rest` where no rule says otherwise;
    /// none where no rule nor piece of a look reaches the widgets of its kind.
    pub(super) fn part_style(
        &mut self,
        name: &'static str,
        rest: &PaintStyle,
    ) -> Option<Arc<Style>> {
        let styles = self.0.held.reads.facts.parts.clone()?;
        let moment = self.0.held.moment;
        let begin = |from: &Style, to: &Arc<Style>| Motion::begin(from, to, moment?);
        let painted = (rest, self.0.held.reads.widgets_style());
        Some(self.0.held.parts.show(name, &styles, painted, begin))
    }

    /// Runs `draw`, what it draws cut to `rect`.
    pub fn clipped(&mut self, rect: Rect, draw: impl FnOnce(&mut Self)) {
        let before = self.0.held.clip;
        self.0.held.clip = Some(crate::layout::intersect(before, rect));
        draw(self);
        self.0.held.clip = before;
    }
}

/// What a behaviour means, as it says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Meant {
    pub(crate) role: Option<Role>,
    pub(crate) name: String,
    pub(crate) value: Option<String>,
    pub(crate) number: Option<f64>,
    pub(crate) range: Option<ValueRange>,
}

/// What [`Behaviour::meaning`](super::Behaviour::meaning) reaches: neither its box nor what it draws.
#[derive(Debug)]
pub struct MeaningCx<'a> {
    pub(crate) reads: &'a mut Reads,
    pub(crate) meant: &'a mut Meant,
}

impl sealed::Context for MeaningCx<'_> {
    fn reads_mut(&mut self) -> &mut Reads {
        self.reads
    }
}

impl World for MeaningCx<'_> {}

impl MeaningCx<'_> {
    /// What it is. One that says nothing is left out of what the interface means, as a box that only lays
    /// others out.
    pub fn role(&mut self, role: Role) {
        self.meant.role = Some(role);
    }

    /// Its name, where the program gives none ([`Element::named`](crate::tree::Element::named)).
    pub fn name(&mut self, name: &Text) {
        self.meant.name = name.written(&self.reads.facts.locale).into_owned();
    }

    /// Its value, as a person reads it. One that is a [number](Self::number) needs it only where a person reads
    /// more than that number, `-3 dB`.
    pub fn value(&mut self, value: &Text) {
        self.meant.value = Some(value.written(&self.reads.facts.locale).into_owned());
    }

    /// Its value as a number. A person reads it as the application's locale writes it, where no
    /// [`value`](Self::value) says it otherwise.
    pub fn number(&mut self, value: f64) {
        let locale = &self.reads.facts.locale;
        (self.meant.value).get_or_insert_with(|| locale.number(value));
        self.meant.number = Some(value);
    }

    /// The bounds and the step of its [number](Self::number), where it has any.
    pub fn range(&mut self, range: ValueRange) {
        self.meant.range = Some(range);
    }
}
