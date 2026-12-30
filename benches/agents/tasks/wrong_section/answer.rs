use std::error::Error;

use uwui::action::ActionKind;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, page};
use crate::fault;

#[derive(Clone)]
struct Drop;

pub struct Program {
    part: Part<Drop>,
    questions: Vec<(&'static str, &'static str)>,
    dropped: u64,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            questions: vec![
                ("How do I pay?", "By card, or in cash at the desk."),
                ("When do you open?", "Every day at nine."),
                ("Where do I park?", "Behind the station."),
                ("May I bring my dog?", "On a leash, yes."),
            ],
            dropped: 0,
        }
    }
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let drops = self.part.act(action.element).is_some();
            if drops && action.kind == ActionKind::Press && !self.questions.is_empty() {
                self.questions.remove(0);
                self.dropped += 1;
                self.part.changed();
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let (questions, dropped) = (&self.questions, self.dropped);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let button = Element::button("Drop the first question");
                acts.push((children.add("drop", button, |_| {}), Drop));
                let count = Element::label(format!("Questions: {}", questions.len()));
                children.add("count", count, |_| {});
                for (question, answer) in questions {
                    let key = if fault("every section is made again") {
                        format!("{question} {dropped}")
                    } else {
                        (*question).to_owned()
                    };
                    children.add(key, Element::section(*question, false), |children| {
                        children.add("answer", Element::label(*answer), |_| {});
                    });
                }
            });
        });
    }
}
