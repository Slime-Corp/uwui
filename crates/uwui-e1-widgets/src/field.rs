//! Fields of text and of numbers, uwui's own written again out of it.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use slime_input::{CursorShape, Key, KeyEvent, NamedKey};
use uwui::Rect;
use uwui::action::{FieldValue, Origin};
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec,
    LaidCx, LayOut, Lent, MeaningCx, MeasureCx, Measured, MountCx, Refused, Room, ShownText, Text,
    TextEdit, TextView, World,
};
use uwui::host::TextUnit;
use uwui::shortcuts::{self, Platform};
use uwui::text::{
    Affinity, Alignment, InLine, OBJECT, TextBounds, TextLayout, TextMove, TextPiece, TextPosition,
    TextSelection, TextStyle,
};
use uwui::tree::{Element, Key as Child, MASK, Role, Units};

use crate::expression;

/// How many edits a field undoes.
const UNDO_DEPTH: usize = 100;

/// How far the pointer moves, in pixels, before a press on a number drags it.
const DRAG_THRESHOLD: f32 = 3.0;

/// A field, as the program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    holds: Holds,
    placeholder: Option<String>,
    /// The elements of its text, in the order of its [`OBJECT`]s.
    pub(crate) objects: Vec<Child>,
    /// Whether it holds a value, which Escape gives back.
    is_value: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Holds {
    Text {
        text: String,
        multiline: bool,
        search: bool,
        secret: bool,
    },
    Number {
        value: f64,
        step: f64,
        prefix: String,
        units: Units,
        single_precision: bool,
    },
}

/// A field of one line of text.
pub fn text_field(text: impl Into<String>) -> Element {
    Field::text(text).into()
}

/// A field of several lines of text.
pub fn text_area(text: impl Into<String>) -> Element {
    Field::area(text).into()
}

/// A field of search.
pub fn search_field(text: impl Into<String>) -> Element {
    Field::search(text).into()
}

/// A field of a secret.
pub fn secret_field(text: impl Into<String>) -> Element {
    Field::secret(text).into()
}

/// A field of a number, which a drag of one logical pixel changes by `step`.
pub fn number_field(value: f64, step: f64) -> Element {
    Field::number(value, step).into()
}

impl From<Field> for Element {
    fn from(field: Field) -> Self {
        Self::behaviour(field)
    }
}

impl Field {
    fn holding(text: impl Into<String>, [multiline, search, secret]: [bool; 3]) -> Self {
        Self {
            holds: Holds::Text {
                text: text.into(),
                multiline,
                search,
                secret,
            },
            placeholder: None,
            objects: Vec::new(),
            is_value: false,
        }
    }

    /// One line of text.
    pub fn text(text: impl Into<String>) -> Self {
        Self::holding(text, [false; 3])
    }

    /// Several lines of text.
    pub fn area(text: impl Into<String>) -> Self {
        Self::holding(text, [true, false, false])
    }

    /// One line to search by.
    pub fn search(text: impl Into<String>) -> Self {
        Self::holding(text, [false, true, false])
    }

    /// One line of a secret.
    pub fn secret(text: impl Into<String>) -> Self {
        Self::holding(text, [false, false, true])
    }

    /// A number.
    pub fn number(value: f64, step: f64) -> Self {
        Self {
            holds: Holds::Number {
                value,
                step,
                prefix: String::new(),
                units: Units::None,
                single_precision: false,
            },
            placeholder: None,
            objects: Vec::new(),
            is_value: true,
        }
    }

    /// Its text is a value, as a name: Escape gives up what the person typed. A number is one.
    #[must_use]
    pub fn a_value(mut self) -> Self {
        self.is_value = true;
        self
    }

    /// What it shows while it holds nothing.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// What a number shows before it, which the pointer drags.
    #[must_use]
    pub fn prefix(mut self, text: impl Into<String>) -> Self {
        if let Holds::Number { prefix, .. } = &mut self.holds {
            *prefix = text.into();
        }
        self
    }

    /// The family of a number's units.
    #[must_use]
    pub fn units(mut self, family: Units) -> Self {
        if let Holds::Number { units, .. } = &mut self.holds {
            *units = family;
        }
        self
    }

    /// A number that the program holds in an `f32`.
    #[must_use]
    pub fn single_precision(mut self) -> Self {
        if let Holds::Number {
            single_precision, ..
        } = &mut self.holds
        {
            *single_precision = true;
        }
        self
    }

    fn is_secret(&self) -> bool {
        matches!(self.holds, Holds::Text { secret: true, .. })
    }

    fn is_multiline(&self) -> bool {
        matches!(
            self.holds,
            Holds::Text {
                multiline: true,
                ..
            }
        )
    }

    fn is_search(&self) -> bool {
        matches!(self.holds, Holds::Text { search: true, .. })
    }

