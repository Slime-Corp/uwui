//! Q2 of the contract: uwui's check box and its list to choose from beside the same two written out
//! of it. The same input, then the same picture, the same meaning, and the same words to the
//! program.
//!
//! *Limit*: the key that opens the list shows the help of the option that takes the focus where uwui
//! gives it within the key; the outside one gives it a turn later, by its effect, and shows none.

use std::cell::RefCell;
use std::rc::Rc;
use std::task::Waker;
use std::time::Duration;

use slime_color::LinearColor;
use slime_input::{
    ButtonState, Key as Pressed, KeyCode, KeyEvent, Modifiers, MouseButton, NamedKey,
};
use uwui::action::{Action, ActionKind, Origin};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::shortcuts::Platform;
use uwui::signals::{self, Signals};
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::text::Fonts;
use uwui::time::{FrameShown, Instant};
use uwui::tree::{ChoiceOption, Element, ElementId, LayoutDirection, RootSettings, Ui};
use uwui_e1_widgets::check::check_box;
use uwui_e1_widgets::choice::choice;

const MAIN: TargetId = TargetId::MAIN;

/// What the program gives.
#[derive(Clone)]
struct Given {
    checked: bool,
    options: Vec<ChoiceOption>,
    chosen: usize,
}

struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    outside: bool,
    given: Given,
    at: Instant,
    built: u64,
    /// What the program was told.
    told: Rc<RefCell<Vec<String>>>,
}

impl App {
    fn new(outside: bool, given: Given, scale: f32, direction: LayoutDirection) -> Self {
        let mut fonts = Fonts::new();
        for file in ["NotoSans.ttf", "NotoSansHebrew.ttf"] {
            let path = format!("{}/../uwui/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            fonts
                .register(std::fs::read(path).expect("the test font"))
                .expect("a font");
        }
        let mut ui = Ui::new(fonts);
        ui.check_frames(true);
        ui.set_platform(Platform::Linux);
        let size = [(400.0 * scale) as u32, (300.0 * scale) as u32];
        ui.set_target_size(MAIN, TargetSize::new(size, scale).expect("a size"));
        let settings = RootSettings {
            direction,
            ..RootSettings::on(MAIN)
        };
        let root = ui.add_root("main", settings, |s| s.direction(FlexDirection::Column));
        let mut app = Self {
            ui,
            signals: Signals::new(Waker::noop().clone()),
            root,
            outside,
            given,
            at: Instant::from_nanos(1_000_000_000),
            built: 0,
            told: Rc::default(),
        };
        app.build();
        app.settles();
        for name in ["check", "quality"] {
            let (id, told) = (app.id(name), Rc::clone(&app.told));
            app.signals.enter(|| {
                signals::on_action(id, move |_, action| {
                    if !matches!(action.kind, ActionKind::LayerLeft { .. }) {
                        told.borrow_mut()
                            .push(format!("{name} {:?} {:?}", action.kind, action.origin));
                    }
                });
            });
        }
        app
    }

    fn build(&mut self) {
        self.built += 1;
        let (root, built, outside, given) = (self.root, self.built, self.outside, &self.given);
        let ui = &mut self.ui;
        let fonts = || vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()];
        let gray = |light| LinearColor::rgba(light, light, light, 1.0);
        let dress = |element: Element| {
            element.style(|s| {
                s.align_self(Some(Align::Start))
                    .fonts(fonts())
                    .control_size(17.0)
                    .control_radius(3.0)
                    .track_color(gray(0.2))
                    .fill_color(gray(0.6))
                    .mark_color(gray(0.9))
                    .checked(|s| s.background(gray(0.4)))
            })
        };
        self.signals.enter(|| {
            ui.as_origin(Origin::Program, |ui| {
                ui.build(root, built, |children| {
                    let label = "Shadows of the trees";
                    let check = if outside {
                        check_box(label, given.checked)
                    } else {
                        Element::check_box(label, given.checked)
                    };
                    let narrow =
                        |s: uwui::style::StyleBuilder| s.max_width(Dimension::Pixels(90.0));
                    children.add("check", dress(check).style(narrow), |_| {});
                    if outside {
                        let options = given.options.clone().into();
                        choice(children, "quality", options, given.chosen, dress);
                    } else {
                        let own = Element::choice(given.options.clone(), given.chosen);
                        children.add("quality", dress(own), |_| {});
                    }
                });
            });
        });
    }

