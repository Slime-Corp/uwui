//! What a widget written by anyone implements to measure, draw and take input for one element:
//! E1's contract (`docs/element-contract.md`, part 1), tried on a prototype.
//!
//! A [`Behaviour`] is what the program describes; the tree keeps its state. Each of its calls
//! reaches the world only through its context, which writes down what it read: a call is made again
//! once something that it read changed, and no other is. Nobody declares anything.
//!
//! More is asked by traits apart, which [`Behaviour::KIND`] names: [`Text`], for an input method's
//! questions at any time, and [`Rows`], for children built only while they show.

use std::any::Any;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::ops::{Deref, DerefMut, Range};
use std::rc::Rc;
use std::sync::Arc;

use slime_color::LinearColor;
use slime_input::{CursorShape, KeyEvent, Modifiers, ScrollDelta};

use sealed::Context as _;

use crate::Rect;
use crate::action::{ActionKind, FieldValue, Origin};
use crate::display::{BoxPrimitive, Primitive, TextPrimitive};
use crate::host::TextUnit;
use crate::shortcuts::Platform;
use crate::signals::{self, Read as Source};
use crate::style::{ControlStyle, Icons, PaintStyle, Style, TextLook};
use crate::text::{Fonts, InLine, TextBounds, TextCache, TextLayout, TextStyle};
use crate::theme::{Token, TokenKind, Tokens};
use crate::time::Instant;
use crate::tree::{ElementId, ElementState, Key, Role, ValueRange};

