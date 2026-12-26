//! A knob: a value turned by the pointer, the wheel, the arrows, a screen reader or an agent.

use slime_input::{CursorShape, Key, NamedKey, ScrollDelta};
use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec,
    Lent, MeaningCx, MeasureCx, Measured, MountCx, Refused, Room, World,
};
use uwui::theme::{Color, Fallback, Number, Token, Tokens};
use uwui::tree::{Element, Role, ValueRange};

/// How many pixels of the pointer turn it whole.
const TURN: f64 = 200.0;

/// The marks around it, lit up to its value.
const MARKS: u32 = 11;

/// A knob, as the program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    /// Its name.
    pub name: String,
    /// Its value, as the program gives it: it replaces the person's when it changes.
    pub value: f64,
    /// Its bounds and its step.
    pub range: ValueRange,
}

impl From<Knob> for Element {
    fn from(knob: Knob) -> Self {
        Self::behaviour(knob)
    }
}

/// What a knob keeps.
#[derive(Debug)]
pub struct State {
    value: f64,
    given: f64,
    /// The value as a press started.
    drag: Option<f64>,
    /// Whether the person turned it since it last committed.
    turned: bool,
}

static KIND: KindSpec = KindSpec::new("e1.knob").focus().wheel().acts(&[
    ActSpec::for_agents("set_value"),
    ActSpec::for_agents("increase"),
    ActSpec::for_agents("decrease"),
    ActSpec::new("reset"),
])
.properties(Tokens::new(&[&SWEEP, &LIT, &SIZE]))
.parts(&["body", "needle"]);

/// How far it turns, in degrees.
pub const SWEEP: Token<Number> = Token::new("sweep", Fallback::Value(270.0));

/// The color of its marks up to its value.
pub const LIT: Token<Color> = Token::new("lit", Fallback::Token(&uwui::theme::ACCENT));

/// How large it is, in the look's control sizes.
pub const SIZE: Token<Number> = Token::new("size", Fallback::Value(2.0));

/// Its kind, which a program declares ([`uwui::tree::Ui::declare_kinds`]).
pub fn kind() -> &'static KindSpec {
    &KIND
}

impl Knob {
    /// The value nearest `value` on its steps, within its bounds.
    fn near(&self, value: f64) -> f64 {
        let ValueRange { min, max, step } = self.range;
        let steps = ((value - min) / step).round();
        crate::field::rounded(min + steps * step, &[min, step]).clamp(min, max)
    }

    /// Turns it to `value`; gives the value to tell, if it changed.
    fn turn(&self, state: &mut Lent<'_, State>, value: f64) -> Option<FieldValue> {
        let value = self.near(value);
        if value == state.value {
            return None;
        }
        state.value = value;
        state.turned = true;
        Some(FieldValue::Number(value))
    }

    fn share(&self, state: &State) -> f32 {
        let ValueRange { min, max, .. } = self.range;
        ((state.value - min) / (max - min).max(f64::EPSILON)) as f32
    }
}

impl Behaviour for Knob {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) -> State {
        State {
            value: self.near(self.value),
            given: self.value,
            drag: None,
            turned: false,
        }
    }

    fn given(&self, state: &mut Lent<'_, State>, _: &mut GivenCx<'_>) {
        if state.given != self.value {
            state.given = self.value;
            state.value = self.near(self.value);
            state.turned = false;
        }
    }

    fn measure(&self, _: &State, _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let side = cx.control().size * cx.scale() * cx.own(&SIZE);
        Measured {
            size: [side, side],
            baseline: None,
        }
    }

    fn draw(&self, state: &State, cx: &mut DrawCx<'_>) {
        let (content, control, scale) = (cx.content(), cx.control(), cx.scale());
        let radius = content.width.min(content.height) / 2.0;
        let center = [
            content.x + content.width / 2.0,
            content.y + content.height / 2.0,
        ];
        let sweep = cx.own(&SWEEP).to_radians();
        let lit_color = cx.own(&LIT);
        let around = |share: f32, far: f32, side: f32| {
            let angle = (share - 0.5) * sweep;
            let (x, y) = (center[0] + angle.sin() * far, center[1] - angle.cos() * far);
            Rect::new(x - side / 2.0, y - side / 2.0, side, side)
        };
        let share = self.share(state);
        for mark in 0..MARKS {
            let at = mark as f32 / (MARKS - 1) as f32;
            let lit = at <= share + 1e-4;
            let color = if lit { lit_color } else { control.track };
            let side = 2.0 * scale;
            cx.fill(around(at, radius - side, side), side / 2.0, color);
        }
        let inner = radius * 0.7;
        let body = Rect::new(
            center[0] - inner,
            center[1] - inner,
            2.0 * inner,
            2.0 * inner,
        );
        cx.part("body", body, |cx| cx.fill(body, inner, control.track));
        let side = inner * 0.3;
        let needle = around(share, inner * 0.7, side);
        cx.part("needle", needle, |cx| {
            cx.fill(needle, side / 2.0, control.mark);
        });
    }

    fn input(
        &self,
        state: &mut Lent<'_, State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let step = self.range.step;
        let told = match event {
            Event::Pressed { .. } => {
                state.drag = Some(state.value);
                cx.take_focus();
                None
            }
            Event::Dragged { moved, .. } => {
                let Some(value) = state.drag else {
                    return Handled::No;
                };
                let turned = f64::from(-moved[1] / cx.scale()) / TURN;
                self.turn(
                    state,
                    value + turned * (self.range.max - self.range.min),
                )
            }
            Event::Released { .. } | Event::PressLost => {
                state.drag = None;
                cx.commit();
                None
            }
            Event::Wheel(delta) => {
                let up = match delta {
                    ScrollDelta::Lines { y, .. } => f64::from(*y).signum(),
                    ScrollDelta::Pixels { y, .. } => y.signum(),
                    _ => 0.0,
                };
                self.turn(state, state.value + up * step)
            }
            Event::Key(key) => match &key.logical {
                Key::Named(NamedKey::ArrowUp | NamedKey::ArrowRight) => {
                    self.turn(state, state.value + step)
                }
                Key::Named(NamedKey::ArrowDown | NamedKey::ArrowLeft) => {
                    self.turn(state, state.value - step)
                }
                Key::Named(NamedKey::Enter) => {
                    cx.commit();
                    None
                }
                _ => return Handled::No,
            },
            _ => return Handled::No,
        };
        if let Some(value) = told {
            cx.changed(value);
        }
        Handled::Yes
    }

    fn cursor(&self, _: &State, _: [f32; 2], _: &mut MeaningCx<'_>) -> CursorShape {
        CursorShape::ResizeVertical
    }

    fn meaning(&self, state: &State, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.name(&self.name);
        cx.value(state.value.to_string());
        cx.range(self.range);
    }

    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let step = self.range.step;
        let to = match act {
            Act::Commit => state.value,
            Act::SetValue(text) => match text.trim().parse::<f64>() {
                Ok(value) if value.is_finite() => value,
                _ => return Err(Refused::Value),
            },
            Act::Named("increase") => state.value + step,
            Act::Named("decrease") => state.value - step,
            Act::Named("reset") => self.range.min,
            _ => return Err(Refused::Unknown),
        };
        if let Some(value) = self.turn(state, to) {
            cx.changed(value);
        }
        if state.turned {
            state.turned = false;
            cx.committed(FieldValue::Number(state.value));
        }
        Ok(())
    }
}