    fn units_symbol(&self) -> Option<&'static str> {
        match self.holds {
            Holds::Number { units, .. } => expression::symbol(units),
            Holds::Text { .. } => None,
        }
    }

    fn prefix_text(&self) -> Option<&str> {
        match &self.holds {
            Holds::Number { prefix, .. } if !prefix.is_empty() => Some(prefix),
            _ => None,
        }
    }

    /// The text that the program gives.
    fn given_text(&self) -> String {
        match &self.holds {
            Holds::Text { text, .. } => text.clone(),
            Holds::Number {
                value,
                single_precision: true,
                ..
            } => format!("{}", *value as f32),
            Holds::Number { value, .. } => number_text(*value),
        }
    }

    /// The room that its marks take before and after its text, in pixels.
    fn room(&self, cx: &mut impl LayOut) -> [f32; 2] {
        if self.is_search() {
            let side = cx.control().size * cx.scale() * 1.5;
            return [side, side];
        }
        let (before, after) = (self.prefix_text(), self.units_symbol());
        if before.is_none() && after.is_none() {
            return [0.0; 2];
        }
        let half = cx.control().size * cx.scale() / 2.0;
        let style = cx.text_style().clone();
        let mut width = |text: Option<&str>| {
            text.map_or(0.0, |text| {
                cx.lay_out(text, &style, TextBounds::default())
                    .width()
                    .ceil()
                    + half
            })
        };
        [width(before), width(after)]
    }

    /// The box of its text, between its marks.
    pub(crate) fn inside(&self, cx: &mut (impl LayOut + Boxed)) -> Rect {
        let [before, after] = self.room(cx);
        let content = cx.content();
        let left = if cx.right_to_left() { after } else { before };
        Rect::new(
            content.x + left,
            content.y,
            content.width - before - after,
            content.height,
        )
    }

    /// The box of the mark that empties a field of search which holds something.
    fn clear_mark(&self, state: &State, cx: &mut (impl LayOut + Boxed)) -> Option<Rect> {
        if !self.is_search() || state.text.is_empty() {
            return None;
        }
        let inside = self.inside(cx);
        let size = cx.control().size * cx.scale();
        let x = if cx.right_to_left() {
            inside.x - size * 1.5
        } else {
            inside.x + inside.width + size / 2.0
        };
        let y = inside.y + (inside.height - size) / 2.0;
        Some(Rect::new(x, y, size, size))
    }

    /// The room of a number's prefix, from its box's edge.
    fn prefix_area(&self, cx: &mut (impl LayOut + Boxed)) -> Option<Rect> {
        self.prefix_text()?;
        let (inside, [width, height]) = (self.inside(cx), cx.size());
        Some(if cx.right_to_left() {
            let end = inside.x + inside.width;
            Rect::new(end, 0.0, width - end, height)
        } else {
            Rect::new(0.0, 0.0, inside.x, height)
        })
    }

    /// Its text as it lays it out, and where, before it scrolls.
    pub(crate) fn layout(
        &self,
        state: &State,
        inside: Rect,
        cx: &mut impl LayOut,
    ) -> (Arc<TextLayout>, [f32; 2]) {
        let scale = cx.scale();
        let style = cx.text_style().clone();
        if self.is_multiline() {
            let bounds = TextBounds::width(inside.width / scale);
            let layout = cx.lay_out_around(&state.shown(), &style, bounds, &state.held(scale));
            return (layout, [inside.x, inside.y]);
        }
        let bounds = TextBounds::default();
        let layout = cx.lay_out_around(&state.shown(), &style, bounds, &state.held(scale));
        let x = aligned(&layout, &style, inside, scale);
        let y = inside.y + (inside.height - layout.height()) / 2.0;
        (layout, [x, y])
    }

    /// What `state` holds, as the program reads it.
    pub(crate) fn value(&self, state: &State) -> Option<FieldValue> {
        let mut text = Cow::Borrowed(state.text.as_str());
        if let Some(range) = &state.compose {
            text.to_mut().replace_range(range.clone(), "");
        }
        match self.holds {
            Holds::Number { units, .. } => {
                expression::evaluate(&text, units).map(FieldValue::Number)
            }
            Holds::Text { .. } => Some(FieldValue::Text(text.into_owned())),
        }
    }

    fn tell(&self, state: &State, cx: &mut impl Tells) {
        if let Some(value) = self.value(state) {
            cx.tell(value);
        }
    }

    /// Commits what it holds: what is composed is kept as typed; a text that reads as no number
    /// gives way to the last one that did.
    fn commit(&self, state: &mut Lent<'_, State>) -> Option<FieldValue> {
        if state.compose.is_some() {
            state.keep_composed();
        }
        if !state.edited {
            return None;
        }
        state.edited = false;
        let Some(value) = self.value(state) else {
            state.put_back();
            return None;
        };
        state.waits = None;
        if let FieldValue::Number(number) = value
            && state.text.trim().parse::<f64>().is_err()
        {
            state.hold(number_text(number));
        }
        state.given = (value_text(&value), state.keys());
        Some(value)
    }

    fn number_now(&self, state: &State) -> f64 {
        match (self.value(state), &self.holds) {
            (Some(FieldValue::Number(number)), _) => number,
            (_, Holds::Number { value, .. }) => *value,
            _ => 0.0,
        }
    }

    /// Places the caret at `at`, or extends the selection there.
    fn place_caret(
        &self,
        state: &mut Lent<'_, State>,
        at: [f32; 2],
        extend: bool,
        cx: &mut InputCx<'_>,
    ) {
        if state.keep_composed() {
            self.tell(state, cx);
        }
        let inside = self.inside(cx);
        let (layout, origin) = self.layout(state, inside, cx);
        state.settle_selection(&layout);
        let x = at[0] - origin[0] + state.settled.offset[0];
        let y = at[1] - origin[1] + state.settled.offset[1];
        state.settled.selection = if extend {
            layout.extend_to(&state.settled.selection, x, y)
        } else {
            layout.select_at(x, y)
        };
        state.typing = false;
    }

    fn drag(&self, state: &mut Lent<'_, State>, at: [f32; 2], cx: &mut InputCx<'_>) {
        let Some(mut drag) = state.drag else {
            self.place_caret(state, at, true, cx);
            return;
        };
        if !drag.moved && (at[0] - drag.x).abs() < DRAG_THRESHOLD {
            return;
        }
        let Holds::Number { step, .. } = self.holds else {
            return;
        };
        drag.moved = true;
        if state.keep_composed() {
            self.tell(state, cx);
        }
        let modifiers = cx.modifiers();
        let step = if modifiers.shift {
            step / 10.0
        } else if modifiers.control {
            step * 10.0
        } else {
            step
        };
        let scale = cx.scale();
        if drag.step != step {
            if drag.step != 0.0 {
                let steps = ((at[0] - drag.x) / scale).round() as f64;
                drag.value = rounded(drag.value + steps * drag.step, &[drag.value, drag.step]);
                drag.x = at[0];
            }
            drag.step = step;
        }
        state.drag = Some(drag);
        let steps = ((at[0] - drag.x) / scale).round() as f64;
        let text = number_text(rounded(drag.value + steps * step, &[drag.value, step]));
        if text != state.text {
            // The steps of one drag, one undo.
            state.remember(true);
            state.hold(text);
            state.edited = true;
            self.tell(state, cx);
        }
    }

    fn key(&self, state: &mut Lent<'_, State>, event: &KeyEvent, cx: &mut InputCx<'_>) -> Handled {
        if state.compose.is_some() {
            return Handled::Yes;
        }
        let (multiline, secret) = (self.is_multiline(), self.is_secret());
        let (modifiers, platform) = (cx.modifiers(), cx.platform());
        let shift = modifiers.shift;
        let primary = platform.primary_held(modifiers);
        let word = platform.word_held(modifiers);
        let mac = platform == Platform::Mac;
        let letter = match &event.logical {
            Key::Character(character) if character.is_ascii() => character.to_lowercase(),
            Key::Character(_) => shortcuts::position_letter(event).unwrap_or_default(),
            _ => String::new(),
        };
        if primary {
            match letter.as_str() {
                "a" => {
                    state.pending = Some((0, state.text.len()));
                    state.typing = false;
                    return Handled::Yes;
                }
                "c" | "x" => {
                    cx.copy(letter == "x");
                    return Handled::Yes;
                }
                "v" => {
                    cx.paste();
                    return Handled::Yes;
                }
                "z" | "y" => {
                    if state.undo(letter == "y" || shift) {
                        self.tell(state, cx);
                    }
                    return Handled::Yes;
                }
                _ => {}
            }
        }
        if let Key::Named(named) = &event.logical {
            let moved = match named {
                // A secret's words would tell what it holds: a word is the whole of it.
                NamedKey::ArrowLeft if word && secret => Some(TextMove::LineStart),
                NamedKey::ArrowRight if word && secret => Some(TextMove::LineEnd),
                NamedKey::ArrowLeft if word => Some(TextMove::WordLeft),
                NamedKey::ArrowLeft if mac && primary => Some(TextMove::LineStart),
                NamedKey::ArrowLeft => Some(TextMove::Left),
                NamedKey::ArrowRight if word => Some(TextMove::WordRight),
                NamedKey::ArrowRight if mac && primary => Some(TextMove::LineEnd),
                NamedKey::ArrowRight => Some(TextMove::Right),
                NamedKey::ArrowUp if mac && primary => Some(TextMove::TextStart),
                NamedKey::ArrowDown if mac && primary => Some(TextMove::TextEnd),
                NamedKey::ArrowUp if multiline => Some(TextMove::Up),
                NamedKey::ArrowDown if multiline => Some(TextMove::Down),
                NamedKey::Home if primary && !mac => Some(TextMove::TextStart),
                NamedKey::Home => Some(TextMove::LineStart),
                NamedKey::End if primary && !mac => Some(TextMove::TextEnd),
                NamedKey::End => Some(TextMove::LineEnd),
                _ => None,
            };
            if let Some(step) = moved {
                let inside = self.inside(cx);
                let (layout, _) = self.layout(state, inside, cx);
                state.settle_selection(&layout);
                state.settled.selection = layout.moved(&state.settled.selection, step, shift);
                state.typing = false;
                return Handled::Yes;
            }
            match named {
                NamedKey::Backspace | NamedKey::Delete => {
                    let back = *named == NamedKey::Backspace;
                    let inside = self.inside(cx);
                    let (layout, _) = self.layout(state, inside, cx);
                    state.settle_selection(&layout);
                    let beside = |piece| {
                        let range = layout.beside(&state.settled.selection, piece);
                        state.to_text(range.start)..state.to_text(range.end)
                    };
                    let otherwise = match (back, word) {
                        (true, true) if secret => 0..state.ends().1,
                        (false, true) if secret => state.ends().1..state.text.len(),
                        (true, true) => beside(TextPiece::WordBefore),
                        (true, false) => beside(TextPiece::ClusterBefore),
                        (false, true) => beside(TextPiece::WordAfter),
                        (false, false) => beside(TextPiece::ClusterAfter),
                    };
                    if state.delete(otherwise) {
                        self.tell(state, cx);
                    }
                    return Handled::Yes;
                }
                NamedKey::Enter if multiline && !primary => {
                    state.insert("\n", true);
                    self.tell(state, cx);
                    return Handled::Yes;
                }
                NamedKey::Enter => {
                    cx.commit();
                    return Handled::Yes;
                }
                _ => {}
            }
        }
        let typed = event
            .text
            .as_deref()
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control));
        if let Some(text) = typed
            && platform.types(modifiers)
        {
            state.insert(text, true);
            self.tell(state, cx);
            return Handled::Yes;
        }
        if matches!(event.logical, Key::Dead(_) | Key::Unidentified) {
            Handled::Yes
        } else {
            Handled::No
        }
    }
}