/// A widget's code for one element. The value is its description, which the program gives at each
/// build; the state is what the tree keeps for it.
pub trait Behaviour: Clone + PartialEq + fmt::Debug + 'static {
    /// What the tree keeps between two calls: a caret, a drag.
    type State: 'static;

    /// Its name, what it takes, its actions, and which of the traits below it has.
    const KIND: &'static KindSpec;

    /// The first state, made from the description.
    fn mount(&self, cx: &mut MountCx<'_>) -> Self::State;

    /// The program gave the description, at each build, whether it changed or not: a value that it
    /// gives again after the person changed it says no.
    fn given(&self, state: &mut Lent<'_, Self::State>, cx: &mut GivenCx<'_>) {
        let _ = (state, cx);
    }

    /// The size of its content in `room`, without its padding.
    fn measure(&self, state: &Self::State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let _ = (state, room, cx);
        Measured::default()
    }

    /// Its box is known, or what this call read changed: a field scrolls to show its caret. It is
    /// made before the next event, edit, action, question or drawing: they find the state settled.
    fn laid_out(&self, state: &mut Lent<'_, Self::State>, cx: &mut LaidCx<'_>) {
        let _ = (state, cx);
    }

    /// What it draws, from (0, 0) at its box's top left corner, in pixels of the screen.
    fn draw(&self, state: &Self::State, cx: &mut DrawCx<'_>);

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

    /// The pointer's shape at `at`, in its box.
    fn cursor(&self, state: &Self::State, at: [f32; 2], cx: &mut MeaningCx<'_>) -> CursorShape {
        let _ = (state, at, cx);
        CursorShape::Default
    }

    /// What it means to whoever does not see it; never what was drawn.
    fn meaning(&self, state: &Self::State, cx: &mut MeaningCx<'_>);

    /// One of its actions, which the tree checked: that its kind declares it, that who asks may.
    ///
    /// # Errors
    ///
    /// [`Refused`], when it cannot: a value that it does not read.
    fn act(
        &self,
        state: &mut Lent<'_, Self::State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let _ = (state, act, cx);
        Err(Refused::Unknown)
    }

    /// It leaves the tree: what the person typed and did not commit is told a last time.
    fn unmount(&self, state: &mut Lent<'_, Self::State>, cx: &mut ActCx<'_>) {
        let _ = (state, cx);
    }
}

/// What a behaviour that holds a text answers at any time, between two frames and in the middle of
/// a key: an input method's questions, a screen reader's, the clipboard's.
pub trait Text: Behaviour {
    /// Its text, its selection and what an input method composes.
    fn text<'a>(&self, state: &'a Self::State) -> TextView<'a>;

    /// Its text laid out as it draws it, and where.
    fn shown(&self, state: &Self::State, cx: &mut LaidCx<'_>) -> ShownText;

    /// Edits it; gives whether the text around what is composed changed.
    fn edit(
        &self,
        state: &mut Lent<'_, Self::State>,
        edit: &TextEdit<'_>,
        cx: &mut ActCx<'_>,
    ) -> bool;
}

/// What a behaviour whose children are built only while they show answers: a list, a timeline, a
/// graph of nodes. Lengths are logical pixels of its content.
pub trait Rows: Behaviour {
    /// The keys of the children to build for the part `view` of its content, in their order.
    fn wanted(&self, state: &Self::State, view: View, cx: &mut MeaningCx<'_>) -> Vec<Key>;

    /// Where the child `key` lies in its content, whose part in view is `room` large, in logical
    /// pixels; none for one that it does not know, which is not shown.
    fn place(
        &self,
        state: &Self::State,
        key: &Key,
        room: [f32; 2],
        cx: &mut MeaningCx<'_>,
    ) -> Option<Place>;

    /// The child `key`, whose place leaves a side to its content, is this large, in logical pixels:
    /// told once it is laid out, where that differs from what was told before. What the person looks
    /// at does not move for it: the tree moves the scroll by as much as the rows above changed.
    fn sized(&self, state: &mut Lent<'_, Self::State>, key: &Key, size: [f64; 2]) {
        let _ = (state, key, size);
    }

    /// Where the child `key` stands among all of them, built or not, for who does not see them, and
    /// whether it is among those chosen.
    fn stands(&self, state: &Self::State, key: &Key, cx: &mut MeaningCx<'_>) -> Stands {
        let _ = (state, key, cx);
        Stands::default()
    }

    /// The size of its whole content, which it scrolls through.
    fn extent(&self, state: &Self::State, room: [f32; 2], cx: &mut MeaningCx<'_>) -> [f64; 2];

    /// The entry `old` is `new` from now on, a task that a server numbered: whatever its state says
    /// of it follows.
    fn renamed(&self, state: &mut Lent<'_, Self::State>, old: &Key, new: &Key);

    /// The person is done with the row `key`, whose entry its program gave no more
    /// ([`GivenCx::held`]): it is there no longer.
    fn dropped(&self, state: &mut Lent<'_, Self::State>, key: &Key);
}

/// The part of a content of [`Rows`] that shows, in logical pixels: where it starts, as exact as a
/// content of any length asks, and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    /// Its top left corner.
    pub at: [f64; 2],
    /// Its width and height.
    pub size: [f32; 2],
}

/// Where a child of [`Rows`] lies, in logical pixels of its content, and how large it is: as told,
/// or as its own content where a side is left to it ([`Rows::sized`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// Its top left corner.
    pub at: [f64; 2],
    /// Its width and height; none for its content's.
    pub size: [Option<f32>; 2],
}

impl From<Rect> for Place {
    fn from(rect: Rect) -> Self {
        Self {
            at: [rect.x, rect.y].map(f64::from),
            size: [Some(rect.width), Some(rect.height)],
        }
    }
}

/// Where a child of [`Rows`] stands among the others ([`Rows::stands`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stands {
    /// Its place, from 1, and how many there are, for one that counts them.
    pub of: Option<(usize, usize)>,
    /// Whether it is chosen; none for rows that are not chosen among.
    pub chosen: Option<bool>,
}

/// `keys`, those equal told apart by their ranks ([`Key::Again`]), in their order, with a message
/// for each: what a behaviour of rows shows. An entry that a person is busy in, one of `held`
/// ([`GivenCx::held`]), keeps its rank, though its equals before it left.
pub fn distinct(keys: &[Key], held: &[Key]) -> Vec<Key> {
    let mut counts = HashMap::<&Key, u32>::with_capacity(keys.len());
    for key in keys {
        *counts.entry(key).or_default() += 1;
    }
    let mut given = HashMap::<&Key, usize>::new();
    let mut ranks = HashMap::<&Key, Vec<u32>>::new();
    keys.iter()
        .map(|key| {
            let count = counts[key];
            // Alone and held by nobody, as nearly all are: nothing to tell apart.
            if count == 1 && !held.iter().any(|held| held.entry() == key) {
                return key.at_rank(1);
            }
            let ranks = ranks.entry(key).or_insert_with(|| {
                let mut kept: Vec<u32> = held
                    .iter()
                    .filter(|held| held.entry() == key)
                    .map(Key::rank)
                    .take(count as usize)
                    .collect();
                let others: Vec<u32> = (1..).filter(|rank| !kept.contains(rank)).take(count as usize - kept.len()).collect();
                kept.extend(others);
                kept.sort_unstable();
                if count > 1 {
                    tracing::warn!(%key, count, "several rows have one key: each is shown under its rank");
                }
                kept
            });
            let at = given.entry(key).or_default();
            *at += 1;
            key.at_rank(ranks[*at - 1])
        })
        .collect()
}

/// What names a behaviour's kind.
#[derive(Clone, Copy)]
pub struct KindSpec {
    pub(crate) name: &'static str,
    pub(crate) focus: bool,
    pub(crate) press: bool,
    pub(crate) wheel: bool,
    pub(crate) keys: bool,
    pub(crate) acts: &'static [ActSpec],
    pub(crate) text: Option<&'static TextTable>,
    pub(crate) rows: Option<&'static RowsTable>,
    pub(crate) properties: Option<Tokens>,
    pub(crate) parts: &'static [&'static str],
}

impl fmt::Debug for KindSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// An action that a kind declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActSpec {
    /// Its name.
    pub name: &'static str,
    /// Whether an agent may ask it: the person's alone unless it says so.
    pub agents: bool,
}

impl ActSpec {
    /// The person's alone.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            agents: false,
        }
    }

    /// One that agents may ask too.
    pub const fn for_agents(name: &'static str) -> Self {
        Self { name, agents: true }
    }
}

impl KindSpec {
    /// The kind `name`, its crate's prefix first, `mixer.knob`: it takes neither the focus nor a
    /// press until it says so.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            focus: false,
            press: false,
            wheel: false,
            keys: false,
            acts: &[],
            text: None,
            rows: None,
            properties: None,
            parts: &[],
        }
    }

    /// Its own properties, each with the value that it takes where no rule sets it: a sheet sets
    /// them in a rule for its kind, `own sweep=200`, and it reads them by [`World::own`].
    #[must_use]
    pub const fn properties(mut self, properties: Tokens) -> Self {
        self.properties = Some(properties);
        self
    }

    /// The parts of its drawing ([`DrawCx::part`]): a rule that selects one, `part=face`, draws it
    /// in place of the kind's.
    #[must_use]
    pub const fn parts(mut self, parts: &'static [&'static str]) -> Self {
        self.parts = parts;
        self
    }

    /// It takes the pointer and the focus.
    #[must_use]
    pub const fn focus(mut self) -> Self {
        self.focus = true;
        self
    }

    /// A press on it is an action of its own, `Press`, as a button's.
    #[must_use]
    pub const fn press(mut self) -> Self {
        self.focus = true;
        self.press = true;
        self
    }

    /// The focus that a press gives it takes the keys, as a list's or a terminal's, where a button's
    /// leaves them to the program.
    #[must_use]
    pub const fn keys(mut self) -> Self {
        self.focus = true;
        self.keys = true;
        self
    }

    /// It takes the wheel turned over it.
    #[must_use]
    pub const fn wheel(mut self) -> Self {
        self.wheel = true;
        self
    }

    /// Its actions.
    #[must_use]
    pub const fn acts(mut self, acts: &'static [ActSpec]) -> Self {
        self.acts = acts;
        self
    }

    /// It holds a text.
    #[must_use]
    pub const fn text<B: Text>(mut self) -> Self {
        self.text = Some(const { &TextTable::of::<B>() });
        self
    }

    /// Its children are built only while they show.
    #[must_use]
    pub const fn rows<B: Rows>(mut self) -> Self {
        self.rows = Some(const { &RowsTable::of::<B>() });
        self
    }
}

