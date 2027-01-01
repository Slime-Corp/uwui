//! What a call of a behaviour read of the world, and whether it still holds.

use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;

use super::{KindSpec, PartStyles};
use crate::Rect;
use crate::style::Style;
use crate::text::Locale;
use crate::theme::{Erased, Resolved, TokenValues};
use crate::tree::ElementState;

/// Each thing that a call may read, a bit.
pub(crate) mod bit {
    pub(crate) const TEXT_STYLE: u16 = 1;
    pub(crate) const TEXT_LOOK: u16 = 1 << 1;
    pub(crate) const CONTROL: u16 = 1 << 2;
    pub(crate) const ICONS: u16 = 1 << 3;
    pub(crate) const SCALE: u16 = 1 << 4;
    pub(crate) const DIRECTION: u16 = 1 << 5;
    pub(crate) const FOCUSED: u16 = 1 << 6;
    pub(crate) const FOCUS_VISIBLE: u16 = 1 << 7;
    pub(crate) const HOVERED: u16 = 1 << 8;
    pub(crate) const PRESSED: u16 = 1 << 9;
    pub(crate) const DISABLED: u16 = 1 << 10;
    pub(crate) const BOX: u16 = 1 << 11;
    pub(crate) const CHECKED: u16 = 1 << 12;
    pub(crate) const OWN: u16 = 1 << 13;
    pub(crate) const REDUCED_MOTION: u16 = 1 << 14;
    pub(crate) const PARTS: u16 = 1 << 15;
}

/// `bits`, `bit` among them or not.
pub(crate) fn with_bit(bits: u32, bit: u32, held: bool) -> u32 {
    if held { bits | bit } else { bits & !bit }
}

/// What a behaviour's calls read of the world, as it is now.
#[derive(Clone, Debug)]
pub struct Facts {
    /// Moves when the program gives another description, or when a call writes the state: every call reads
    /// both.
    pub(crate) version: u32,
    pub(crate) kind: &'static KindSpec,
    pub(crate) style: Arc<Style>,
    /// How the rules style its parts; none where no rule names any of its kind's.
    pub(crate) parts: Option<Rc<PartStyles>>,
    pub(crate) scale: f32,
    pub(crate) right_to_left: bool,
    pub(crate) state: ElementState,
    /// Its box's width and height, and the part of it inside its padding, in pixels of the screen.
    pub(crate) size: [f32; 2],
    pub(crate) content: Rect,
    /// The box of what lies in each of its kind's slots, from its box's corner.
    pub(crate) slots: Vec<(&'static str, Rect)>,
    /// The themes' values. What a call read keeps them no longer than the call: those of a theme gone go.
    pub(crate) tokens: Option<Rc<TokenValues>>,
    pub(crate) reduced_motion: bool,
    /// That of the application: every call is made again once it changes, whether or not it read it.
    pub(crate) locale: Locale,
}

/// What a call read, against which the world is compared before it is made again.
#[derive(Clone, Debug)]
pub struct Reads {
    pub(super) facts: Facts,
    pub(super) mask: u16,
    /// The states of its kind's own, a bit for each.
    pub(super) own_states: u32,
    /// The tokens, each once.
    tokens: Vec<TokenRead>,
    /// The part whose style the call reads meanwhile in place of the widget's; none outside of any.
    pub(super) within: Option<Within>,
}

/// A part of a widget as its style is read.
#[derive(Clone, Debug)]
pub(super) struct Within {
    /// The widget's own style.
    pub(super) widget: Arc<Style>,
    /// Whether the rules give the part fonts that draw nothing; none where they say nothing of it.
    pub(super) fontless: Option<bool>,
}

/// A token that a call read.
#[derive(Clone, Copy, Debug)]
struct TokenRead {
    token: Erased,
    value: Resolved,
    /// Where it was read, for one whose value no themes gave as it was not declared to them.
    unread: Option<&'static Location<'static>>,
}

impl Reads {
    pub(crate) fn new(facts: Facts) -> Self {
        Self {
            facts,
            mask: 0,
            own_states: 0,
            tokens: Vec::new(),
            within: None,
        }
    }

