//! What a widget written by anyone implements to measure, draw and take input for one element: the public
//! trait [`Behaviour`], and what its calls are given.
//!
//! The value that the program gives is the widget's *description*, given again at each build; the tree
//! keeps its *state* beside it. Each call reaches the world through its context alone, which writes down
//! what it read: the look, the scale, the element's states, its box, and the [signals](crate::signals) that
//! the call reads by their own `get`. A call that measures, draws or says what the element means is made
//! again once something that it read changed, and no other is: nobody declares anything.
//!
//! What a call asks of its context, to tell the program a value, to be checked, is done once the call has
//! ended, in order.
//!
//! ```
//! use uwui::action::FieldValue;
//! use uwui::behaviour::{
//!     Act, ActCx, Behaviour, Boxed, DrawCx, KindSpec, Lent, MeaningCx, Measured, MeasureCx, MountCx,
//!     Refused, Room, StyleLeaf, World,
//! };
//! use uwui::message;
//! use uwui::theme::{ACCENT, BUTTON_FACE};
//! use uwui::tree::{Element, Role};
//!
//! /// A lamp that a press turns on or off.
//! #[derive(Clone, Debug, PartialEq)]
//! struct Lamp;
//!
//! static LAMP: KindSpec = KindSpec::new("lights.lamp").press().reads(&[
//!     StyleLeaf::new("control.size"),
//!     StyleLeaf::color("control.track", BUTTON_FACE),
//!     StyleLeaf::color("control.fill", ACCENT),
//! ]);
//!
//! impl Behaviour for Lamp {
//!     type State = ();
//!     const KIND: &'static KindSpec = &LAMP;
//!
//!     fn mount(&self, _: &mut MountCx<'_>) {}
//!
//!     fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
//!         let size = cx.control().size * cx.scale();
//!         Measured::new([size, size])
//!     }
//!
//!     fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
//!         let (content, control) = (cx.content(), cx.control());
//!         let color = if cx.checked() { control.fill } else { control.track };
//!         cx.fill(content, content.width / 2.0, color);
//!     }
//!
//!     fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
//!         cx.role(Role::ToggleButton);
//!         cx.name(&message!("lamp", "Lamp"));
//!     }
//!
//!     fn act(
//!         &self,
//!         _: &mut Lent<'_, ()>,
//!         act: &Act<'_>,
//!         cx: &mut ActCx<'_>,
//!     ) -> Result<(), Refused> {
//!         if *act != Act::Press {
//!             return Err(Refused::Unknown);
//!         }
//!         let lit = !cx.checked();
//!         cx.set_checked(lit);
//!         cx.changed(FieldValue::Checked(lit));
//!         cx.committed(FieldValue::Checked(lit));
//!         Ok(())
//!     }
//! }
//!
//! let lamp = Element::behaviour(Lamp, |values| values);
//! # let _ = lamp;
//! ```

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::panic::Location;

use crate::color::Color;
use crate::input::KeyEvent;
use crate::theme::{Erased, ErasedFallback, Token};

mod context;
mod erased;
mod part;
mod pieces;
mod properties;
mod reads;
#[cfg(feature = "test-input")]
pub mod trial;
#[cfg(not(feature = "test-input"))]
mod trial;

pub use crate::tree::Values;
pub use context::{
    ActCx, Boxed, DrawCx, GivenCx, InputCx, LaidCx, LayOut, MeaningCx, MeasureCx, MountCx, World,
};
pub(crate) use context::{Ask, Core, Drawn, Held, Meant};
pub use erased::AnyBehaviour;
pub(crate) use erased::StateBox;
pub use part::PartSpec;
pub(crate) use part::{PartStyle, PartStyles, PartsShown};
pub(crate) use pieces::{Group, own_piece_takes};
pub use pieces::{Parts, Piece};
pub(crate) use properties::MOST_PROPERTIES;
pub use properties::{Properties, Property, PropertyReader, PropertySpec};
pub(crate) use reads::{Facts, Reads, with_bit};

