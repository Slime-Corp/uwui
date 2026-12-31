//! The check box of this crate beside the one that the core still holds: the same input, then the same
//! picture, the same meaning, the same words to the program.

use uwui::action::{Action, ActionKind, Origin};
use uwui::color::Color;
use uwui::host::{Person, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::text::Fonts;
use uwui::theme::StyleSheet;
use uwui::tree::{Element, ElementId, LayoutDirection, RootSettings, Ui};
use uwui_components::check_box;

const MAIN: TargetId = TargetId::MAIN;

struct App {
    ui: Ui,
    root: ElementId,
    outside: bool,
    checked: bool,
    label: &'static str,
    built: u64,
}

impl App {
    fn new(outside: bool, icons: bool, scale: f32, direction: LayoutDirection) -> Self {
        let mut fonts = Fonts::new();
        for file in ["NotoSans.ttf", "NotoSansHebrew.ttf"] {
            let path = format!("{}/../uwui/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            let font = std::fs::read(path).expect("the tests' font");
            fonts.register(font).expect("a font");
        }
        let mut ui = Ui::new(fonts);
        ui.check_behaviours(true);
        if icons {
            let sheet = "everything { select; icons font=\"Noto Sans\" tick=\"x\"; }\n";
            ui.set_style(&[StyleSheet::from_text("icons", sheet)], &[])
                .expect("a sheet");
        }
        let size = [(400.0 * scale) as u32, (300.0 * scale) as u32];
        ui.set_target_size(MAIN, TargetSize::new(size, scale).expect("a size"));
        let settings = RootSettings::on(MAIN).direction(direction);
        let root = ui.add_root("main", settings, |s| s.direction(FlexDirection::Column));
        let mut app = Self {
            ui,
            root,
            outside,
            checked: false,
            label: "Shadows of the trees",
            built: 0,
        };
        app.build();
        app
    }

    fn build(&mut self) {
        self.built += 1;
        let gray = |light| Color::linear(light, light, light);
        let (label, checked) = (self.label, self.checked);
        let element = if self.outside {
            check_box(label, checked)
        } else {
            Element::check_box(label, checked)
        };
        let element = element.style(|s| {
            s.align_self(Some(Align::Start))
                .max_width(Dimension::Pixels(90.0))
                .fonts(vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()])
                .control_size(17.0)
                .control_radius(3.0)
                .track_color(gray(0.2))
                .fill_color(gray(0.6))
                .mark_color(gray(0.9))
                .checked(|s| s.background(gray(0.4)))
        });
        self.ui.as_origin(Origin::Program, |ui| {
            ui.build(self.root, self.built, |children| {
                children.add("above", Element::container(), |_| {});
                children.add("check", element, |_| {});
            });
        });
        self.ui.frame(MAIN);
    }

    fn check(&self) -> ElementId {
        self.ui.element_by_path("main/check").expect("there")
    }

    /// What it shows, means and told.
    fn seen(&mut self) -> Vec<String> {
        let check = self.check();
        let (list, stats) = self.ui.frame(MAIN);
        let items = list.items();
        let mut seen: Vec<String> = items
            .map(|item| format!("{:?} {:?}", item.primitive, item.clip))
            .collect();
        seen.push(format!("{:?}", self.ui.meaning_of(check)));
        seen.push(format!("focus {}", self.ui.focus() == Some(check)));
        seen.push(format!("painted {}", stats.painted));
        let actions = self.ui.take_actions().into_iter();
        seen.extend(actions.map(|action| format!("told {action:?}")));
        seen
    }
}

struct Twins([App; 2]);

impl Twins {
    /// Does `act` to both, then compares them; gives how many actions the program was told.
    fn both(&mut self, what: &str, act: impl Fn(&mut App)) -> usize {
        let [core, outside] = self.0.each_mut().map(|app| {
            act(app);
            app.seen()
        });
        for (core, outside) in core.iter().zip(&outside) {
            assert_eq!(core, outside, "{what}");
        }
        assert_eq!(core.len(), outside.len(), "{what}");
        core.iter().filter(|line| line.starts_with("told")).count()
    }

    fn key(&mut self, key: NamedKey) -> usize {
        self.both(&format!("{key:?}"), |app| {
            let key = KeyEvent::new(KeyCode::Unidentified, Key::Named(key), ButtonState::Pressed);
            app.ui.key(&key);
        })
    }

    fn click(&mut self) -> usize {
        self.both("a click", |app| {
            let rect = app.ui.rect(app.check()).expect("shown");
            app.ui
                .pointer_moved(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
            app.ui
                .pointer_button(MouseButton::Left, ButtonState::Pressed);
            app.ui
                .pointer_button(MouseButton::Left, ButtonState::Released);
        })
    }
}

#[test]
fn a_check_box_is_the_same_out_of_the_core() {
    for scale in [1.0, 1.25, 1.5] {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            let new = |outside| App::new(outside, scale != 1.0, scale, direction);
            let mut twins = Twins([false, true].map(new));
            twins.both("first shown", |_| {});
            assert_eq!(twins.click(), 2);
            twins.both("the focus", |app| {
                let check = app.check();
                app.ui.set_focus(Some(check));
            });
            assert_eq!(twins.key(NamedKey::Space), 2);
            assert_eq!(twins.key(NamedKey::Enter), 2);
            let told = twins.both("an agent's press", |app| {
                let press = Action::new(Some(app.check()), ActionKind::Press, Origin::Agent(3));
                app.ui.act(press);
            });
            assert_eq!(told, 2);
            // The person's stays until the program gives another.
            assert_eq!(twins.click(), 2);
            for checked in [false, true, true, false] {
                let told = twins.both("given", |app| {
                    app.checked = checked;
                    app.build();
                });
                assert_eq!(told, 0);
            }
            for label in ["צל של העצים", "", "Shadows"] {
                twins.both("another label", |app| {
                    app.label = label;
                    app.build();
                });
            }
            twins.both("disabled", |app| {
                let check = app.check();
                let mut state = app.ui.state(check).expect("there");
                state.disabled = true;
                app.ui.set_state(check, state);
            });
            assert_eq!(twins.click(), 0);
        }
    }
}
