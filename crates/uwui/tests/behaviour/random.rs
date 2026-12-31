//! Widgets used at random, while the program and an agent change them: each frame keeps what they would give
//! (`Ui::check_behaviours`), each press ends once, and what the program was told is what they show.

use std::collections::HashMap;
use std::time::Duration;

use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey, Pointer};
use uwui::style::{Display, FlexDirection, Sides};
use uwui::time::{EventTime, Instant};
use uwui::tree::{Children, ElementId, RootSettings};

use super::input::knob;
use super::{AGENT, App, Log, MAIN};

/// Numbers that look random.
pub(super) struct Random(pub(super) u64);

impl Random {
    pub(super) fn below(&mut self, most: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % most
    }
}

/// What the program wants of one of its knobs.
#[derive(Clone, Copy, Default)]
struct Wanted {
    gone: bool,
    hidden: bool,
}

const KNOBS: usize = 4;

/// A second window, of another scale.
const OTHER: TargetId = TargetId(1);

struct Program {
    app: App,
    log: Log,
    wanted: [Wanted; KNOBS],
    /// Whether nobody but the person and an agent does anything.
    agents_alone: bool,
    /// The window that shows its root, and the pixels above its knobs.
    on: TargetId,
    above: u64,
    /// The milliseconds passed.
    now: u64,
    /// Its dialog, while one is open.
    dialog: Option<ElementId>,
    /// What it was told that each holds.
    told: HashMap<ElementId, f64>,
}

impl Program {
    fn new(agents_alone: bool) -> Self {
        let mut program = Self {
            app: App::empty(),
            log: Log::default(),
            wanted: [Wanted::default(); KNOBS],
            agents_alone,
            on: MAIN,
            above: 0,
            now: 0,
            dialog: None,
            told: HashMap::new(),
        };
        let size = TargetSize::new([400, 300], 2.0).expect("a size");
        program.app.ui.set_target_size(OTHER, size);
        program.build(Origin::Program);
        program
    }