/// A widget's code for one element. The value is its description, which the program gives at each build;
/// the state is what the tree keeps for it.
///
/// [`measure`](Self::measure), [`draw`](Self::draw) and [`meaning`](Self::meaning) only read: they are made
/// as often as the interface likes, and give the same for the same things read. The others may write the
/// state and signals.
pub trait Behaviour: Clone + PartialEq + fmt::Debug + 'static {
    /// What the tree keeps between two calls: a value that the person changed, a drag. Whether it is checked is
    /// the element's own ([`World::checked`]).
    type State: 'static;

    /// Its kind: its name, what it takes, and what it reads of a style.
    const KIND: &'static KindSpec;

    /// The first state, made from the description.
    fn mount(&self, cx: &mut MountCx<'_>) -> Self::State;

    /// The program gave the description, at each build, whether it changed or not: the state says whether
    /// a value that it gives again replaces what the person changed since. It is written only where it differs:
    /// each write is the act of who had the description given, an agent sometimes.
    ///
    /// Without it, the state stays what the first description made. A test tells of a widget that shows
    /// something else of its first description than of its last ([`Ui::check_behaviours`](crate::tree::Ui::check_behaviours));
    /// one that means to, a first value alone, writes it empty.
    fn given(&self, state: &mut Lent<'_, Self::State>, cx: &mut GivenCx<'_>) {
        let _ = state;
        cx.0.held.kept_nothing = true;
    }

    /// The size of its content in `room`, without its padding.
    fn measure(&self, state: &Self::State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let _ = (state, room, cx);
        Measured::default()
    }

    /// Its box is known, or what this call read changed. It is made before the next event, action or
    /// drawing, which find the state settled.
    fn laid_out(&self, state: &mut Lent<'_, Self::State>, cx: &mut LaidCx<'_>) {
        let _ = (state, cx);
    }

    /// What it draws, over the box that the tree draws from its style, from (0, 0) at that box's top left
    /// corner, in pixels of the screen.
    fn draw(&self, state: &Self::State, cx: &mut DrawCx<'_>);

    /// What it means to whoever does not see it. The program may give the element another name or another
    /// role.
    fn meaning(&self, state: &Self::State, cx: &mut MeaningCx<'_>);

    /// What a person's input does.
    fn input(
        &self,
        state: &mut Lent<'_, Self::State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let _ = (state, event, cx);
        Handled::No
    }

    /// Something asked of it, by the person, the program or an agent: the tree checked that whoever asks
    /// may.
    ///
    /// # Errors
    ///
    /// [`Refused`], when it does not do it, and then leaves the state alone.
    fn act(
        &self,
        state: &mut Lent<'_, Self::State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let _ = (state, act, cx);
        Err(Refused::Unknown)
    }

    /// It leaves the tree, whatever it holds, a press or the focus, ending with it: what somebody changed and
    /// the program was not told is told a last time, as theirs.
    fn unmount(&self, state: &mut Lent<'_, Self::State>, cx: &mut ActCx<'_>) {
        let _ = (state, cx);
    }
}

/// What a kind of behaviour is: its name, what it takes, and what it reads of a style. Written once for each,
/// in a `static` that [`Behaviour::KIND`] names.
#[derive(Clone, Copy)]
pub struct KindSpec {
    pub(crate) name: &'static str,
    pub(crate) focus: bool,
    pub(crate) press: bool,
    pub(crate) sets_value: bool,
    pub(crate) leaves: &'static [StyleLeaf],
    pub(crate) properties: &'static [PropertySpec],
    pub(crate) states: &'static [&'static str],
    pub(crate) parts: &'static [PartSpec],
    pub(crate) slots: &'static [&'static str],
    /// Where it is written, by which two of one name are told apart.
    pub(crate) made: &'static Location<'static>,
}