/// A state lent to be changed: a write through it, and no other call, counts as a change.
#[derive(Debug)]
pub struct Lent<'a, S> {
    state: &'a mut S,
    written: &'a mut bool,
}

impl<'a, S> Lent<'a, S> {
    /// A part of the state, lent on to the behaviour that this one is made of.
    pub fn part<T>(&mut self, part: impl FnOnce(&mut S) -> &mut T) -> Lent<'_, T> {
        Lent {
            state: part(self.state),
            written: self.written,
        }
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

/// The room that a measure is asked in, in pixels of the screen: a width that is given, or as
/// little or as much as it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Room {
    /// This wide at most.
    Width(f32),
    /// As narrow as it can be.
    Least,
    /// As wide as it likes.
    Most,
}

/// A size, in pixels of the screen, and how far below its top its first line stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measured {
    /// Its width and height.
    pub size: [f32; 2],
    /// Its first baseline, for elements aligned on it.
    pub baseline: Option<f32>,
}

/// Whether a behaviour took an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    /// It did: nobody else gets it.
    Yes,
    /// It goes on to what comes after.
    No,
}

/// Why an action was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// Its kind declares no such action.
    Unknown,
    /// It cannot hold the value given.
    Value,
    /// It is the person's alone, or waits for the person.
    ThePersons,
    /// The person is typing in this window.
    PersonTyping,
    /// It takes no input now: disabled, hidden, below a modal root, or gone.
    Unavailable,
    /// It changed since who asks read it.
    Changed,
}

/// What a person's input does to a behaviour, places in its own box, in pixels of the screen.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Event<'a> {
    /// A key went down while it holds the focus.
    Key(&'a KeyEvent),
    /// The pointer's first button went down on it: the pointer is its own until it is let go.
    Pressed {
        /// Where.
        at: [f32; 2],
    },
    /// The pointer it holds moved.
    Dragged {
        /// Where to, in its box as it was last laid out, which may move under the pointer.
        at: [f32; 2],
        /// How far from where it was pressed, on the surface, whatever its box did since.
        moved: [f32; 2],
    },
    /// The pointer it held was let go.
    Released {
        /// Where.
        at: [f32; 2],
        /// Whether over it.
        over: bool,
    },
    /// The pointer it held was taken from it.
    PressLost,
    /// The wheel turned over it.
    Wheel(ScrollDelta),
    /// The focus left it.
    FocusLost,
    /// The time that it asked to be woken at has come.
    Woken,
}

/// An action asked of a behaviour.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Act<'a> {
    /// A press, of a kind that takes one ([`KindSpec::press`]), by whoever may: refused as unknown,
    /// it is the program's to read, as a button's.
    Press {
        /// Whether the pointer made it: a key or an agent goes on by the focus.
        pointer: bool,
    },
    /// What it holds and was not told is told.
    Commit,
    /// Escape, before it closes anything: the person gives up what they typed in a value. Refused as
    /// unknown where there is nothing to give up, or no value: Escape goes on.
    GiveUp,
    /// It takes this value, as a person who replaced what it held and committed.
    SetValue(&'a str),
    /// The one of this name that its kind declares.
    Named(&'a str),
}

/// What a behaviour's text holds.
#[derive(Clone, Debug, PartialEq)]
pub struct TextView<'a> {
    /// The text, with what an input method composes.
    pub text: Cow<'a, str>,
    /// The byte where the selection starts.
    pub anchor: usize,
    /// The byte of the caret.
    pub focus: usize,
    /// The bytes that an input method composes.
    pub composition: Option<Range<usize>>,
    /// Whether it is a secret: its mask alone is shown, read or copied.
    pub secret: bool,
    /// Whether it takes several lines.
    pub multiline: bool,
    /// Whether the person typed what is not committed.
    pub uncommitted: bool,
}

/// A behaviour's text as it draws it, in its own box.
#[derive(Clone, Debug)]
pub struct ShownText {
    /// The text laid out, a secret's its mask.
    pub layout: Arc<TextLayout>,
    /// Where the layout's top left corner lies.
    pub origin: [f32; 2],
    /// The box beside which an input method shows its window: the caret's, or its clause's.
    pub caret: Rect,
}