    fn settles(&mut self) {
        for _ in 0..4 {
            self.at = self.at + Duration::from_millis(4);
            self.ui
                .set_frame_shown(MAIN, FrameShown::simulated(self.at));
            self.signals.dispatch(&mut self.ui);
            self.signals.update(&mut self.ui, self.at);
            let ui = &mut self.ui;
            self.signals.enter(|| ui.frame(MAIN));
        }
    }

    fn id(&self, name: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{name}"))
            .expect("there")
    }

    /// The options shown, while the list is open.
    fn options(&self) -> Vec<ElementId> {
        let paths = ["choices/options", "main/quality/choices/options"];
        let menu = paths.iter().find_map(|path| self.ui.element_by_path(path));
        menu.map_or(Vec::new(), |menu| self.ui.children(menu).to_vec())
    }

    /// What it shows, means and told: the same for both.
    fn seen(&mut self) -> Vec<String> {
        let ids = [self.id("check"), self.id("quality")];
        let options = self.options();
        let ui = &mut self.ui;
        let mut seen = self.signals.enter(|| {
            let (list, _) = ui.frame(MAIN);
            let mut seen: Vec<String> = list
                .items()
                .iter()
                .map(|item| format!("{:?} {:?}", item.primitive, item.clip))
                .collect();
            for id in ids.iter().chain(&options) {
                let mut meaning = ui.meaning_of(*id).expect("shown");
                meaning.actions.sort_by_key(|action| format!("{action:?}"));
                seen.push(format!("{meaning:?}"));
            }
            seen
        });
        let focus = self.ui.focus();
        let among = ids.iter().chain(&options).position(|&id| Some(id) == focus);
        seen.push(format!("focus {among:?}"));
        seen.append(&mut self.told.borrow_mut());
        seen
    }
}

struct Twins([App; 2]);

impl Twins {
    fn new(given: &Given, scale: f32, direction: LayoutDirection) -> Self {
        let mut twins =
            Self([false, true].map(|outside| App::new(outside, given.clone(), scale, direction)));
        twins.same("first shown");
        twins
    }

    /// Does `act` to both, then compares them; gives what the program was told.
    fn both(&mut self, what: &str, act: impl Fn(&mut App)) -> Vec<String> {
        for app in &mut self.0 {
            act(app);
            app.settles();
        }
        self.same(what)
    }

    fn same(&mut self, what: &str) -> Vec<String> {
        let [own, outside] = self.0.each_mut().map(App::seen);
        for (own, outside) in own.iter().zip(&outside) {
            assert_eq!(own, outside, "{what}");
        }
        assert_eq!(own.len(), outside.len(), "{what}");
        own.into_iter()
            .filter(|line| line.contains("Changed") || line.contains("Committed"))
            .collect()
    }

    fn key(&mut self, key: NamedKey) -> Vec<String> {
        self.both(&format!("{key:?}"), |app| {
            let key = KeyEvent {
                physical: KeyCode::Unidentified,
                logical: Pressed::Named(key),
                text: None,
                state: ButtonState::Pressed,
                repeat: false,
            };
            let ui = &mut app.ui;
            app.signals.caused_by(Origin::Person, || ui.key(&key));
        })
    }

    fn click(&mut self, of: impl Fn(&App) -> ElementId) -> Vec<String> {
        self.both("a click", |app| {
            let rect = app.ui.rect(of(app)).expect("shown");
            let ui = &mut app.ui;
            app.signals.caused_by(Origin::Person, || {
                ui.pointer_moved(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
                ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
                ui.pointer_button(MouseButton::Left, ButtonState::Released);
            });
        })
    }

    fn focus(&mut self, name: &str) {
        self.both("the focus", |app| {
            let id = app.id(name);
            let ui = &mut app.ui;
            app.signals
                .caused_by(Origin::Person, || ui.set_focus(Some(id)));
        });
    }

    fn open(&self) -> bool {
        !self.0[1].options().is_empty()
    }
}

fn given() -> Given {
    let mut options = ["Low", "Medium", "High", "צל עמוק מאוד"]
        .map(ChoiceOption::from)
        .to_vec();
    options[1].disabled = true;
    Given {
        checked: false,
        options,
        chosen: 0,
    }
}

fn each(run: impl Fn(Twins)) {
    for scale in [1.0, 1.25] {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            run(Twins::new(&given(), scale, direction));
        }
    }
}

