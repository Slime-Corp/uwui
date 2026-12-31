//! The list, call by call, of the ways by which an act reaches a widget, and what does each.

use uwui::action::{Action, ActionKind, Intent, Origin};
use uwui::host::{Event, Input, TargetId};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey, Pointer, PointerId};
use uwui::time::{EventTime, Instant};
use uwui::tree::{ElementId, Ui};

/// The agent that acts in the kit.
pub(super) const AGENT: Origin = Origin::Agent(7);

/// A way by which somebody's act reaches a widget, with the calls of its
/// [`Behaviour`](uwui::behaviour::Behaviour) that it makes, in order. This is the whole list: a way that uwui
/// gains is added here, and the [`Kit`](super::Kit) then tries it on every widget.
///
/// A widget is told of nothing else by anybody but the program: that reaches it by `mount`, `given` and
/// `unmount`, and by `act` where it sets the value or runs the press itself, [`Ui::set_value`] and [`Ui::act`].
/// A frame reaches it by `measure`, `laid_out`, `draw` and `meaning`, which act for nobody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Way {
    /// The person's mouse presses it and is let go there: `input` of `Pressed`, then of `Released`, then `act` of
    /// `Press`.
    Click,
    /// The person's finger does.
    Tap,
    /// The person presses it, moves and lets go there: `input` of `Pressed`, of each `Dragged`, of `Released`,
    /// then `act` of `Press`.
    Drag,
    /// The person presses it, moves and lets go elsewhere: the same, and no `act`.
    DragAway,
    /// The person's finger presses it, and the system takes the touch for a gesture of its own: `input` of
    /// `Pressed`, then of `PressLost`. So ends each press that something takes away, a dialog over it, a guard, a
    /// second press: the kit has these come as the person holds it.
    PressLost,
    /// The person's Enter while it holds the focus: `input` of `Key`, then, where that did not take it, `act` of
    /// `Press`.
    Enter,
    /// The person accepts otherwise than by a key, by what their host maps to it: `act` of `Press`.
    Accept,
    /// The person's Space does.
    Space,
    /// The person's arrows, each: `input` of `Key`. One that it does not take moves the focus on.
    Arrows,
    /// The person's Escape: `input` of `Key`.
    Escape,
    /// A letter that the person types: `input` of `Key`.
    Letter,
    /// The person's focus goes to another element: `input` of `FocusLost`.
    FocusLost,
    /// The person's screen reader presses it: `act` of `Press`.
    ReaderPress,
    /// The person's screen reader gives it a value: `act` of `SetValue`.
    ReaderValue,
    /// An agent presses it: `act` of `Press`.
    AgentPress,
    /// An agent gives it a value: `act` of `SetValue`.
    AgentValue,
    /// An agent gives it the focus, which calls nothing, then takes it back to where it was: `input` of
    /// `FocusLost`.
    AgentFocus,
    /// An agent gives it the focus, then accepts, as Enter does: `act` of `Press`.
    AgentAccept,
}

impl Way {
    /// Every way.
    pub const ALL: [Self; 18] = [
        Self::Click,
        Self::Tap,
        Self::Drag,
        Self::DragAway,
        Self::PressLost,
        Self::Enter,
        Self::Accept,
        Self::Space,
        Self::Arrows,
        Self::Escape,
        Self::Letter,
        Self::FocusLost,
        Self::ReaderPress,
        Self::ReaderValue,
        Self::AgentPress,
        Self::AgentValue,
        Self::AgentFocus,
        Self::AgentAccept,
    ];

    /// Whether it is an agent's; else the person's, whose screen reader acts for them.
    pub fn is_agents(self) -> bool {
        matches!(
            self,
            Self::AgentPress | Self::AgentValue | Self::AgentFocus | Self::AgentAccept
        )
    }

    /// Whether it gives the widget the person's focus first, which may then go on.
    pub(super) fn gives_focus(self) -> bool {
        matches!(
            self,
            Self::Enter
                | Self::Accept
                | Self::Space
                | Self::Arrows
                | Self::Escape
                | Self::Letter
                | Self::FocusLost
        )
    }