/// An edit asked by something else than the person's keys: the tree checked that it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum TextEdit<'a> {
    /// An input method composes this, its cursor there.
    Compose {
        /// What it composes: nothing, for a composition given up.
        text: &'a str,
        /// The clause that it converts, or its cursor; none hides the caret.
        cursor: Option<(usize, usize)>,
    },
    /// An input method gives this text in place of what it composed.
    Insert(&'a str),
    /// An input method edits around the caret, what it composes left in place.
    Around {
        /// How much goes before the caret, or the selection.
        before: usize,
        /// How much goes after.
        after: usize,
        /// Whether the selection goes too.
        selection: bool,
        /// What is written in place of what went after.
        write_after: &'a str,
        /// What both are counted in.
        unit: TextUnit,
    },
    /// What is composed is kept as typed: the caret is about to move, or the focus to leave.
    KeepComposed,
    /// This text, in place of the selection.
    Paste(&'a str),
    /// The selection goes.
    Erase,
    /// All of it is replaced with this, as typed, not committed.
    Replace(&'a str),
    /// These bytes are selected, the caret at the second.
    Select(usize, usize),
}

// What was read, and the world that a call reads it from.

/// Each thing that a call may read, a bit.
pub(crate) mod bit {
    pub(crate) const FOREIGN: u32 = 1 << 16;
    pub(crate) const TEXT_STYLE: u32 = 1;
    pub(crate) const TEXT_LOOK: u32 = 1 << 1;
    pub(crate) const CONTROL: u32 = 1 << 2;
    pub(crate) const ICONS: u32 = 1 << 3;
    pub(crate) const PAINT: u32 = 1 << 4;
    pub(crate) const SCALE: u32 = 1 << 5;
    pub(crate) const DIRECTION: u32 = 1 << 6;
    pub(crate) const FOCUSED: u32 = 1 << 7;
    pub(crate) const HOVERED: u32 = 1 << 8;
    pub(crate) const PRESSED: u32 = 1 << 9;
    pub(crate) const DISABLED: u32 = 1 << 10;
    pub(crate) const SIZE: u32 = 1 << 11;
    pub(crate) const VIEW: u32 = 1 << 12;
    pub(crate) const CLOCK: u32 = 1 << 13;
    pub(crate) const MOTION: u32 = 1 << 14;
    pub(crate) const SCROLL: u32 = 1 << 15;
}

/// What a behaviour's calls read of the world, as it is now.
#[derive(Clone, Debug)]
pub struct Facts {
    pub(crate) interface: u64,
    pub(crate) element: ElementId,
    /// Moves when the program gives another description.
    pub(crate) description: u64,
    /// Moves when a call writes the state.
    pub(crate) version: u64,
    pub(crate) style: Arc<Style>,
    pub(crate) scale: f32,
    pub(crate) right_to_left: bool,
    pub(crate) state: ElementState,
    pub(crate) size: [f32; 2],
    pub(crate) content: Rect,
    pub(crate) view: Rect,
    pub(crate) scroll: [f64; 2],
    pub(crate) now: Instant,
    pub(crate) reduced_motion: bool,
}

/// What a call read, against which the world is compared before it is made again.
#[derive(Clone, Debug)]
pub struct Reads {
    facts: Facts,
    mask: u32,
    signals: Vec<(signals::Id, u64)>,
}

impl Reads {
    pub(crate) fn new(facts: Facts) -> Self {
        Self {
            facts,
            mask: 0,
            signals: Vec::new(),
        }
    }

    /// The state changed by the call itself: what it read of it is what it left.
    pub(crate) fn wrote(&mut self, version: u64) {
        self.facts.version = version;
    }

    /// Whether everything that the call read is as it was.
    pub(crate) fn hold(&self, now: &Facts) -> bool {
        let then = &self.facts;
        let read = |bit: u32| self.mask & bit != 0;
        let styles_same = Arc::ptr_eq(&then.style, &now.style) || {
            let (a, b) = (&then.style, &now.style);
            !(read(bit::TEXT_STYLE) && a.text.style != b.text.style
                || read(bit::TEXT_LOOK) && a.text != b.text
                || read(bit::CONTROL) && a.control != b.control
                || read(bit::ICONS) && a.icons != b.icons
                || read(bit::FOREIGN) && a.foreign != b.foreign
                || read(bit::PAINT) && a.paint != b.paint)
        };
        then.description == now.description
            && then.version == now.version
            && styles_same
            && !(read(bit::SCALE) && then.scale != now.scale
                || read(bit::DIRECTION) && then.right_to_left != now.right_to_left
                || read(bit::FOCUSED) && then.state.focused != now.state.focused
                || read(bit::HOVERED) && then.state.hovered != now.state.hovered
                || read(bit::PRESSED) && then.state.pressed != now.state.pressed
                || read(bit::DISABLED) && then.state.shows_disabled() != now.state.shows_disabled()
                || read(bit::SIZE) && (then.size, then.content) != (now.size, now.content)
                || read(bit::VIEW) && then.view != now.view
                || read(bit::SCROLL) && then.scroll != now.scroll
                || read(bit::CLOCK) && then.now != now.now
                || read(bit::MOTION) && then.reduced_motion != now.reduced_motion)
            && self
                .signals
                .iter()
                .all(|&(id, version)| signals::watch::version(id) == Some(version))
    }
}

/// What a call asked, done once it has ended.
#[derive(Debug)]
pub(crate) enum Ask {
    Checked(bool),
    Tell(ActionKind),
    Focus,
    Commit,
    SetValue(String),
    Copy { cut: bool },
    Paste,
    WakeAt(Instant),
    Show(Place),
    ShowRow(Key),
}

/// What each context holds.
pub(crate) struct Core<'a> {
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) texts: &'a mut TextCache,
    pub(crate) reads: Reads,
    pub(crate) asks: Vec<Ask>,
    pub(crate) drawn: Vec<(Primitive, Option<Rect>)>,
    pub(crate) clip: Option<Rect>,
    pub(crate) modifiers: Modifiers,
    pub(crate) platform: Platform,
    pub(crate) origin: Origin,
    /// The rows that a person is busy in, for [`GivenCx::held`].
    pub(crate) held: Vec<Key>,
}