/// The contexts that tell a value changed, whichever call it is.
trait Tells {
    fn tell(&mut self, value: FieldValue);
}

impl Tells for InputCx<'_> {
    fn tell(&mut self, value: FieldValue) {
        self.changed(value);
    }
}

impl Tells for ActCx<'_> {
    fn tell(&mut self, value: FieldValue) {
        self.changed(value);
    }
}

/// Where `layout`, a line, starts across `inside`, as its style aligns it, room kept for a caret.
fn aligned(layout: &TextLayout, style: &TextStyle, inside: Rect, scale: f32) -> f32 {
    let room = (inside.width - layout.width() - scale.max(1.0)).max(0.0);
    inside.x
        + match (style.alignment, layout.is_right_to_left()) {
            (Alignment::Center, _) => room / 2.0,
            (Alignment::End, false) | (Alignment::Start | Alignment::Justify, true) => room,
            _ => 0.0,
        }
}

/// What a field keeps.
#[derive(Debug)]
pub struct State {
    text: String,
    given: Given,
    /// What the program gave while the person was typing, which waits for them.
    waits: Option<Given>,
    /// The selection that an edit left, by bytes, until its text is laid out.
    pending: Option<(usize, usize)>,
    compose: Option<Range<usize>>,
    /// The input method's cursor within what it composes; none hides the caret.
    cursor: Option<(usize, usize)>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    typing: bool,
    edited: bool,
    secret: bool,
    drag: Option<Drag>,
    pub(crate) settled: Settled,
    /// The elements that stand in its text, each in place of an [`OBJECT`], in their order.
    pub(crate) objects: Vec<Object>,
}