#[test]
fn a_check_box_is_the_same_out_of_uwui() {
    each(|mut twins| {
        assert_eq!(twins.click(|app| app.id("check")).len(), 2);
        twins.focus("check");
        assert_eq!(twins.key(NamedKey::Space).len(), 2);
        assert_eq!(twins.key(NamedKey::Enter).len(), 2);
        let told = twins.both("an agent's press", |app| {
            let press = Action {
                element: Some(app.id("check")),
                kind: ActionKind::Press,
                origin: Origin::Agent(3),
            };
            let ui = &mut app.ui;
            app.signals.enter(|| ui.act(press));
        });
        assert_eq!(told.len(), 2);
        assert!(told[0].contains("Agent(3)"), "{told:?}");
        // The person's stays until the program gives another.
        for checked in [false, true, true, false] {
            let told = twins.both("given", |app| {
                app.given.checked = checked;
                app.build();
            });
            assert!(told.is_empty());
        }
        twins.both("disabled", |app| {
            let id = app.id("check");
            let mut state = app.ui.state(id).expect("there");
            state.disabled = true;
            app.ui.set_state(id, state);
        });
        assert!(twins.click(|app| app.id("check")).is_empty());
    });
}

#[test]
fn a_list_to_choose_from_is_the_same_out_of_uwui() {
    each(|mut twins| {
        let quality = |app: &App| app.id("quality");
        // By the keys, closed: over the one that is disabled, to both ends.
        twins.focus("quality");
        for (key, told) in [
            (NamedKey::ArrowDown, 2),
            (NamedKey::End, 2),
            (NamedKey::ArrowDown, 0),
            (NamedKey::ArrowUp, 2),
            (NamedKey::Home, 2),
            (NamedKey::ArrowUp, 0),
        ] {
            assert_eq!(twins.key(key).len(), told, "{key:?}");
        }
        // Open: on the chosen one, another chosen, or none.
        for open in [NamedKey::F4, NamedKey::Enter, NamedKey::Space] {
            twins.key(open);
            assert!(twins.open(), "{open:?}");
            twins.key(NamedKey::ArrowDown);
            twins.key(NamedKey::Escape);
            assert!(!twins.open(), "{open:?}");
        }
        twins.both("Alt held", |app| {
            let mut alt = Modifiers::default();
            alt.alt = true;
            app.ui.modifiers(alt);
        });
        twins.key(NamedKey::ArrowDown);
        assert!(twins.open());
        twins.both("Alt let go", |app| {
            app.ui.modifiers(Modifiers::default());
        });
        twins.key(NamedKey::ArrowDown);
        assert_eq!(twins.key(NamedKey::Enter).len(), 2);
        assert!(!twins.open());
        // By the pointer.
        twins.click(quality);
        assert!(twins.open());
        twins.key(NamedKey::ArrowUp);
        twins.click(quality);
        assert!(!twins.open(), "a press on it closes it");
        twins.click(quality);
        assert_eq!(twins.click(|app| app.options()[3]).len(), 2);
        twins.click(quality);
        assert!(twins.click(|app| app.options()[1]).is_empty(), "disabled");
        twins.click(quality);
        // By an agent, by the option's text or its place.
        for (text, told) in [("High", 2), ("0", 2), ("Medium", 0), ("9", 0), ("none", 0)] {
            let told_now = twins.both(text, |app| {
                let id = app.id("quality");
                let ui = &mut app.ui;
                app.signals.enter(|| {
                    ui.as_origin(Origin::Agent(3), |ui| {
                        ui.set_focus(None);
                        ui.set_value(id, text)
                    });
                });
            });
            assert_eq!(told_now.len(), told, "{text}");
        }
        // The program's: again, another, too far, and fewer of them.
        for (chosen, count) in [(0, 4), (3, 4), (9, 4), (9, 1)] {
            let told = twins.both("given", |app| {
                app.given.chosen = chosen;
                app.given.options.truncate(count);
                app.build();
            });
            assert!(told.is_empty());
        }
    });
}
