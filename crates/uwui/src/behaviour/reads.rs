//! What a call of a behaviour read of the world, and whether it still holds.

use std::sync::Arc;

use crate::Rect;
use crate::style::Style;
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
}

/// What a behaviour's calls read of the world, as it is now.
#[derive(Clone, Debug)]
pub struct Facts {
    /// Moves when the program gives another description, or when a call writes the state: every call reads
    /// both.
    pub(crate) version: u32,
    pub(crate) style: Arc<Style>,
    pub(crate) scale: f32,
    pub(crate) right_to_left: bool,
    pub(crate) state: ElementState,
    /// Its box's width and height, and the part of it inside its padding, in pixels of the screen.
    pub(crate) size: [f32; 2],
    pub(crate) content: Rect,
}

/// What a call read, against which the world is compared before it is made again.
#[derive(Clone, Debug)]
pub struct Reads {
    pub(super) facts: Facts,
    pub(super) mask: u16,
}

impl Reads {
    pub(crate) fn new(facts: Facts) -> Self {
        Self { facts, mask: 0 }
    }

    /// The call wrote the state itself: what it read of it is what it left.
    pub(crate) fn wrote(&mut self, version: u32) {
        self.facts.version = version;
    }

    /// The direction of the lines, for a call that read it.
    pub(crate) fn direction(&self) -> Option<bool> {
        (self.mask & bit::DIRECTION != 0).then_some(self.facts.right_to_left)
    }

    /// Whether everything that the call read through its context is as it was.
    pub(crate) fn hold(&self, now: &Facts) -> bool {
        let then = &self.facts;
        let read = |bit: u16| self.mask & bit != 0;
        let (style, new) = (&then.style, &now.style);
        let style_holds = Arc::ptr_eq(style, new)
            || !(read(bit::TEXT_STYLE) && style.text.style != new.text.style
                || read(bit::TEXT_LOOK) && style.text != new.text
                || read(bit::CONTROL) && style.control != new.control
                || read(bit::ICONS) && style.icons != new.icons
                || read(bit::OWN) && style.own != new.own);
        let (state, now_state) = (&then.state, &now.state);
        then.version == now.version
            && style_holds
            && !(read(bit::SCALE) && then.scale != now.scale
                || read(bit::DIRECTION) && then.right_to_left != now.right_to_left
                || read(bit::FOCUSED) && state.focused != now_state.focused
                || read(bit::FOCUS_VISIBLE) && state.focus_visible != now_state.focus_visible
                || read(bit::HOVERED) && state.hovered != now_state.hovered
                || read(bit::PRESSED) && state.pressed != now_state.pressed
                || read(bit::DISABLED) && state.shows_disabled() != now_state.shows_disabled()
                || read(bit::CHECKED) && state.checked != now_state.checked
                || read(bit::BOX) && (then.size, then.content) != (now.size, now.content))
    }
}