/// What every context reads of the world: a widget's own functions take any of them by this trait.
/// Each read is written down.
pub trait World: sealed::Context {
    /// The style of its text: fonts, size, weight, alignment.
    fn text_style(&mut self) -> &TextStyle {
        &self.noted(bit::TEXT_STYLE).style.text.style
    }

    /// Its text's style with its colors.
    fn text_look(&mut self) -> &TextLook {
        &self.noted(bit::TEXT_LOOK).style.text
    }

    /// The parts of its control: a size, a radius, colors.
    fn control(&mut self) -> ControlStyle {
        self.noted(bit::CONTROL).style.control
    }

    /// The glyphs of its look's font of icons.
    fn icons(&mut self) -> &Icons {
        &self.noted(bit::ICONS).style.icons
    }

    /// How its box is painted, which the tree does.
    fn paint(&mut self) -> PaintStyle {
        self.noted(bit::PAINT).style.paint
    }

    /// The value of `property`, one that its kind declares ([`KindSpec::properties`]): what the
    /// rules that select it set, else its own.
    fn own<K: TokenKind>(&mut self, property: &Token<K>) -> K::Value {
        let foreign = &self.noted(bit::FOREIGN).style.foreign;
        let held = foreign
            .own
            .iter()
            .find(|(name, _)| *name == property.name());
        let value = held.map(|(_, value)| *value);
        let value = value.unwrap_or_else(|| property.erased().fallback_value(&|_, _| None));
        crate::theme::unwrapped::<K>(value).expect("a property holds a value of its kind")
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

    /// Whether the pointer is over it.
    fn hovered(&mut self) -> bool {
        self.noted(bit::HOVERED).state.hovered
    }

    /// Whether it is pressed.
    fn pressed(&mut self) -> bool {
        self.noted(bit::PRESSED).state.pressed
    }

    /// Whether it takes no input.
    fn disabled(&mut self) -> bool {
        self.noted(bit::DISABLED).state.shows_disabled()
    }

    /// Whether the person asked for less motion.
    fn reduced_motion(&mut self) -> bool {
        self.noted(bit::MOTION).reduced_motion
    }

    /// The value of `source`, a signal or a memo.
    ///
    /// # Panics
    ///
    /// Once its scope is gone.
    #[track_caller]
    fn read<T: Clone + 'static>(&mut self, source: impl Source<T> + Get<T>) -> T {
        let reads = self.reads_mut();
        let (interface, element) = (reads.facts.interface, reads.facts.element);
        let (value, id, version) =
            signals::watch::read(source, interface, element, |source| source.value());
        reads.signals.push((id, version));
        value
    }
}

pub(crate) mod sealed {
    use super::{Facts, Reads};

    pub trait Context {
        fn reads_mut(&mut self) -> &mut Reads;

        fn noted(&mut self, bit: u32) -> &Facts {
            let reads = self.reads_mut();
            reads.mask |= bit;
            &reads.facts
        }
    }
}

/// What a context that lays texts out gives besides.
pub trait LayOut: World {
    /// `text` laid out in `style`, kept by the interface from one call to the next.
    fn lay_out(&mut self, text: &str, style: &TextStyle, bounds: TextBounds) -> Arc<TextLayout>;

    /// `text` laid out in the element's own style, which [`World::text_style`] would lend for too
    /// short a time to give it to [`LayOut::lay_out`] without a copy.
    fn lay_out_own(&mut self, text: &str, bounds: TextBounds) -> Arc<TextLayout> {
        let style = Arc::clone(&self.noted(bit::TEXT_STYLE).style);
        self.lay_out(text, &style.text.style, bounds)
    }

    /// `text` laid out around elements that stand in its lines ([`Fonts::lay_out_around`]).
    fn lay_out_around(
        &mut self,
        text: &str,
        style: &TextStyle,
        bounds: TextBounds,
        held: &[InLine],
    ) -> Arc<TextLayout>;
}

/// What a context whose element has a box gives besides.
pub trait Boxed: World {
    /// The size of its box, in pixels of the screen.
    fn size(&mut self) -> [f32; 2] {
        self.noted(bit::SIZE).size
    }

    /// The part of its box inside its padding.
    fn content(&mut self) -> Rect {
        self.noted(bit::SIZE).content
    }

    /// How far its content is scrolled, in logical pixels, for a behaviour of [`Rows`].
    fn scrolled(&mut self) -> [f64; 2] {
        self.noted(bit::SCROLL).scroll
    }
}

/// A signal or a memo read by value.
pub trait Get<T>: Copy {
    /// Its value.
    fn value(&self) -> T;
}

impl<T: Clone + 'static> Get<T> for signals::Signal<T> {
    #[track_caller]
    fn value(&self) -> T {
        self.get()
    }
}

impl<T: Clone + 'static> Get<T> for signals::Memo<T> {
    #[track_caller]
    fn value(&self) -> T {
        self.get()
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

        impl sealed::Context for $name<'_> {
            fn reads_mut(&mut self) -> &mut Reads {
                &mut self.0.reads
            }
        }

        impl World for $name<'_> {}

        impl LayOut for $name<'_> {
            fn lay_out(
                &mut self,
                text: &str,
                style: &TextStyle,
                bounds: TextBounds,
            ) -> Arc<TextLayout> {
                let scale = self.scale();
                let core = &mut self.0;
                Arc::clone(core.texts.get(core.fonts, text, style, scale, bounds))
            }

            fn lay_out_around(
                &mut self,
                text: &str,
                style: &TextStyle,
                bounds: TextBounds,
                held: &[InLine],
            ) -> Arc<TextLayout> {
                if held.is_empty() {
                    return self.lay_out(text, style, bounds);
                }
                let scale = self.scale();
                let core = &mut self.0;
                core.texts
                    .get_around(core.fonts, text, style, scale, bounds, held)
            }
        }
    };
}