/// What the program gave: a text, and the elements that stand in it.
type Given = (String, Vec<Child>);

/// An element in the text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Object {
    pub(crate) key: Child,
    /// As it was last laid out, in logical pixels.
    pub(crate) size: [f32; 2],
}

/// What its layout gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Settled {
    selection: TextSelection,
    pub(crate) offset: [f32; 2],
    caret: Rect,
    clause: Option<Rect>,
}

#[derive(Debug)]
struct Snapshot {
    text: String,
    objects: Vec<Object>,
    ends: (usize, usize),
}

/// A press on a number.
#[derive(Clone, Copy, Debug)]
struct Drag {
    x: f32,
    value: f64,
    moved: bool,
    step: f64,
}

impl State {
    /// Holds `text`, its caret at its end.
    /// Takes `text`, which the program gave, in place of what it holds.
    fn take(&mut self, given: Given) {
        self.given.clone_from(&given);
        let (text, keys) = given;
        self.hold(text);
        let before = std::mem::take(&mut self.objects);
        let size = |key: &Child| before.iter().find(|o| o.key == *key).map(|o| o.size);
        self.objects = keys
            .into_iter()
            .map(|key| Object {
                size: size(&key).unwrap_or_default(),
                key,
            })
            .collect();
        self.compose = None;
        self.undo.clear();
        self.redo.clear();
        self.typing = false;
        self.edited = false;
    }

    /// The person gives up what they typed: what waited is taken, or what the program gave last.
    fn revert(&mut self) {
        self.keep_composed();
        self.remember(false);
        // Ctrl+Z brings it back.
        let undo = std::mem::take(&mut self.undo);
        self.put_back();
        self.undo = undo;
    }

    /// What it holds cannot be kept: what waited, or what the program gave last, is in its place.
    fn put_back(&mut self) {
        let given = self.waits.take().unwrap_or_else(|| self.given.clone());
        self.take(given);
    }

    fn keys(&self) -> Vec<Child> {
        self.objects
            .iter()
            .map(|object| object.key.clone())
            .collect()
    }

    fn hold(&mut self, text: String) {
        self.pending = Some((text.len(), text.len()));
        self.text = text;
    }