    fn build(&mut self, by: Origin) {
        self.app.built += 1;
        let (root, built, log, wanted) = (self.app.root, self.app.built, &self.log, self.wanted);
        let above = self.above;
        let knobs = |children: &mut Children<'_>| {
            for (at, wanted) in wanted.iter().enumerate().filter(|(_, wanted)| !wanted.gone) {
                let mut knob = knob(log);
                if wanted.hidden {
                    knob = knob.style(|s| s.display(Display::None));
                }
                if at == KNOBS - 1 {
                    knob = knob.draggable();
                }
                if at == KNOBS - 2 {
                    knob = knob.guarded(1);
                }
                children.add(at, knob, |_| {});
            }
        };
        self.app.ui.as_origin(by, |ui| {
            let column = uwui::tree::Element::container().style(move |s| {
                s.direction(FlexDirection::Column).padding(Sides {
                    top: above as f32,
                    ..Sides::default()
                })
            });
            ui.build(root, built, |children| {
                children.add("knobs", column, knobs);
            });
        });
    }

    fn knobs(&self) -> Vec<ElementId> {
        let knobs = self.app.ui.element_by_path("main/knobs").expect("a column");
        self.app.ui.children(knobs).to_vec()
    }

    fn some(&self, random: &mut Random) -> Option<ElementId> {
        let knobs = self.knobs();
        (!knobs.is_empty()).then(|| knobs[random.below(knobs.len() as u64) as usize])
    }

    /// The person does `input` in the window that shows the knobs.
    fn send(&mut self, input: Input<'_>) {
        let now = Instant::ZERO + Duration::from_millis(self.now);
        let time = EventTime::simulated(now);
        let _ = self.app.ui.event(Event::new(self.on, time, input));
    }

    /// One thing that somebody does; gives who.
    fn step(&mut self, random: &mut Random) -> Origin {
        let by = if self.agents_alone || random.below(2) == 0 {
            AGENT
        } else {
            Origin::Program
        };
        let pointer = Pointer::MOUSE;
        let button = |state| Input::PointerButton {
            pointer,
            button: MouseButton::Left,
            state,
        };
        match random.below(17) {
            0..3 => {
                let at = [random.below(130) as f32, random.below(100) as f32];
                let [x, y] = at;
                self.send(Input::PointerMoved { pointer, x, y });
            }
            3 => {
                self.send(button(ButtonState::Pressed));
            }
            4 => {
                self.send(button(ButtonState::Released));
            }
            5 => {
                let named = [
                    NamedKey::ArrowUp,
                    NamedKey::Tab,
                    NamedKey::Escape,
                    NamedKey::Enter,
                ];
                let named = Key::Named(named[random.below(4) as usize]);
                let key = KeyEvent::new(KeyCode::Unidentified, named, ButtonState::Pressed);
                self.send(Input::Key(&key));
            }
            6 => self.send(Input::PointerLeft { pointer }),
            7 => {
                if let Some(knob) = self.some(random) {
                    let value = random.below(120).to_string();
                    self.app.ui.as_origin(by, |ui| ui.set_value(knob, &value));
                }
                return by;
            }
            8 => {
                if let Some(knob) = self.some(random) {
                    let mut state = self.app.ui.state(knob).expect("there");
                    state.disabled = !state.disabled;
                    self.app.ui.as_origin(by, |ui| ui.set_state(knob, state));
                }
                return by;
            }
            9 => {
                let wanted = &mut self.wanted[random.below(KNOBS as u64) as usize];
                match random.below(3) {
                    0 => wanted.gone = !wanted.gone,
                    1 => wanted.hidden = !wanted.hidden,
                    _ => self.above = random.below(20),
                }
                self.build(by);
                return by;
            }
            10 => {
                if let Some(knob) = self.some(random) {
                    let press = Action::new(Some(knob), ActionKind::Press, by);
                    self.app.ui.act(press);
                }
                return by;
            }
            11 => {
                let dialog = self.dialog.take();
                self.dialog = self.app.ui.as_origin(by, |ui| match dialog {
                    Some(dialog) => {
                        ui.remove(dialog);
                        None
                    }
                    None => {
                        let settings = RootSettings::on(MAIN).modal();
                        Some(ui.add_root("dialog", settings, |s| s))
                    }
                });
                return by;
            }
            12 => {
                self.on = if self.on == MAIN { OTHER } else { MAIN };
                let (root, on) = (self.app.root, self.on);
                self.app
                    .ui
                    .as_origin(by, |ui| ui.set_root(root, RootSettings::on(on)));
                return by;
            }
            13 => self.now += random.below(700),
            _ => {
                let on = [MAIN, OTHER][random.below(2) as usize];
                self.app.ui.frame(on);
            }
        }
        Origin::Person
    }

    /// Reads what it was told, whose last value is what each knob holds. `agents` says whether an agent did
    /// anything yet.
    fn check(&mut self, agents: bool) {
        for action in self.app.ui.take_actions() {
            assert!(agents || !action.origin.is_agent(), "no agent did anything");
            if let ActionKind::Changed(FieldValue::Number(value))
            | ActionKind::Committed(FieldValue::Number(value)) = action.kind
            {
                self.told.insert(action.element.expect("a knob's"), value);
            }
        }
        for knob in self.knobs() {
            if let Some(meaning) = self.app.ui.meaning_of(knob) {
                let told = self.told.get(&knob).copied().unwrap_or(50.0);
                assert_eq!(meaning.value.expect("a knob's"), told.to_string());
            }
        }
    }
}

#[test]
fn widgets_used_at_random_keep_their_word() {
    for seed in 0..300 {
        let mut random = Random(seed * 7919 + 1);
        let mut program = Program::new(seed % 2 == 0);
        let (mut steps, mut agents) = (Vec::new(), false);
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for _ in 0..200 {
                let by = program.step(&mut random);
                agents |= by.is_agent();
                steps.push(by);
                program.check(agents);
            }
            // Whatever was held is let go.
            let pointer = Pointer::MOUSE;
            program.send(Input::PointerLeft { pointer });
            program.send(Input::PointerButton {
                pointer,
                button: MouseButton::Left,
                state: ButtonState::Released,
            });
            for on in [MAIN, OTHER, MAIN, OTHER] {
                program.app.ui.frame(on);
            }
            for on in [MAIN, OTHER] {
                assert!(!program.app.ui.needs_frame(on), "it rests");
            }
        }));
        let log = program.log.take();
        assert!(
            ran.is_ok(),
            "seed {seed}, step {}: {:?}",
            steps.len(),
            log.last()
        );
        // Nothing is taken in the name of who did nothing.
        let programs = log.iter().any(|line| line.ends_with("lost by Program"));
        assert!(!(program.agents_alone && programs), "seed {seed}: {log:?}");
        let count = |what: &str| log.iter().filter(|line| line.starts_with(what)).count();
        assert!(
            count("pressed") >= count("released") + count("lost"),
            "a press ends once"
        );
    }
}