macro_rules! asks {
    ($name:ident) => {
        impl $name<'_> {
            /// Tells the program that the value it holds changed, once this call has ended.
            pub fn changed(&mut self, value: FieldValue) {
                self.0.asks.push(Ask::Tell(ActionKind::Changed(value)));
            }

            /// Tells the program the value that it holds now, committed.
            pub fn committed(&mut self, value: FieldValue) {
                self.0.asks.push(Ask::Tell(ActionKind::Committed(value)));
            }

            /// Says that it is checked, or no more: what a sheet's rules and its meaning read
            /// ([`ElementState::checked`]).
            pub fn checked(&mut self, checked: bool) {
                self.0.asks.push(Ask::Checked(checked));
            }

            /// Asks to be given [`Event::Woken`] at `at`.
            pub fn wake_at(&mut self, at: Instant) {
                self.0.asks.push(Ask::WakeAt(at));
            }

            /// Asks for `place`, a box in its content, to be scrolled into view, for a behaviour
            /// of [`Rows`].
            pub fn show(&mut self, place: impl Into<Place>) {
                self.0.asks.push(Ask::Show(place.into()));
            }

            /// Asks for the child `key` to be scrolled into view, built or not, whatever its size
            /// comes to be once it is, for a behaviour of [`Rows`].
            pub fn show_row(&mut self, key: Key) {
                self.0.asks.push(Ask::ShowRow(key));
            }

            /// Who asks this.
            pub fn origin(&self) -> Origin {
                self.0.origin
            }

            /// The time.
            pub fn now(&mut self) -> Instant {
                self.0.reads.facts.now
            }
        }
    };
}

context!(
    /// What [`Behaviour::mount`] reaches.
    MountCx
);
context!(
    /// What [`Behaviour::given`] reaches.
    GivenCx
);
context!(
    /// What [`Behaviour::measure`] reaches.
    MeasureCx
);
context!(
    /// What [`Behaviour::laid_out`] and [`Text::shown`] reach.
    LaidCx
);
context!(
    /// What [`Behaviour::draw`] reaches.
    DrawCx
);
context!(
    /// What [`Behaviour::input`] reaches.
    InputCx
);
context!(
    /// What [`Behaviour::act`] and [`Text::edit`] reach.
    ActCx
);
impl Boxed for LaidCx<'_> {}
impl Boxed for DrawCx<'_> {}
impl Boxed for InputCx<'_> {}
impl Boxed for ActCx<'_> {}
asks!(MountCx);
asks!(GivenCx);
asks!(InputCx);
asks!(ActCx);

impl GivenCx<'_> {
    /// The keys of the rows that a person is busy in, for a behaviour of [`Rows`]: one that the
    /// description names no more keeps its place among the others until [`Rows::dropped`].
    pub fn held(&self) -> &[Key] {
        &self.0.held
    }

    /// Tells the program that the value it gives waits
    /// ([`ActionKind::Waits`](crate::action::ActionKind::Waits)).
    pub fn waits(&mut self, value: FieldValue) {
        self.0.asks.push(Ask::Tell(ActionKind::Waits(value)));
    }
}

impl InputCx<'_> {
    /// The modifiers held.
    pub fn modifiers(&self) -> Modifiers {
        self.0.modifiers
    }

    /// Whose ways the keys follow.
    pub fn platform(&self) -> Platform {
        self.0.platform
    }

    /// Asks for the focus.
    pub fn take_focus(&mut self) {
        self.0.asks.push(Ask::Focus);
    }

    /// Asks for [`Act::Commit`], which the tree checks as it does anyone's.
    pub fn commit(&mut self) {
        self.0.asks.push(Ask::Commit);
    }

    /// Asks for [`Act::SetValue`], which the tree checks as it does anyone's.
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.0.asks.push(Ask::SetValue(value.into()));
    }

    /// Asks for the text selected to be copied, and cut, by [`Text`]: never a secret's.
    pub fn copy(&mut self, cut: bool) {
        self.0.asks.push(Ask::Copy { cut });
    }

    /// Asks for the clipboard's text, which comes as [`TextEdit::Paste`].
    pub fn paste(&mut self) {
        self.0.asks.push(Ask::Paste);
    }
}