    fn shown(&self) -> Cow<'_, str> {
        if self.secret {
            Cow::Owned(std::iter::repeat_n(MASK, self.text.chars().count()).collect())
        } else {
            Cow::Borrowed(&self.text)
        }
    }

    fn to_shown(&self, byte: usize) -> usize {
        if !self.secret {
            return byte;
        }
        let before = self.text.char_indices().take_while(|&(at, _)| at < byte);
        before.count() * MASK.len_utf8()
    }

    fn to_text(&self, byte: usize) -> usize {
        if !self.secret {
            return byte;
        }
        let character = self.text.char_indices().nth(byte / MASK.len_utf8());
        character.map_or(self.text.len(), |(at, _)| at)
    }

    fn select_on(&self, layout: &TextLayout) -> TextSelection {
        match self.pending {
            Some((anchor, focus)) => layout.select(self.to_shown(anchor), self.to_shown(focus)),
            None => self.settled.selection,
        }
    }

    fn settle_selection(&mut self, layout: &TextLayout) {
        self.settled.selection = self.select_on(layout);
        self.pending = None;
    }

    fn ends(&self) -> (usize, usize) {
        self.pending.unwrap_or((
            self.to_text(self.settled.selection.anchor()),
            self.to_text(self.settled.selection.focus().index),
        ))
    }

    fn selected(&self) -> Range<usize> {
        let (anchor, focus) = self.ends();
        anchor.min(focus)..anchor.max(focus)
    }

    fn remember(&mut self, typing: bool) {
        if !(typing && self.typing) && !self.secret {
            self.undo.push(Snapshot {
                text: self.text.clone(),
                objects: self.objects.clone(),
                ends: self.ends(),
            });
            if self.undo.len() > UNDO_DEPTH {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.typing = typing;
    }

    /// Replaces `range` by `with`, which names no element: those in the range go with it.
    fn splice(&mut self, range: Range<usize>, with: &str) {
        let count = |text: &str| text.matches(OBJECT).count();
        let (before, within) = (
            count(&self.text[..range.start]),
            count(&self.text[range.clone()]),
        );
        self.objects.drain(before..before + within);
        self.text.replace_range(range, with);
    }

    /// Where its elements stand in its lines.
    fn held(&self, scale: f32) -> Vec<InLine> {
        let places = self.text.match_indices(OBJECT).zip(&self.objects);
        places
            .map(|((at, _), object)| InLine {
                at,
                size: object.size.map(|side| side * scale),
                // In the middle of the letters: a quarter of it below their line.
                baseline: (object.size[1] * scale * 0.75).round(),
            })
            .collect()
    }

    fn replace(&mut self, range: Range<usize>, with: &str) {
        let with = &*own(with);
        let caret = range.start + with.len();
        self.splice(range, with);
        self.pending = Some((caret, caret));
        self.edited = true;
    }

    fn uncompose(&mut self) -> Option<usize> {
        let range = self.compose.take()?;
        let start = range.start;
        self.splice(range, "");
        self.pending = Some((start, start));
        Some(start)
    }

    fn converted(&self) -> Option<Range<usize>> {
        let (composed, (from, to)) = (self.compose.as_ref()?, self.cursor?);
        (from < to).then(|| composed.start + from..composed.start + to)
    }

    fn insert(&mut self, with: &str, typing: bool) -> bool {
        let range = match self.uncompose() {
            Some(start) => start..start,
            None => self.selected(),
        };
        if range.is_empty() && with.is_empty() {
            return false;
        }
        self.remember(typing);
        self.replace(range, with);
        true
    }

    fn delete(&mut self, otherwise: Range<usize>) -> bool {
        let range = match self.selected() {
            range if !range.is_empty() => range,
            _ => otherwise,
        };
        if range.is_empty() {
            return false;
        }
        self.remember(false);
        self.replace(range, "");
        true
    }

    fn undo(&mut self, redo: bool) -> bool {
        let ends = self.ends();
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(snapshot) = from.pop() else {
            return false;
        };
        to.push(Snapshot {
            text: std::mem::replace(&mut self.text, snapshot.text),
            objects: std::mem::replace(&mut self.objects, snapshot.objects),
            ends,
        });
        self.compose = None;
        self.pending = Some(snapshot.ends);
        self.typing = false;
        self.edited = true;
        true
    }

    /// An input method composes `text`, its cursor at `cursor`; gives whether the text around
    /// changed.
    fn composing(&mut self, text: &str, cursor: Option<(usize, usize)>) -> bool {
        let text = &*own(text);
        let mut changed = false;
        let start = match self.uncompose() {
            Some(start) => start,
            None if text.is_empty() => return false,
            None => {
                let selected = self.selected();
                if !selected.is_empty() {
                    self.remember(false);
                    self.replace(selected.clone(), "");
                    self.typing = true;
                    changed = true;
                }
                selected.start
            }
        };
        self.text.insert_str(start, text);
        self.compose = (!text.is_empty()).then(|| start..start + text.len());
        let within = |byte: usize| {
            let mut byte = byte.min(text.len());
            while !text.is_char_boundary(byte) {
                byte -= 1;
            }
            byte
        };
        self.cursor = cursor.map(|(from, to)| (within(from), within(to)));
        let caret = start + self.cursor.map_or(text.len(), |(_, end)| end);
        self.pending = Some((caret, caret));
        changed
    }

    /// Edits around the caret, what is composed put back.
    fn around(
        &mut self,
        [before, after]: [usize; 2],
        selection: bool,
        write_after: &str,
        unit: TextUnit,
    ) -> bool {
        let composed = self.compose.clone().map(|range| {
            let (_, caret) = self.ends();
            let caret = caret.saturating_sub(range.start);
            (self.text[range].to_owned(), caret)
        });
        self.uncompose();
        let (anchor, caret) = self.ends();
        let kept = self.selected();
        let from = kept.start - whole(self.text[..kept.start].chars().rev(), before, unit);
        let to = kept.end + whole(self.text[kept.end..].chars(), after, unit);
        let selection = selection && !kept.is_empty();
        let edited = selection || from != kept.start || self.text[kept.end..to] != *write_after;
        if edited {
            self.remember(true);
            self.splice(kept.end..to, &own(write_after));
            if selection {
                self.splice(kept.clone(), "");
            }
            self.splice(from..kept.start, "");
            self.edited = true;
        }
        let shift = kept.start - from;
        self.pending = Some(if selection {
            (from, from)
        } else {
            (anchor - shift, caret - shift)
        });
        if let Some((text, caret)) = composed {
            let start = kept.start - shift;
            self.text.insert_str(start, &text);
            self.compose = Some(start..start + text.len());
            self.pending = Some((start + caret, start + caret));
        }
        edited
    }

    fn keep_composed(&mut self) -> bool {
        let Some(range) = self.compose.clone() else {
            return false;
        };
        let composed = self.text[range].to_owned();
        self.insert(&composed, true)
    }

    /// The byte `byte`, or the start of the character that it falls in.
    fn within(&self, byte: usize) -> usize {
        let mut byte = byte.min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        byte
    }
}

static KIND: KindSpec = KindSpec::new("e1.field")
    .focus()
    .acts(&[ActSpec::for_agents("set_value"), ActSpec::new("revert")])
    .text::<Field>();

impl Behaviour for Field {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) -> State {
        let text = self.given_text();
        let object = |key: &Child| Object {
            key: key.clone(),
            size: [0.0; 2],
        };
        State {
            objects: self.objects.iter().map(object).collect(),
            given: (text.clone(), self.objects.clone()),
            waits: None,
            pending: Some((text.len(), text.len())),
            text,
            compose: None,
            cursor: None,
            undo: Vec::new(),
            redo: Vec::new(),
            typing: false,
            edited: false,
            secret: self.is_secret(),
            drag: None,
            settled: Settled::default(),
        }
    }

    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        if self.is_secret() != state.secret {
            let ends = state.ends();
            state.pending = Some(ends);
            state.secret = self.is_secret();
            state.typing = false;
            if state.secret {
                state.undo.clear();
                state.redo.clear();
            }
        }
        let given = (self.given_text(), self.objects.clone());
        if state.given == given {
            if state.waits.is_some() {
                state.waits = None;
            }
            return;
        }
        if state.waits.as_ref() == Some(&given) {
            return;
        }
        let same = |value| value_text(&value) == given.0;
        if self.value(state).is_some_and(same) && state.keys() == given.1 {
            state.given = given;
            state.waits = None;
            return;
        }
        // What is not the person's own doing waits until they are done typing.
        if cx.origin() != Origin::Person
            && cx.focused()
            && (state.edited || state.compose.is_some())
        {
            let value = match &self.holds {
                Holds::Number { value, .. } => FieldValue::Number(*value),
                Holds::Text { .. } => FieldValue::Text(given.0.clone()),
            };
            state.waits = Some(given);
            cx.waits(value);
            return;
        }
        state.waits = None;
        state.take(given);
    }

    fn measure(&self, state: &State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let [before, after] = self.room(cx);
        let (style, scale) = (cx.text_style().clone(), cx.scale());
        let bounds = match room {
            Room::Width(width) if self.is_multiline() => {
                TextBounds::width((width - before - after).max(0.0) / scale)
            }
            Room::Least if self.is_multiline() => TextBounds::width(0.0),
            _ => TextBounds::default(),
        };
        // As tall as a line of its text, even empty.
        let shown = state.shown();
        let shown = if shown.is_empty() { " " } else { &*shown };
        let layout = cx.lay_out_around(shown, &style, bounds, &state.held(scale));
        Measured {
            size: [
                layout.width().ceil() + before + after,
                layout.height().ceil(),
            ],
            baseline: None,
        }
    }

    fn laid_out(&self, state: &mut Lent<'_, State>, cx: &mut LaidCx<'_>) {
        let inside = self.inside(cx);
        let (layout, origin) = self.layout(state, inside, cx);
        let (scale, focused) = (cx.scale(), cx.focused());
        let selection = state.select_on(&layout);
        let caret = layout.caret(if focused {
            selection.focus()
        } else {
            TextPosition {
                index: 0,
                affinity: Affinity::Downstream,
            }
        });
        let mut offset = state.settled.offset;
        if !self.is_multiline() {
            offset[1] = 0.0;
        }
        let axes = if self.is_multiline() { 2 } else { 1 };
        for (axis, offset) in offset.iter_mut().enumerate().take(axes) {
            let (at, size, extent, room) = if axis == 0 {
                let size = caret.width.max(scale.max(1.0));
                (caret.x, size, layout.width(), inside.width)
            } else {
                (caret.y, caret.height, layout.height(), inside.height)
            };
            if at - *offset < 0.0 {
                *offset = at;
            } else if at + size - *offset > room {
                *offset = at + size - room;
            }
            *offset = offset.clamp(0.0, (extent + size - room).max(0.0));
        }
        let moved = |rect: Rect| {
            Rect::new(
                origin[0] - offset[0] + rect.x,
                origin[1] - offset[1] + rect.y,
                rect.width,
                rect.height,
            )
        };
        let clause = state.converted().and_then(|range| {
            let range = state.to_shown(range.start)..state.to_shown(range.end);
            layout.selection(range).first().copied()
        });
        let settled = Settled {
            selection,
            offset,
            caret: moved(caret),
            clause: clause.map(moved),
        };
        if state.settled != settled || state.pending.is_some() {
            state.settled = settled;
            state.pending = None;
        }
    }

    fn draw(&self, state: &State, cx: &mut DrawCx<'_>) {
        let (scale, focused) = (cx.scale(), cx.focused());
        let inside = self.inside(cx);
        let (layout, origin) = self.layout(state, inside, cx);
        let origin = [
            origin[0] - state.settled.offset[0],
            origin[1] - state.settled.offset[1],
        ];
        let look = cx.text_look().clone();
        let shifted = |rect: Rect| {
            Rect::new(
                rect.x + origin[0],
                rect.y + origin[1],
                rect.width,
                rect.height,
            )
        };
        cx.clipped(inside, |cx| {
            let selected = state.settled.selection.range();
            if focused && !selected.is_empty() {
                for rect in layout.selection(selected) {
                    cx.fill(shifted(rect), 0.0, look.selection);
                }
            }
            cx.text(origin, Arc::clone(&layout), look.color);
            let lines = [
                (state.compose.clone(), scale),
                (state.converted(), 2.0 * scale),
            ];
            for (range, thick) in lines {
                let Some(range) = range else { continue };
                let range = state.to_shown(range.start)..state.to_shown(range.end);
                for rect in layout.selection(range) {
                    let rect = shifted(rect);
                    let line = Rect::new(rect.x, rect.y + rect.height - thick, rect.width, thick);
                    cx.fill(line, 0.0, look.color);
                }
            }
            if let Some(placeholder) = self
                .placeholder
                .as_ref()
                .filter(|_| state.text.is_empty() && state.compose.is_none())
            {
                let layout = cx.lay_out(placeholder, &look.style, TextBounds::default());
                let x = aligned(&layout, &look.style, inside, scale);
                let color = cx.control().track;
                cx.text([x, origin[1]], layout, color);
            }
            let hidden = state.compose.is_some() && state.cursor.is_none();
            if focused && !hidden {
                let caret = state.settled.caret;
                let bar = Rect::new(caret.x, caret.y, scale.max(1.0), caret.height);
                cx.fill(bar, 0.0, look.color);
            }
        });
        self.draw_marks(state, inside, cx);
    }

    fn input(
        &self,
        state: &mut Lent<'_, State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match *event {
            Event::Key(key) => return self.key(state, key, cx),
            Event::Pressed { at } => {
                let on = |area: Option<Rect>| {
                    area.is_some_and(|area| {
                        (area.x..area.x + area.width).contains(&at[0])
                            && (area.y..area.y + area.height).contains(&at[1])
                    })
                };
                if on(self.clear_mark(state, cx)) {
                    cx.take_focus();
                    cx.set_value("");
                    return Handled::Yes;
                }
                let on_prefix = state.compose.is_none() && on(self.prefix_area(cx));
                if matches!(self.holds, Holds::Number { .. }) && (!cx.focused() || on_prefix) {
                    state.drag = Some(Drag {
                        x: at[0],
                        value: self.number_now(state),
                        moved: false,
                        step: 0.0,
                    });
                    state.typing = false;
                    return Handled::Yes;
                }
                cx.take_focus();
                self.place_caret(state, at, cx.modifiers().shift, cx);
            }
            Event::Dragged { at, .. } => self.drag(state, at, cx),
            Event::Released { at, over } => {
                if state.typing {
                    state.typing = false;
                }
                let Some(drag) = state.drag else {
                    return Handled::Yes;
                };
                state.drag = None;
                if drag.moved {
                    cx.commit();
                } else if over {
                    cx.take_focus();
                    self.place_caret(state, at, false, cx);
                }
            }
            Event::PressLost => {
                state.typing = false;
                if state.drag.take().is_some_and(|drag| drag.moved) {
                    cx.commit();
                }
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    fn cursor(&self, state: &State, _: [f32; 2], cx: &mut MeaningCx<'_>) -> CursorShape {
        let dragged = state.drag.is_some_and(|drag| drag.moved);
        match self.holds {
            Holds::Number { .. } if dragged || !cx.focused() => CursorShape::ResizeHorizontal,
            _ => CursorShape::Text,
        }
    }

    fn meaning(&self, state: &State, cx: &mut MeaningCx<'_>) {
        cx.role(match self.holds {
            Holds::Number { .. } => Role::SpinButton,
            Holds::Text {
                multiline: true, ..
            } => Role::MultilineTextInput,
            Holds::Text { search: true, .. } => Role::SearchInput,
            Holds::Text { .. } => Role::TextInput,
        });
        if let Some(placeholder) = &self.placeholder {
            cx.placeholder(placeholder);
        }
        if let Some(symbol) = self.units_symbol()
            && state.text.trim().parse::<f64>().is_ok()
        {
            cx.value(format!("{} {symbol}", state.text.trim()));
        }
    }

    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        if let Act::SetValue(value) = act {
            if let Holds::Number { units, .. } = self.holds
                && expression::evaluate(value, units).is_none()
            {
                return Err(Refused::Value);
            }
            let value = if self.is_multiline() {
                (*value).to_owned()
            } else {
                value.replace(['\r', '\n'], " ")
            };
            if self.replace_all(state, &value) {
                self.tell(state, cx);
            }
        }
        match act {
            Act::Commit | Act::SetValue(_) => {
                if let Some(value) = self.commit(state) {
                    cx.committed(value);
                }
                Ok(())
            }
            Act::GiveUp if !self.is_value || !state.edited => Err(Refused::Unknown),
            Act::Named("revert") | Act::GiveUp => {
                if state.edited || state.compose.is_some() {
                    state.revert();
                    self.tell(state, cx);
                }
                Ok(())
            }
            _ => Err(Refused::Unknown),
        }
    }

    fn unmount(&self, state: &mut Lent<'_, State>, cx: &mut ActCx<'_>) {
        if state.compose.is_some() || state.edited {
            state.keep_composed();
            state.edited = false;
            if let Some(value) = self.value(state) {
                cx.committed(value);
            }
        }
    }
}