    /// The style that the widget itself shows, whatever the part that the call reads.
    pub(super) fn widgets_style(&self) -> &Arc<Style> {
        let within = self.within.as_ref();
        within.map_or(&self.facts.style, |within| &within.widget)
    }

    /// The value of `token`, read at `place`.
    pub(super) fn token(&mut self, token: Erased, place: &'static Location<'static>) -> Resolved {
        if let Some(read) = self.tokens.iter().find(|read| read.token.same(&token)) {
            return read.value;
        }
        let values = self.facts.tokens.as_ref().expect("held as the call runs");
        let value = values.value(&token);
        let known = values.get(token.name, token.kind).is_some();
        self.tokens.push(TokenRead {
            token,
            value,
            unread: (!known).then_some(place),
        });
        value
    }

    /// The call ended. Gives the tokens that the themes were not read for, with where each was read.
    pub(crate) fn ended(&mut self) -> impl Iterator<Item = (Erased, &'static Location<'static>)> {
        self.facts.tokens = None;
        let unread = |read: &TokenRead| Some((read.token, read.unread?));
        self.tokens.iter().filter_map(unread)
    }

    /// The call wrote the state itself: what it read of it is what it left.
    pub(crate) fn wrote(&mut self, version: u32) {
        self.facts.version = version;
    }

    /// The direction of the lines, for a call that read it.
    pub(crate) fn direction(&self) -> Option<bool> {
        (self.mask & bit::DIRECTION != 0).then_some(self.facts.right_to_left)
    }

    /// The style of the widget as the call read it.
    pub(crate) fn style(&self) -> &Arc<Style> {
        &self.facts.style
    }

    /// Whether what the call read of its widget's style is as it was.
    pub(crate) fn style_holds(&self, now: &Facts) -> bool {
        let read = |bit: u16| self.mask & bit != 0;
        let (style, new) = (&self.facts.style, &now.style);
        Arc::ptr_eq(style, new)
            || !(read(bit::TEXT_STYLE) && style.text.style != new.text.style
                || read(bit::TEXT_LOOK) && style.text != new.text
                || read(bit::CONTROL) && style.control != new.control
                || read(bit::ICONS) && style.icons != new.icons
                || read(bit::OWN) && style.own != new.own)
    }

    /// Whether everything else that it read through its context is as it was.
    pub(crate) fn others_hold(&self, now: &Facts) -> bool {
        let then = &self.facts;
        let read = |bit: u16| self.mask & bit != 0;
        let (state, now_state) = (&then.state, &now.state);
        then.version == now.version
            && !(read(bit::SCALE) && then.scale != now.scale
                || read(bit::DIRECTION) && then.right_to_left != now.right_to_left
                || read(bit::FOCUSED) && state.focused != now_state.focused
                || read(bit::FOCUS_VISIBLE) && state.focus_visible != now_state.focus_visible
                || read(bit::HOVERED) && state.hovered != now_state.hovered
                || read(bit::PRESSED) && state.pressed != now_state.pressed
                || read(bit::DISABLED) && state.shows_disabled() != now_state.shows_disabled()
                || read(bit::CHECKED) && state.checked != now_state.checked
                || read(bit::REDUCED_MOTION) && then.reduced_motion != now.reduced_motion
                || read(bit::PARTS)
                    && then.parts.as_ref().map(Rc::as_ptr) != now.parts.as_ref().map(Rc::as_ptr)
                || read(bit::BOX)
                    && (then.size, then.content, &then.slots)
                        != (now.size, now.content, &now.slots))
            && (state.own ^ now_state.own) & self.own_states == 0
            && self.tokens.iter().all(|read| {
                let values = now.tokens.as_ref().expect("those of now");
                values.value(&read.token).same(&read.value)
            })
    }
}
