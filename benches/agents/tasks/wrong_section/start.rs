//! Questions, each a section that opens on its answer, and a button that drops the first one, once read.

use std::error::Error;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::FlexDirection;
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// The program.
pub struct Program {
    root: Option<ElementId>,
    /// Each question and its answer.
    questions: Vec<(&'static str, &'static str)>,
    /// Moved at each change of what shows.
    revision: u64,
    drop_first: Option<ElementId>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            root: None,
            questions: vec![
                ("How do I pay?", "By card, or in cash at the desk."),
                ("When do you open?", "Every day at nine."),
                ("Where do I park?", "Behind the station."),
                ("May I bring my dog?", "On a leash, yes."),
            ],
            revision: 0,
            drop_first: None,
        }
    }
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.root = Some(ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        }));
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let pressed = action.kind == ActionKind::Press && action.element == self.drop_first;
            if pressed && !self.questions.is_empty() {
                self.questions.remove(0);
                self.revision += 1;
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let questions = &self.questions;
        let mut drop_first = None;
        ui.build(root, self.revision, |children| {
            let page = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .grow(1.0)
                        .padding(20.0)
                        .row_gap(12.0)
                })
                .class("window");
            children.add("page", page, |children| {
                let button = Element::button("Drop the first question");
                drop_first = Some(children.add("drop", button, |_| {}));
                let count = Element::label(format!("Questions: {}", questions.len()));
                children.add("count", count, |_| {});
                for (place, (question, answer)) in questions.iter().enumerate() {
                    children.add(
                        place as u64,
                        Element::section(*question, false),
                        |children| {
                            children.add("answer", Element::label(*answer), |_| {});
                        },
                    );
                }
            });
        });
        // Nothing, where the builder did not run: the button is that of the last time.
        self.drop_first = drop_first.or(self.drop_first);
    }
}