impl Field {
    fn replace_all(&self, state: &mut State, text: &str) -> bool {
        state.uncompose();
        state.pending = Some((0, state.text.len()));
        state.insert(text, false)
    }

    /// What it draws beside its text.
    fn draw_marks(&self, state: &State, inside: Rect, cx: &mut DrawCx<'_>) {
        let (control, scale, rtl) = (cx.control(), cx.scale(), cx.right_to_left());
        let size = control.size * scale;
        let end = inside.x + inside.width;
        if self.is_search() {
            let inset = size * 0.3;
            let mark = |cx: &mut DrawCx<'_>, glyph: &str, place: Rect| {
                if !cx.icon(glyph, place, size, control.mark) {
                    let dot = Rect::new(
                        place.x + inset,
                        place.y + inset,
                        size - 2.0 * inset,
                        size - 2.0 * inset,
                    );
                    cx.fill(dot, dot.width / 2.0, control.mark);
                }
            };
            let x = if rtl {
                end + size / 2.0
            } else {
                inside.x - size * 1.5
            };
            let y = inside.y + (inside.height - size) / 2.0;
            let icons = cx.icons().clone();
            mark(cx, &icons.search, Rect::new(x, y, size, size));
            if let Some(clear) = self.clear_mark(state, cx) {
                mark(cx, &icons.clear, clear);
            }
        }
        let (prefix, suffix) = (self.prefix_text(), self.units_symbol());
        if prefix.is_none() && suffix.is_none() {
            return;
        }
        let style = cx.text_style().clone();
        for (text, before, color) in [(prefix, true, control.mark), (suffix, false, control.track)]
        {
            let Some(text) = text else { continue };
            let layout = cx.lay_out(text, &style, TextBounds::default());
            let x = if before == rtl {
                end + size / 2.0
            } else {
                inside.x - size / 2.0 - layout.width()
            };
            let y = inside.y + (inside.height - layout.height()) / 2.0;
            cx.text([x, y], layout, color);
        }
    }
}

