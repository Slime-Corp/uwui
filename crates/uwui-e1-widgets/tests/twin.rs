//! uwui's own field and the one written out of it, side by side: the same input, then the same
//! picture and the same meaning.

use slime_input::{ButtonState, Ime, Key, KeyCode, KeyEvent, Modifiers, MouseButton, NamedKey};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::shortcuts::Platform;
use uwui::style::{Dimension, StyleBuilder};
use uwui::text::Fonts;
use uwui::tree::{Element, ElementId, LayoutDirection, RootSettings, Ui, Units};
use uwui_e1_widgets::field::Field;

struct Twins {
    uis: [Ui; 2],
    ids: [ElementId; 2],
    step: usize,
    /// Where each last told its caret.
    carets: [Option<uwui::Rect>; 2],
}

/// `shown`, its numbers to a hundredth: a place added in another order differs in its last bits.
fn rounded(shown: &str) -> String {
    let mut out = String::new();
    let mut number = String::new();
    for character in shown.chars().chain([' ']) {
        if character.is_ascii_digit() || character == '.' || character == '-' {
            number.push(character);
            continue;
        }
        match number.parse::<f64>() {
            Ok(value) if number.contains('.') => out += &format!("{:.2}", value + 1e-4),
            _ => out += &number,
        }
        number.clear();
        out.push(character);
    }
    out
}

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    for file in ["NotoSans.ttf", "NotoSansHebrew.ttf"] {
        let path = format!("{}/../uwui/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        fonts
            .register(std::fs::read(path).expect("the test font"))
            .expect("a font");
    }
    fonts
}

fn style(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(120.0))
        .fonts(vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()])
}

impl Twins {
    fn new(elements: [Element; 2], scale: f32, direction: LayoutDirection) -> Self {
        let mut ids = Vec::new();
        let uis = elements.map(|element| {
            let mut ui = Ui::new(fonts());
            ui.check_frames(true);
            ui.set_platform(Platform::Linux);
            let size = TargetSize::new([400, 300], scale).expect("a size");
            ui.set_target_size(TargetId::MAIN, size);
            let settings = RootSettings {
                direction,
                modal: false,
                target: TargetId::MAIN,
                person: false,
                seat: uwui::host::Seat::FIRST,
            };
            let root = ui.add_root("main", settings, |s| {
                s.align_items(uwui::style::Align::Start)
            });
            ui.build(root, 0, |children| {
                ids.push(children.add("field", element.style(style), |_| {}));
            });
            ui
        });
        let mut twins = Self {
            uis,
            ids: ids.try_into().expect("two"),
            step: 0,
            carets: [None; 2],
        };
        twins.same();
        twins
    }

    /// Does `act` to both, then compares what they draw and mean.
    fn both(&mut self, act: impl Fn(&mut Ui, ElementId)) {
        for (ui, id) in self.uis.iter_mut().zip(self.ids) {
            act(ui, id);
        }
        self.same();
    }

    fn key(&mut self, modifiers: Modifiers, logical: Key, text: Option<&str>) {
        let event = KeyEvent {
            physical: KeyCode::Unidentified,
            logical,
            text: text.map(str::to_owned),
            state: ButtonState::Pressed,
            repeat: false,
        };
        self.both(|ui, _| {
            ui.modifiers(modifiers);
            ui.key(&event);
            ui.modifiers(Modifiers::default());
        });
    }

    fn typed(&mut self, text: &str) {
        for character in text.chars() {
            let character = character.to_string();
            self.key(
                Modifiers::default(),
                Key::Character(character.clone()),
                Some(&character),
            );
        }
    }

    fn named(&mut self, key: NamedKey) {
        self.key(Modifiers::default(), Key::Named(key), None);
    }