impl KindSpec {
    /// The kind `name`, which style sheets select it by once it is declared
    /// ([`Ui::declare_kinds`](crate::tree::Ui::declare_kinds)): it takes neither the pointer nor the focus,
    /// and reads nothing of a style but its layout, its paint and its transition.
    ///
    /// The name is its crate's prefix, a point and its own, `mixer.knob`, each a letter, then letters,
    /// digits, `_` or `-`. Only the kinds that uwui moved out of its core keep theirs without a prefix, so
    /// that the sheets written before still reach them: a program that takes such a name cannot declare theirs.
    ///
    /// # Panics
    ///
    /// Which stops the build of a kind written in a `static` or a `const`: for another name.
    #[track_caller]
    pub const fn new(name: &'static str) -> Self {
        assert!(
            is_kinds_name(name),
            "a kind is named by its crate's prefix and its own name, `mixer.knob`"
        );
        Self {
            name,
            focus: false,
            press: false,
            sets_value: false,
            leaves: &[],
            properties: &[],
            states: &[],
            parts: &[],
            slots: &[],
            made: Location::caller(),
        }
    }

    /// Its name.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// It takes the pointer and the focus.
    #[must_use]
    pub const fn focus(mut self) -> Self {
        self.focus = true;
        self
    }

    /// It is pressed, as a button is, by the pointer, by Enter and Space while it holds the focus, by an
    /// agent and by a screen reader, each press an [`Act::Press`]; it takes the pointer and the focus.
    #[must_use]
    pub const fn press(mut self) -> Self {
        self.focus = true;
        self.press = true;
        self
    }

    /// It takes a value from an agent or a screen reader, as [`Act::SetValue`]; it takes the pointer and the
    /// focus.
    #[must_use]
    pub const fn sets_value(mut self) -> Self {
        self.focus = true;
        self.sets_value = true;
        self
    }

    /// What it reads of a style beyond its layout, its paint and its transition: a rule that names the kind
    /// and sets anything else is refused, at its line.
    ///
    /// # Panics
    ///
    /// Which stops the build of a kind written in a `static` or a `const`: if a leaf is given twice.
    #[must_use]
    pub const fn reads(mut self, leaves: &'static [StyleLeaf]) -> Self {
        let mut at = 0;
        while at < leaves.len() {
            let mut other = at + 1;
            while other < leaves.len() {
                assert!(
                    !same(leaves[at].path, leaves[other].path),
                    "a leaf that a kind reads is given twice"
                );
                other += 1;
            }
            at += 1;
        }
        self.leaves = leaves;
        self
    }

    /// It has properties of its own, those of the struct `P`: a sheet sets them under the word `own`, and its
    /// widget reads them by [`World::own`].
    ///
    /// # Panics
    ///
    /// Which stops the build of a kind written in a `static` or a `const`: if `P` has more than 64.
    #[must_use]
    pub const fn own<P: Properties>(mut self) -> Self {
        assert!(
            P::LIST.len() <= MOST_PROPERTIES,
            "a kind has 64 properties of its own at most"
        );
        self.properties = P::LIST;
        self
    }