impl Text for Field {
    fn text<'a>(&self, state: &'a State) -> TextView<'a> {
        let (anchor, focus) = state.ends();
        TextView {
            text: Cow::Borrowed(&state.text),
            anchor,
            focus,
            composition: state.compose.clone(),
            secret: state.secret,
            multiline: self.is_multiline(),
            uncommitted: state.edited,
        }
    }

    fn shown(&self, state: &State, cx: &mut LaidCx<'_>) -> ShownText {
        let inside = self.inside(cx);
        let (layout, origin) = self.layout(state, inside, cx);
        ShownText {
            layout,
            origin: [
                origin[0] - state.settled.offset[0],
                origin[1] - state.settled.offset[1],
            ],
            caret: state.settled.clause.unwrap_or(state.settled.caret),
        }
    }

    fn edit(&self, state: &mut Lent<'_, State>, edit: &TextEdit<'_>, cx: &mut ActCx<'_>) -> bool {
        let changed = match *edit {
            TextEdit::Compose { text, cursor } => {
                if text.is_empty() && state.compose.is_none() {
                    return false;
                }
                let changed = state.composing(text, cursor);
                // A composition given up, with nothing typed beside it.
                if state.compose.is_none() && !state.edited && state.waits.is_some() {
                    state.revert();
                }
                changed
            }
            TextEdit::Insert(text) => state.insert(text, true),
            TextEdit::Around {
                before,
                after,
                selection,
                write_after,
                unit,
            } => state.around([before, after], selection, write_after, unit),
            TextEdit::KeepComposed => state.keep_composed(),
            TextEdit::Paste(text) => state.insert(text, false),
            TextEdit::Erase => state.delete(0..0),
            TextEdit::Replace(text) => self.replace_all(state, text),
            TextEdit::Select(anchor, focus) => {
                let ends = (state.within(anchor), state.within(focus));
                state.pending = Some(ends);
                state.typing = false;
                return false;
            }
            _ => return false,
        };
        if changed {
            self.tell(state, cx);
        }
        changed
    }
}

