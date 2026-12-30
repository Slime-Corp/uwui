use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::declaration::{Actions, Declaration};
use uwui::shortcuts::Shortcuts;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, enable, page, row, wide};
use crate::fault;

const KEYS: &str = "version 1\nscope global {\n    Primary+Z undo\n}\n";

#[derive(Clone, PartialEq)]
enum Act {
    Field,
    Add,
    Undo,
    Remove(u64),
}

pub struct Program {
    part: Part<Act>,
    notes: Vec<(u64, String)>,
    /// The notes before each step that is not taken back.
    before: Vec<Vec<(u64, String)>>,
    next: u64,
    typed: String,
    /// Whether a step was taken back.
    undone: bool,
}

impl Default for Program {
    fn default() -> Self {
        let texts = ["Call Ada", "Water the plants", "Read the mail"];
        Self {
            part: Part::default(),
            notes: (0..).zip(texts.map(str::to_owned)).collect(),
            before: Vec::new(),
            next: texts.len() as u64,
            typed: String::new(),
            undone: false,
        }
    }
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        if !fault("the keys do nothing") {
            let undo = Declaration::new("undo", "Undo", "notes").undoes();
            ui.set_actions(Actions::new([undo])?);
            ui.set_shortcuts(&[Shortcuts::from_text("program.keys", KEYS)])?;
        }
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            match (self.part.act(action.element), action.kind) {
                (_, ActionKind::Run(call)) if call.name() == "undo" => self.undo(),
                (Some(Act::Undo), ActionKind::Press) => self.undo(),
                (Some(Act::Field), ActionKind::Committed(FieldValue::Text(text))) => {
                    self.typed = text;
                }
                // As a shortcut that would not leave the field its own.
                (Some(Act::Field), ActionKind::Changed(FieldValue::Text(text)))
                    if text.is_empty() && fault("the keys undo a note from the field too") =>
                {
                    self.undo();
                }
                (Some(Act::Add), ActionKind::Press) => {
                    let text = std::mem::take(&mut self.typed).trim().to_owned();
                    if !text.is_empty() {
                        self.keep();
                        self.notes.push((self.next, text));
                        self.next += 1;
                    } else if fault("an empty addition counts") {
                        self.keep();
                    }
                }
                (Some(Act::Remove(number)), ActionKind::Press) => {
                    self.keep();
                    self.notes.retain(|(each, _)| *each != number);
                }
                _ => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    /// Keeps the notes, before a step changes them.
    fn keep(&mut self) {
        if self.undone && fault("no step is kept after one taken back") {
            return;
        }
        if fault("one step alone is kept") {
            self.before.clear();
        }
        self.before.push(self.notes.clone());
    }

    fn undo(&mut self) {
        let Some(mut before) = self.before.pop() else {
            return;
        };
        if fault("a note comes back at the end") {
            before.sort_by_key(|note| !self.notes.contains(note));
        }
        self.notes = before;
        self.undone = true;
    }

    fn build(&mut self, ui: &mut Ui) {
        let (typed, notes) = (&self.typed, &self.notes);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                children.add("bar", row(), |children| {
                    let field = wide(Element::text_field(typed)).named("New note");
                    acts.push((children.add("field", field, |_| {}), Act::Field));
                    acts.push((
                        children.add("add", Element::button("Add"), |_| {}),
                        Act::Add,
                    ));
                    acts.push((
                        children.add("undo", Element::button("Undo"), |_| {}),
                        Act::Undo,
                    ));
                });
                let count = Element::label(format!("Notes: {}", notes.len()));
                children.add("count", count, |_| {});
                for (number, text) in notes {
                    children.add(*number, row(), |children| {
                        children.add("text", Element::label(text), |_| {});
                        let button = Element::button("Remove").named(format!("Remove {text}"));
                        let button = children.add("remove", button, |_| {});
                        acts.push((button, Act::Remove(*number)));
                    });
                }
            });
        });
        let undo = self.part.doing(|act| *act == Act::Undo);
        let any = !self.before.is_empty() || fault("the button is never disabled");
        enable(ui, undo, any);
    }
}