    /// It has states of its own, beside those that every element may be in: a meter that is `loud`, a field that
    /// is `refused`. Its widget says when each holds (`set_state`, of the contexts that may), and a rule that
    /// names the kind selects by them, `states loud`.
    ///
    /// # Panics
    ///
    /// Which stops the build of a kind written in a `static` or a `const`: for more than 32 states, one given
    /// twice, or a name that is not a lowercase letter, then lowercase letters, digits or `_`.
    #[must_use]
    pub const fn states(mut self, states: &'static [&'static str]) -> Self {
        assert!(
            states.len() <= u32::BITS as usize,
            "a kind has 32 states of its own at most"
        );
        let mut at = 0;
        while at < states.len() {
            assert!(
                is_states_name(states[at]),
                "a state of a kind's own is named in lowercase letters, digits and `_`, a letter first"
            );
            let mut other = at + 1;
            while other < states.len() {
                assert!(
                    !same(states[at], states[other]),
                    "a state of a kind's own is given twice"
                );
                other += 1;
            }
            at += 1;
        }
        self.states = states;
        self
    }

    /// The named pieces that draw it, which a style sheet reaches one by one, and which a look may take the
    /// place of ([`Parts`]).
    ///
    /// # Panics
    ///
    /// Which stops the build of a kind written in a `static` or a `const`: if a part is given twice, or has the
    /// name of a slot.
    #[must_use]
    pub const fn parts(mut self, parts: &'static [PartSpec]) -> Self {
        let mut at = 0;
        while at < parts.len() {
            assert!(
                !is_among(parts[at].name, self.slots),
                "a part has the name of a slot"
            );
            let mut other = at + 1;
            while other < parts.len() {
                assert!(
                    !same(parts[at].name, parts[other].name),
                    "a part is given twice"
                );
                other += 1;
            }
            at += 1;
        }
        self.parts = parts;
        self
    }

    /// The places where the program puts content of its own: a button's icon and its label. A slot takes one
    /// element, the child of the widget that has its name for key, `children.add("icon", …)`, laid out among the
    /// others by the style of the widget, and drawn over what draws it. Its widget reads where it lies
    /// ([`Boxed::slot`]); a child of any other key is laid out too, and [told](crate::tree::Ui::problems).
    ///
    /// # Panics
    ///
    /// Which stops the build of a kind written in a `static` or a `const`: if a slot is given twice, has the name
    /// of a part, or one that is not a lowercase letter, then lowercase letters, digits or `_`.
    #[must_use]
    pub const fn slots(mut self, slots: &'static [&'static str]) -> Self {
        let mut at = 0;
        while at < slots.len() {
            assert!(
                is_states_name(slots[at]),
                "a slot is named in lowercase letters, digits and `_`, a letter first"
            );
            assert!(!self.has_part(slots[at]), "a slot has the name of a part");
            let mut other = at + 1;
            while other < slots.len() {
                assert!(!same(slots[at], slots[other]), "a slot is given twice");
                other += 1;
            }
            at += 1;
        }
        self.slots = slots;
        self
    }

    /// Whether it has a part `name`.
    pub(crate) const fn has_part(&self, name: &str) -> bool {
        let mut at = 0;
        while at < self.parts.len() {
            if same(self.parts[at].name, name) {
                return true;
            }
            at += 1;
        }
        false
    }

    /// Whether it has a slot `name`.
    pub(crate) const fn has_slot(&self, name: &str) -> bool {
        is_among(name, self.slots)
    }

    /// Its part `name`.
    #[track_caller]
    pub(crate) fn part(&self, name: &str) -> &'static PartSpec {
        let part = self.parts.iter().find(|part| part.name == name);
        part.unwrap_or_else(|| {
            panic!(
                "`{}` has no part `{name}`: `KindSpec::parts` gives its own",
                self.name
            )
        })
    }

    /// The bit of its own state `name`.
    #[track_caller]
    pub(crate) fn state_bit(&self, name: &str) -> u32 {
        let place = self.states.iter().position(|state| *state == name);
        let Some(place) = place else {
            panic!(
                "`{}` has no state `{name}`: `KindSpec::states` gives its own",
                self.name
            );
        };
        1 << place
    }

    /// Whether `other` is this kind: the same name, written at the same place, and all else the same, by which
    /// two made of one `const` differ.
    pub(crate) fn is(&self, other: &Self) -> bool {
        let takes = |kind: &Self| (kind.focus, kind.press, kind.sets_value);
        let own = |kind: &Self| kind.properties.first().map(|first| first.of);
        let leaf = |leaf: &StyleLeaf| (leaf.path, leaf.color.map(|token| token.name()));
        std::ptr::eq(self, other)
            || (self.name == other.name && self.made == other.made)
                && takes(self) == takes(other)
                && own(self) == own(other)
                && self.states == other.states
                && self.slots == other.slots
                && self.parts.len() == other.parts.len()
                && self
                    .parts
                    .iter()
                    .zip(other.parts)
                    .all(|(part, other)| part.is(other))
                && (self.leaves.iter().map(leaf)).eq(other.leaves.iter().map(leaf))
    }

    /// The tokens that it names, for its parts of the style and its own properties, with where it is written.
    pub(crate) fn tokens(
        &'static self,
    ) -> impl Iterator<Item = (Erased, &'static Location<'static>)> {
        let colors = self
            .leaves
            .iter()
            .filter_map(|leaf| Some(leaf.color?.erased()));
        let own =
            self.properties
                .iter()
                .filter_map(|property| match property.token.erase().fallback {
                    ErasedFallback::Token(token) => Some(token.erase()),
                    _ => None,
                });
        colors.chain(own).map(|token| (token, self.made))
    }
}