/// `text` without what stands for an element: one pasted, typed or given by an agent names none.
fn own(text: &str) -> Cow<'_, str> {
    if text.contains(OBJECT) {
        Cow::Owned(text.replace(OBJECT, ""))
    } else {
        Cow::Borrowed(text)
    }
}

fn number_text(value: f64) -> String {
    format!("{value}")
}

fn value_text(value: &FieldValue) -> String {
    match value {
        FieldValue::Text(text) => text.clone(),
        FieldValue::Number(number) => number_text(*number),
        _ => String::new(),
    }
}

/// `value`, a sum of multiples of `terms`, without what adding them in binary leaves past their
/// decimals.
pub(crate) fn rounded(value: f64, terms: &[f64]) -> f64 {
    let decimals = terms
        .iter()
        .map(|term| {
            number_text(term.abs())
                .split_once('.')
                .map_or(0, |(_, decimals)| decimals.len())
        })
        .max()
        .unwrap_or(0);
    if decimals > 15 {
        return value;
    }
    let scale = 10f64.powi(decimals as i32);
    let rounded = (value * scale).round() / scale;
    if rounded.is_finite() { rounded } else { value }
}

/// How many bytes the first of `characters` take, their units kept within `count`: never half a
/// character.
fn whole(characters: impl Iterator<Item = char>, count: usize, unit: TextUnit) -> usize {
    let (mut counted, mut bytes) = (0, 0);
    for character in characters {
        counted += match unit {
            TextUnit::Utf8 => character.len_utf8(),
            TextUnit::Utf16 => character.len_utf16(),
            _ => 1,
        };
        if counted > count {
            break;
        }
        bytes += character.len_utf8();
    }
    bytes
}
