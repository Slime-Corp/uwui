//! Notes: a field to write one, and the list of those written, each with a button that removes it.

use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// A note, known by its number.
struct Note {
    number: u64,
    text: String,
}

/// The program.
pub struct Program {
    root: Option<ElementId>,
    notes: Vec<Note>,
    /// The number of the next note.
    next: u64,
    /// What the field holds.
    typed: String,
    /// Moved at each change of what shows.
    revision: u64,
    buttons: Option<Buttons>,
}

/// The elements whose actions the program reads.
struct Buttons {
    field: ElementId,
    add: ElementId,
    /// Each note's number and its button.
    remove: Vec<(u64, ElementId)>,
}

impl Default for Program {
    fn default() -> Self {
        let texts = ["Call Ada", "Water the plants", "Read the mail"];
        let notes = (0..).zip(texts).map(|(number, text)| Note {
            number,
            text: text.to_owned(),
        });
        Self {
            root: None,
            notes: notes.collect(),
            next: texts.len() as u64,
            typed: String::new(),
            revision: 0,
            buttons: None,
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
            let Some((buttons, element)) = self.buttons.as_ref().zip(action.element) else {
                continue;
            };
            match action.kind {
                ActionKind::Committed(FieldValue::Text(text)) if element == buttons.field => {
                    self.typed = text;
                }
                ActionKind::Press if element == buttons.add => self.add(),
                ActionKind::Press => {
                    let pressed = buttons.remove.iter().find(|(_, button)| *button == element);
                    if let Some(&(number, _)) = pressed {
                        self.notes.retain(|note| note.number != number);
                    }
                }
                _ => continue,
            }
            self.revision += 1;
        }
        self.build(ui);
    }
}

impl Program {
    /// Adds what the field holds, and empties it.
    fn add(&mut self) {
        let text = std::mem::take(&mut self.typed).trim().to_owned();
        if !text.is_empty() {
            self.notes.push(Note {
                number: self.next,
                text,
            });
            self.next += 1;
        }
    }

    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let (typed, notes) = (&self.typed, &self.notes);
        let mut built = None;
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
                let row =
                    || Element::container().style(|s| s.column_gap(8.0).align_items(Align::Center));
                let (mut field, mut add, mut remove) = (None, None, Vec::new());
                children.add("bar", row(), |children| {
                    let text = Element::text_field(typed)
                        .named("New note")
                        .style(|s| s.width(Dimension::Pixels(260.0)));
                    field = Some(children.add("field", text, |_| {}));
                    add = Some(children.add("add", Element::button("Add"), |_| {}));
                });
                let count = Element::label(format!("Notes: {}", notes.len()));
                children.add("count", count, |_| {});
                for note in notes {
                    children.add(note.number, row(), |children| {
                        children.add("text", Element::label(&note.text), |_| {});
                        let button =
                            Element::button("Remove").named(format!("Remove {}", note.text));
                        remove.push((note.number, children.add("remove", button, |_| {})));
                    });
                }
                built = field
                    .zip(add)
                    .map(|(field, add)| Buttons { field, add, remove });
            });
        });
        // Nothing, where the builder did not run: the buttons are those of the last time.
        if built.is_some() {
            self.buttons = built;
        }
    }
}