impl DrawCx<'_> {
    /// The part of its box in view, cut by what scrolls above it.
    pub fn view(&mut self) -> Rect {
        self.noted(bit::VIEW).view
    }

    /// The time, read: it is drawn again at each frame.
    pub fn now(&mut self) -> Instant {
        self.noted(bit::CLOCK).now
    }

    /// Draws `rect` filled with `color`, its corners rounded by `radius`.
    pub fn fill(&mut self, rect: Rect, radius: f32, color: LinearColor) {
        self.push(Primitive::Box(BoxPrimitive {
            rect,
            radii: [radius; 4],
            fill: color,
            border_width: 0.0,
            border: color,
        }));
    }

    /// Draws `layout` with its top left corner at `origin`.
    pub fn text(&mut self, origin: [f32; 2], layout: Arc<TextLayout>, color: LinearColor) {
        self.push(Primitive::Text(TextPrimitive {
            origin,
            layout,
            color,
        }));
    }

    /// Draws `glyph` of its look's font of icons, `size` pixels tall, in the middle of `rect`; gives
    /// whether its look has it.
    pub fn icon(&mut self, glyph: &str, rect: Rect, size: f32, color: LinearColor) -> bool {
        let font = self.icons().font.clone();
        if font.is_empty() || glyph.is_empty() {
            return false;
        }
        let style = TextStyle {
            fonts: vec![font],
            size: size / self.scale(),
            ..TextStyle::default()
        };
        let layout = self.lay_out(glyph, &style, TextBounds::default());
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
        self.0.drawn.push((primitive, self.0.clip));
    }

    /// Draws the part `name` of its kind ([`KindSpec::parts`]), which lies in `rect`: as a sheet
    /// says, where one replaces it, else by `draw`.
    pub fn part(&mut self, name: &str, rect: Rect, draw: impl FnOnce(&mut Self)) {
        let parts = &self.noted(bit::FOREIGN).style.foreign.parts;
        let Some(paint) = parts
            .iter()
            .find(|(part, _)| *part == name)
            .map(|part| part.1)
        else {
            draw(self);
            return;
        };
        let (scale, rtl) = (self.scale(), self.right_to_left());
        let direction = if rtl {
            crate::tree::LayoutDirection::RightToLeft
        } else {
            crate::tree::LayoutDirection::LeftToRight
        };
        let mut drawn = Vec::new();
        crate::paint::box_primitives(&paint, rect, scale, direction, &mut drawn);
        let opacity = paint.opacity.clamp(0.0, 1.0);
        for primitive in drawn {
            self.push(primitive.faded(opacity));
        }
    }

    /// Runs `draw`, what it draws cut to `rect`.
    pub fn clipped(&mut self, rect: Rect, draw: impl FnOnce(&mut Self)) {
        let before = self.0.clip;
        self.0.clip = Some(crate::layout::intersect(before, rect));
        draw(self);
        self.0.clip = before;
    }
}

/// What a behaviour means, as it says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Meant {
    pub(crate) role: Option<Role>,
    pub(crate) name: Option<String>,
    pub(crate) value: Option<String>,
    pub(crate) range: Option<ValueRange>,
    pub(crate) placeholder: Option<String>,
    pub(crate) moves: bool,
    pub(crate) popup: bool,
}

/// What [`Behaviour::meaning`] reaches, no size nor drawing among it.
#[derive(Debug)]
pub struct MeaningCx<'a> {
    pub(crate) reads: Reads,
    pub(crate) meant: Meant,
    pub(crate) of: std::marker::PhantomData<&'a ()>,
}

impl sealed::Context for MeaningCx<'_> {
    fn reads_mut(&mut self) -> &mut Reads {
        &mut self.reads
    }
}

impl World for MeaningCx<'_> {}

impl MeaningCx<'_> {
    /// What it is.
    pub fn role(&mut self, role: Role) {
        self.meant.role = Some(role);
    }

    /// Its name, where the program gives none.
    pub fn name(&mut self, name: impl Into<String>) {
        self.meant.name = Some(name.into());
    }

    /// Its value; a [`Text`]'s is its text.
    pub fn value(&mut self, value: impl Into<String>) {
        self.meant.value = Some(value.into());
    }

    /// Its value moves by itself, a song's position: it does not count as changed for who asks an
    /// action of what it read ([`Ui::as_read`](crate::tree::Ui::as_read)).
    pub fn moves_alone(&mut self) {
        self.meant.moves = true;
    }

    /// A press on it opens a layer beside it.
    pub fn opens_popup(&mut self) {
        self.meant.popup = true;
    }

    /// The bounds and the step of its value.
    pub fn range(&mut self, range: ValueRange) {
        self.meant.range = Some(range);
    }

    /// What it shows while it holds nothing.
    pub fn placeholder(&mut self, text: impl Into<String>) {
        self.meant.placeholder = Some(text.into());
    }
}

// A behaviour whose type is erased, which an element holds.

pub(crate) type StateBox = Box<dyn Any>;