    fn same(&mut self) {
        self.step += 1;
        let step = self.step;
        let seen = std::array::from_fn::<_, 2, _>(|at| {
            let (ui, id) = (&mut self.uis[at], self.ids[at]);
            let (list, _) = ui.frame(TargetId::MAIN);
            let drawn: Vec<_> = list
                .items()
                .iter()
                .map(|item| (item.primitive.clone(), item.clip))
                .collect();
            let mut meaning = ui.meaning_of(id).expect("shown");
            // Giving up what was typed, which uwui's field cannot do.
            let own = uwui::tree::ElementAction::Own("revert");
            meaning.actions.retain(|action| *action != own);
            let mut outputs = ui.outputs(TargetId::MAIN);
            outputs.cursor = None;
            self.carets[at] = outputs.input_area.take().or(self.carets[at]);
            let runs = ui.field_runs(id).map(|mut runs| {
                runs.runs.iter_mut().for_each(|run| run.number = 0);
                runs
            });
            assert!(!ui.needs_frame(TargetId::MAIN), "still at step {step}");
            (
                rounded(&format!("{drawn:?}")),
                format!("{meaning:?}"),
                rounded(&format!("{outputs:?} {:?}", self.carets[at])),
                rounded(&format!("{runs:?}")),
                ui.take_actions()
                    .into_iter()
                    .map(|action| action.kind)
                    .collect::<Vec<_>>(),
            )
        });
        let [own, foreign] = seen;
        assert_eq!(own.0, foreign.0, "the picture at step {step}");
        assert_eq!(own.1, foreign.1, "the meaning at step {step}");
        assert_eq!(own.2, foreign.2, "what the host is told at step {step}");
        assert_eq!(own.3, foreign.3, "the runs at step {step}");
        assert_eq!(own.4, foreign.4, "the actions at step {step}");
    }

    /// Everything that a field goes through.
    fn exercise(&mut self) {
        let mut shift = Modifiers::default();
        shift.shift = true;
        let mut control = Modifiers::default();
        control.control = true;
        self.both(|ui, id| ui.set_focus(Some(id)));
        self.typed("12 a longer text than the field");
        self.named(NamedKey::Home);
        self.key(shift, Key::Named(NamedKey::End), None);
        self.key(control, Key::Named(NamedKey::ArrowLeft), None);
        self.key(shift, Key::Named(NamedKey::ArrowLeft), None);
        self.named(NamedKey::Backspace);
        self.named(NamedKey::Enter);
        self.key(control, Key::Character("z".to_owned()), None);
        for (x, state) in [
            (30.0, ButtonState::Pressed),
            (90.0, ButtonState::Pressed),
            (90.0, ButtonState::Released),
        ] {
            self.both(|ui, _| {
                ui.pointer_moved(x, 12.0);
                if x < 50.0 || state == ButtonState::Released {
                    ui.pointer_button(MouseButton::Left, state);
                }
            });
        }
        self.both(|ui, _| {
            ui.ime(&Ime::Preedit {
                text: "にほん".to_owned(),
                cursor: Some((3, 6)),
            });
        });
        self.both(|ui, _| {
            ui.ime(&Ime::Preedit {
                text: "にほん".to_owned(),
                cursor: None,
            });
        });
        self.both(|ui, _| {
            ui.ime(&Ime::Commit("日本".to_owned()));
        });
        self.key(control, Key::Character("a".to_owned()), None);
        self.named(NamedKey::Delete);
        self.both(|ui, id| {
            ui.set_value(id, "42");
        });
        // The mark that empties a field of search, or its end.
        self.both(|ui, _| {
            ui.pointer_moved(112.0, 12.0);
            ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
            ui.pointer_button(MouseButton::Left, ButtonState::Released);
        });
        self.typed("7");
        self.both(|ui, _| ui.set_focus(None));
    }
}

fn exercised(own: impl Fn() -> Element, foreign: impl Fn() -> Element) {
    for scale in [1.0, 1.5] {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            Twins::new([own(), foreign()], scale, direction).exercise();
        }
    }
}

#[test]
fn a_field_of_text_written_out_of_uwui_draws_and_means_as_its_own() {
    exercised(
        || Element::text_field("given").placeholder("Type"),
        || Field::text("given").placeholder("Type").into(),
    );
    exercised(
        || Element::text_field("שלום עולם"),
        || Field::text("שלום עולם").into(),
    );
}

/// As tall as two lines: one that grows with its text scrolls by the height that it had, uwui's
/// own until its next edit, which the foreign one does not.
fn tall(element: Element) -> Element {
    element.style(|s| s.height(Dimension::Pixels(40.0)))
}

#[test]
fn a_field_of_several_lines_does() {
    exercised(
        || tall(Element::text_area("several lines\nof text, broken")),
        || tall(Field::area("several lines\nof text, broken").into()),
    );
}

#[test]
fn a_field_of_search_does() {
    exercised(
        || Element::search_field("find"),
        || Field::search("find").into(),
    );
}

#[test]
fn a_secret_does() {
    exercised(
        || Element::secret_field("hunter"),
        || Field::secret("hunter").into(),
    );
}

#[test]
fn a_number_with_its_prefix_and_its_unit_does() {
    exercised(
        || {
            Element::number_field(1.5, 0.1)
                .prefix("X")
                .units(Units::Length)
        },
        || {
            Field::number(1.5, 0.1)
                .prefix("X")
                .units(Units::Length)
                .into()
        },
    );
}
