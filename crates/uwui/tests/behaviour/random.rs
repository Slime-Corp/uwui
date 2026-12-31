//! Widgets used at random, while the program and an agent change them: each frame keeps what they would give
//! (`Ui::check_behaviours`), each press ends once, and what the program was told is what they show.

use std::collections::HashMap;

use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::host::Person as _;
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui::style::{Display, FlexDirection};
use uwui::tree::{Children, ElementId, RootSettings};

use super::input::knob;
use super::{AGENT, App, Log, MAIN};

/// Numbers that look random.
struct Random(u64);

impl Random {
    fn below(&mut self, most: u64) -> u64 {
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

struct Program {
    app: App,
    log: Log,
    wanted: [Wanted; KNOBS],
    /// Its dialog, while one is open.
    dialog: Option<ElementId>,
    /// What it was told that each holds.
    told: HashMap<ElementId, f64>,
}

impl Program {
    fn new() -> Self {
        let mut program = Self {
            app: App::empty(),
            log: Log::default(),
            wanted: [Wanted::default(); KNOBS],
            dialog: None,
            told: HashMap::new(),
        };
        program.build(Origin::Program);
        program
    }

    fn build(&mut self, by: Origin) {
        self.app.built += 1;
        let (root, built, log, wanted) = (self.app.root, self.app.built, &self.log, self.wanted);
        let knobs = |children: &mut Children<'_>| {
            for (at, wanted) in wanted.iter().enumerate().filter(|(_, wanted)| !wanted.gone) {
                let mut knob = knob(log);
                if wanted.hidden {
                    knob = knob.style(|s| s.display(Display::None));
                }
                if at == KNOBS - 1 {
                    knob = knob.draggable();
                }
                children.add(at, knob, |_| {});
            }
        };
        self.app.ui.as_origin(by, |ui| {
            let column =
                uwui::tree::Element::container().style(|s| s.direction(FlexDirection::Column));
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

    /// One thing that somebody does; gives who.
    fn step(&mut self, random: &mut Random) -> Origin {
        let by = [Origin::Program, AGENT][random.below(2) as usize];
        match random.below(13) {
            0..3 => {
                let at = [random.below(130) as f32, random.below(100) as f32];
                self.app.ui.pointer_moved(at[0], at[1]);
            }
            3 => {
                self.app
                    .ui
                    .pointer_button(MouseButton::Left, ButtonState::Pressed);
            }
            4 => {
                self.app
                    .ui
                    .pointer_button(MouseButton::Left, ButtonState::Released);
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
                self.app.ui.key(&key);
            }
            6 => self.app.ui.pointer_left(),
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
                match random.below(2) {
                    0 => wanted.gone = !wanted.gone,
                    _ => wanted.hidden = !wanted.hidden,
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
            _ => {
                self.app.frame();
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
        let mut program = Program::new();
        let (mut steps, mut agents) = (Vec::new(), false);
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for _ in 0..200 {
                let by = program.step(&mut random);
                agents |= by.is_agent();
                steps.push(by);
                program.check(agents);
            }
            // Whatever was held is let go.
            program.app.ui.pointer_left();
            program
                .app
                .ui
                .pointer_button(MouseButton::Left, ButtonState::Released);
            program.app.ui.frame(MAIN);
            program.app.ui.frame(MAIN);
            assert!(!program.app.ui.needs_frame(MAIN), "it rests");
        }));
        let log = program.log.take();
        assert!(
            ran.is_ok(),
            "seed {seed}, step {}: {:?}",
            steps.len(),
            log.last()
        );
        let count = |what: &str| log.iter().filter(|line| line.starts_with(what)).count();
        assert!(
            count("pressed") >= count("released") + count("lost"),
            "a press ends once"
        );
    }
}