pub(crate) trait Erased: fmt::Debug {
    fn kind(&self) -> &'static KindSpec;
    fn as_any(&self) -> &dyn Any;
    fn same(&self, other: &dyn Erased) -> bool;
    fn mount(&self, cx: &mut MountCx<'_>) -> StateBox;
    fn given(&self, state: &mut dyn Any, written: &mut bool, cx: &mut GivenCx<'_>);
    fn measure(&self, state: &dyn Any, room: Room, cx: &mut MeasureCx<'_>) -> Measured;
    fn laid_out(&self, state: &mut dyn Any, written: &mut bool, cx: &mut LaidCx<'_>);
    fn draw(&self, state: &dyn Any, cx: &mut DrawCx<'_>);
    fn input(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled;
    fn cursor(&self, state: &dyn Any, at: [f32; 2], cx: &mut MeaningCx<'_>) -> CursorShape;
    fn meaning(&self, state: &dyn Any, cx: &mut MeaningCx<'_>);
    fn act(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused>;
    fn unmount(&self, state: &mut dyn Any, cx: &mut ActCx<'_>);
}

fn state<B: Behaviour>(state: &dyn Any) -> &B::State {
    state.downcast_ref().expect("the state of its behaviour")
}

fn lent<'a, B: Behaviour>(state: &'a mut dyn Any, written: &'a mut bool) -> Lent<'a, B::State> {
    Lent {
        state: state.downcast_mut().expect("the state of its behaviour"),
        written,
    }
}

impl<B: Behaviour> Erased for B {
    fn kind(&self) -> &'static KindSpec {
        B::KIND
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn same(&self, other: &dyn Erased) -> bool {
        other.as_any().downcast_ref::<B>() == Some(self)
    }
    fn mount(&self, cx: &mut MountCx<'_>) -> StateBox {
        Box::new(Behaviour::mount(self, cx))
    }
    fn given(&self, state: &mut dyn Any, written: &mut bool, cx: &mut GivenCx<'_>) {
        Behaviour::given(self, &mut lent::<B>(state, written), cx);
    }
    fn measure(&self, held: &dyn Any, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        Behaviour::measure(self, state::<B>(held), room, cx)
    }
    fn laid_out(&self, state: &mut dyn Any, written: &mut bool, cx: &mut LaidCx<'_>) {
        Behaviour::laid_out(self, &mut lent::<B>(state, written), cx);
    }
    fn draw(&self, held: &dyn Any, cx: &mut DrawCx<'_>) {
        Behaviour::draw(self, state::<B>(held), cx);
    }
    fn input(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        Behaviour::input(self, &mut lent::<B>(state, written), event, cx)
    }
    fn cursor(&self, held: &dyn Any, at: [f32; 2], cx: &mut MeaningCx<'_>) -> CursorShape {
        Behaviour::cursor(self, state::<B>(held), at, cx)
    }
    fn meaning(&self, held: &dyn Any, cx: &mut MeaningCx<'_>) {
        Behaviour::meaning(self, state::<B>(held), cx);
    }
    fn act(
        &self,
        state: &mut dyn Any,
        written: &mut bool,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        Behaviour::act(self, &mut lent::<B>(state, written), act, cx)
    }
    fn unmount(&self, state: &mut dyn Any, cx: &mut ActCx<'_>) {
        Behaviour::unmount(self, &mut lent::<B>(state, &mut false), cx);
    }
}

fn this<B: Behaviour>(behaviour: &dyn Erased) -> &B {
    behaviour
        .as_any()
        .downcast_ref()
        .expect("a kind that names its own traits")
}

/// [`Text`]'s calls for one behaviour, its type erased.
#[derive(Clone, Copy)]
#[allow(clippy::type_complexity, reason = "a table of calls")]
pub(crate) struct TextTable {
    pub(crate) text: for<'a> fn(&dyn Erased, &'a dyn Any) -> TextView<'a>,
    pub(crate) shown: fn(&dyn Erased, &dyn Any, &mut LaidCx<'_>) -> ShownText,
    pub(crate) edit:
        fn(&dyn Erased, &mut dyn Any, &mut bool, &TextEdit<'_>, &mut ActCx<'_>) -> bool,
}

impl TextTable {
    const fn of<B: Text>() -> Self {
        Self {
            text: |behaviour, held| this::<B>(behaviour).text(state::<B>(held)),
            shown: |behaviour, held, cx| this::<B>(behaviour).shown(state::<B>(held), cx),
            edit: |behaviour, state, written, edit, cx| {
                this::<B>(behaviour).edit(&mut lent::<B>(state, written), edit, cx)
            },
        }
    }
}

/// [`Rows`]' calls for one behaviour, its type erased.
#[derive(Clone, Copy)]
#[allow(clippy::type_complexity, reason = "a table of calls")]
pub(crate) struct RowsTable {
    pub(crate) wanted: fn(&dyn Erased, &dyn Any, View, &mut MeaningCx<'_>) -> Vec<Key>,
    pub(crate) place:
        fn(&dyn Erased, &dyn Any, &Key, [f32; 2], &mut MeaningCx<'_>) -> Option<Place>,
    pub(crate) sized: fn(&dyn Erased, &mut dyn Any, &mut bool, &Key, [f64; 2]),
    pub(crate) stands: fn(&dyn Erased, &dyn Any, &Key, &mut MeaningCx<'_>) -> Stands,
    pub(crate) extent: fn(&dyn Erased, &dyn Any, [f32; 2], &mut MeaningCx<'_>) -> [f64; 2],
    pub(crate) renamed: fn(&dyn Erased, &mut dyn Any, &mut bool, &Key, &Key),
    pub(crate) dropped: fn(&dyn Erased, &mut dyn Any, &mut bool, &Key),
}

impl RowsTable {
    const fn of<B: Rows>() -> Self {
        Self {
            wanted: |behaviour, held, view, cx| {
                this::<B>(behaviour).wanted(state::<B>(held), view, cx)
            },
            place: |behaviour, held, key, room, cx| {
                this::<B>(behaviour).place(state::<B>(held), key, room, cx)
            },
            sized: |behaviour, state, written, key, size| {
                this::<B>(behaviour).sized(&mut lent::<B>(state, written), key, size)
            },
            stands: |behaviour, held, key, cx| {
                this::<B>(behaviour).stands(state::<B>(held), key, cx)
            },
            extent: |behaviour, held, room, cx| {
                this::<B>(behaviour).extent(state::<B>(held), room, cx)
            },
            renamed: |behaviour, state, written, old, new| {
                this::<B>(behaviour).renamed(&mut lent::<B>(state, written), old, new)
            },
            dropped: |behaviour, state, written, key| {
                this::<B>(behaviour).dropped(&mut lent::<B>(state, written), key)
            },
        }
    }
}

/// A behaviour, whatever its type, as an element holds it.
#[derive(Clone)]
pub struct AnyBehaviour(pub(crate) Rc<dyn Erased>);

impl AnyBehaviour {
    /// `behaviour`, its type erased.
    pub fn new(behaviour: impl Behaviour) -> Self {
        Self(Rc::new(behaviour))
    }

    /// Its kind's name.
    pub fn name(&self) -> &'static str {
        self.0.kind().name
    }

    /// Whether `other` is of the same type: its state holds for this.
    pub(crate) fn same_kind(&self, other: &Self) -> bool {
        self.0.as_any().type_id() == other.0.as_any().type_id()
    }
}

impl PartialEq for AnyBehaviour {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || self.0.same(&*other.0)
    }
}

impl fmt::Debug for AnyBehaviour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