/// The kinds of `uwui-components`, whose names had no prefix in the core.
const MOVED: &[&str] = &["CheckBox"];

/// Whether a kind may be declared under `name`: none of the core's.
pub(crate) const fn is_kinds_name(name: &str) -> bool {
    if is_among(name, MOVED) {
        return true;
    }
    let bytes = name.as_bytes();
    let (mut at, mut points, mut starts) = (0, 0, true);
    while at < bytes.len() {
        let byte = bytes[at];
        if starts {
            if !byte.is_ascii_alphabetic() {
                return false;
            }
            starts = false;
        } else if byte == b'.' {
            points += 1;
            starts = true;
        } else if !(byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
            return false;
        }
        at += 1;
    }
    points == 1 && !starts
}

/// Whether a kind may give a state of its own, or a part, the name `name`: none begins as a state of every
/// kind does, with a capital.
pub(crate) const fn is_states_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        let after = at > 0 && (byte.is_ascii_digit() || byte == b'_');
        if !(byte.is_ascii_lowercase() || after) {
            return false;
        }
        at += 1;
    }
    at > 0
}

/// Why an interface refuses the kinds of a crate ([`Ui::declare_kinds`](crate::tree::Ui::declare_kinds)).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum KindError {
    /// Two kinds have one name: a sheet could not tell which it selects.
    #[error(
        "{second}: the kind `{name}` is declared already, by the one at {first}\n  fix: give each its \
         crate's prefix, or declare one of the two"
    )]
    DeclaredTwice {
        /// The name of both.
        name: &'static str,
        /// Where the one declared before is written.
        first: &'static Location<'static>,
        /// Where the one refused is written.
        second: &'static Location<'static>,
    },
}

impl fmt::Debug for KindSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// A part of a style that a kind of behaviour reads ([`KindSpec::reads`]), named by its path in a style
/// sheet: `control.size`, `icons.tick`, or `text`, for the whole style of its text and its color.
#[derive(Clone, Copy, Debug)]
pub struct StyleLeaf {
    pub(crate) path: &'static str,
    /// The token whose value it takes where nothing sets it, for a color.
    pub(crate) color: Option<Token<Color>>,
}

impl StyleLeaf {
    /// The leaves that hold a color.
    pub(crate) const COLORS: &'static [&'static str] = &[
        "text",
        "text.selection",
        "control.track",
        "control.fill",
        "control.mark",
    ];

    /// The others.
    pub(crate) const OTHERS: &'static [&'static str] = &[
        "control.size",
        "control.radius",
        "icons.font",
        "icons.tick",
        "icons.down",
        "icons.right",
        "icons.left",
        "icons.search",
        "icons.clear",
        "icons.minimize",
        "icons.maximize",
        "icons.restore",
        "icons.close",
    ];

    /// The leaf `path`, which holds no color.
    ///
    /// # Panics
    ///
    /// Which stops the build of a leaf written in a `static` or a `const`: if a style has no such leaf, or if
    /// it holds a color.
    pub const fn new(path: &'static str) -> Self {
        assert!(
            is_among(path, Self::OTHERS),
            "no such leaf of a style, or one of a color, which `StyleLeaf::color` names"
        );
        Self { path, color: None }
    }

    /// The leaf `path`, a color, which takes the value of `token` where nothing sets it.
    ///
    /// # Panics
    ///
    /// Which stops the build of a leaf written in a `static` or a `const`: if a style has no such color.
    pub const fn color(path: &'static str, token: Token<Color>) -> Self {
        assert!(
            is_among(path, Self::COLORS),
            "no such color of a style: `text`, `text.selection`, `control.track`, `control.fill` or \
             `control.mark`"
        );
        Self {
            path,
            color: Some(token),
        }
    }
}

const fn is_among(path: &str, paths: &[&str]) -> bool {
    let mut at = 0;
    while at < paths.len() {
        if same(path, paths[at]) {
            return true;
        }
        at += 1;
    }
    false
}