    /// Does it to `widget`, which holds the middle point `at`, `value` being what a value given is; `other` is
    /// another element that takes the focus.
    pub(super) fn act(
        self,
        ui: &mut Ui,
        (widget, at): (ElementId, [f32; 2]),
        value: &str,
        other: ElementId,
        now: Instant,
    ) {
        let [x, y] = at;
        let (mouse, finger) = (Pointer::MOUSE, Pointer::finger(PointerId(3)));
        let mut give = |input: Input<'_>| {
            let event = Event::new(TargetId::MAIN, EventTime::simulated(now), input);
            // Taken or not: some widgets take no key.
            let _ = ui.event(event);
        };
        let moved = |pointer, x, y| Input::PointerMoved { pointer, x, y };
        let button = |pointer, state| Input::PointerButton {
            pointer,
            button: MouseButton::Left,
            state,
        };
        let (pressed, released) = (ButtonState::Pressed, ButtonState::Released);
        match self {
            Self::Click | Self::Tap => {
                let pointer = if self == Self::Tap { finger } else { mouse };
                give(moved(pointer, x, y));
                give(button(pointer, pressed));
                give(button(pointer, released));
                give(Input::PointerLeft { pointer });
            }
            Self::Drag | Self::DragAway => {
                give(moved(mouse, x, y));
                give(button(mouse, pressed));
                give(moved(mouse, x + 1.0, y));
                give(moved(mouse, x + 9.0, y));
                let end = if self == Self::Drag {
                    [x, y]
                } else {
                    [-9.0, -9.0]
                };
                give(moved(mouse, end[0], end[1]));
                give(button(mouse, released));
                give(Input::PointerLeft { pointer: mouse });
            }
            Self::PressLost => {
                give(moved(finger, x, y));
                give(button(finger, pressed));
                give(Input::PointerLeft { pointer: finger });
            }
            Self::Enter => strike(ui, widget, &[(NamedKey::Enter, Some("\r"))], now),
            Self::Accept => as_person(ui, |ui| {
                ui.set_focus(Some(widget));
                let accept = ActionKind::Intent(Intent::Accept);
                ui.act(Action::new(None, accept, Origin::Person));
            }),
            Self::Space => strike(ui, widget, &[(NamedKey::Space, Some(" "))], now),
            Self::Escape => strike(ui, widget, &[(NamedKey::Escape, None)], now),
            Self::Arrows => {
                let arrows = [
                    NamedKey::ArrowUp,
                    NamedKey::ArrowRight,
                    NamedKey::ArrowDown,
                    NamedKey::ArrowLeft,
                ];
                strike(ui, widget, &arrows.map(|arrow| (arrow, None)), now);
            }
            Self::Letter => {
                as_person(ui, |ui| ui.set_focus(Some(widget)));
                key(ui, Key::Character("a".to_owned()), Some("a"), now);
            }
            Self::FocusLost => as_person(ui, |ui| {
                ui.set_focus(Some(widget));
                ui.set_focus(Some(other));
            }),
            Self::ReaderPress => as_person(ui, |ui| {
                let press = Action::new(Some(widget), ActionKind::Press, Origin::Person);
                ui.act(press);
            }),
            Self::ReaderValue => as_person(ui, |ui| {
                ui.set_value(widget, value);
            }),
            Self::AgentPress => ui.act(Action::new(Some(widget), ActionKind::Press, AGENT)),
            Self::AgentValue => ui.as_origin(AGENT, |ui| {
                ui.set_value(widget, value);
            }),
            Self::AgentFocus => ui.as_origin(AGENT, |ui| {
                let before = ui.focus();
                ui.set_focus(Some(widget));
                ui.set_focus(before);
            }),
            Self::AgentAccept => ui.as_origin(AGENT, |ui| {
                ui.set_focus(Some(widget));
                if ui.focus() == Some(widget) {
                    let accept = ActionKind::Intent(Intent::Accept);
                    ui.act(Action::new(Some(widget), accept, AGENT));
                }
            }),
        }
    }
}

fn as_person(ui: &mut Ui, act: impl FnOnce(&mut Ui)) {
    ui.as_origin(Origin::Person, act);
}

/// The person gives `widget` the focus, then presses each of `keys`, with the text that it gives.
fn strike(ui: &mut Ui, widget: ElementId, keys: &[(NamedKey, Option<&str>)], now: Instant) {
    for &(named, text) in keys {
        as_person(ui, |ui| ui.set_focus(Some(widget)));
        key(ui, Key::Named(named), text, now);
    }
}

fn key(ui: &mut Ui, logical: Key, text: Option<&str>, now: Instant) {
    let event = |state| KeyEvent::new(KeyCode::Unidentified, logical.clone(), state);
    let pressed = event(ButtonState::Pressed).text(text.map(str::to_owned));
    for key in [pressed, event(ButtonState::Released)] {
        let event = Event::new(TargetId::MAIN, EventTime::simulated(now), Input::Key(&key));
        let _ = ui.event(event);
    }
}