/// Whether two texts are the same, which `==` does not say in a `const`.
const fn same(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    if one.len() != other.len() {
        return false;
    }
    let mut at = 0;
    while at < one.len() {
        if one[at] != other[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// A state lent to a call that may change it: a write through it counts as a change, and a call that only
/// reads it as none.
#[derive(Debug)]
pub struct Lent<'a, S> {
    state: &'a mut S,
    written: &'a mut bool,
}

impl<'a, S> Lent<'a, S> {
    pub(crate) fn new(state: &'a mut S, written: &'a mut bool) -> Self {
        Self { state, written }
    }
}

impl<S> Deref for Lent<'_, S> {
    type Target = S;

    fn deref(&self) -> &S {
        self.state
    }
}

impl<S> DerefMut for Lent<'_, S> {
    fn deref_mut(&mut self) -> &mut S {
        *self.written = true;
        self.state
    }
}

/// The room that a measure is asked in, in pixels of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(
    clippy::exhaustive_enums,
    reason = "a width is given, or left to the content at one of its two ends"
)]
pub enum Room {
    /// This wide at most.
    Width(f32),
    /// As narrow as it can be.
    Least,
    /// As wide as it likes.
    Most,
}

/// What a behaviour's content takes, in pixels of the screen. Only its [constructor](Self::new) makes one, so that
/// another may say one day that the content is not ready yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measured {
    /// Its width and height.
    pub(crate) size: [f32; 2],
}

impl Measured {
    /// A content of this width and height.
    pub const fn new(size: [f32; 2]) -> Self {
        Self { size }
    }
}

/// Whether a behaviour took an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::exhaustive_enums, reason = "it did, or it did not")]
pub enum Handled {
    /// It did: nobody else gets it.
    Yes,
    /// It goes on to what comes after: a key, to the program's shortcuts, then to what moves the focus.
    No,
}

/// Why a behaviour did not do what it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// It does no such thing.
    Unknown,
    /// It cannot hold the value given.
    Value,
}

/// What a person's input does to a behaviour, its places in the element's own box, in pixels of the screen.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Event<'a> {
    /// A key went down while the element holds the focus that takes the keys, repeated or not.
    Key(&'a KeyEvent),
    /// The pointer's first button went down on it: the pointer is its own until [`Event::Released`] or
    /// [`Event::PressLost`].
    #[non_exhaustive]
    Pressed {
        /// Where.
        at: [f32; 2],
    },
    /// The pointer that it holds moved.
    #[non_exhaustive]
    Dragged {
        /// Where to, in its box as it was last laid out, which may move under the pointer.
        at: [f32; 2],
        /// How far from where it was pressed, on the surface, whatever its box did since.
        moved: [f32; 2],
    },
    /// The pointer that it held was let go; an [`Act::Press`] follows, over a kind that is pressed.
    #[non_exhaustive]
    Released {
        /// Where.
        at: [f32; 2],
        /// Whether over it.
        over: bool,
    },
    /// The pointer that it held was taken from it, by a drag, a touch given up, a modal root that opens over
    /// it, its root gone to another window, the element disabled or hidden: nothing was let go, and no
    /// [`Act::Press`] follows. What it tells then is the act of who wrote what its state held, whoever
    /// took the pointer: a value committed goes unheard where they may not act there now, one that changed is
    /// always told. An element that leaves the tree is told [`Behaviour::unmount`] alone.
    PressLost,
    /// The focus left it. What it tells then is told as by [`Event::PressLost`]. An element that leaves the tree is told [`Behaviour::unmount`] alone.
    FocusLost,
}

/// Something asked of a behaviour.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Act<'a> {
    /// A press, of a kind that is pressed ([`KindSpec::press`]). Where it is refused, the program reads the
    /// press, as a button's.
    Press,
    /// It takes this value, as from a person who gave it and committed, of a kind that takes one
    /// ([`KindSpec::sets_value`]). A widget that holds a number reads it by the application's locale
    /// ([`World::locale`], [`Locale::read_number`](crate::text::Locale::read_number)): a person gives it as it is
    /// shown, a program with a point.
    SetValue(&'a str),
}
