use std::error::Error;

use uwui::action::{ActionKind, Intent};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection, Justify};
use uwui::tree::{Element, ElementId, Role, RootSettings, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, page, row};
use crate::fault;

#[derive(Clone, PartialEq)]
enum Act {
    Ask(String),
    Cancel,
    Delete(String),
}

pub struct Program {
    part: Part<Act>,
    files: Vec<String>,
    dialog: Option<(ElementId, Part<Act>)>,
    /// The first file asked about.
    first: Option<String>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            files: ["Report.txt", "Photo.png", "Song.ogg"]
                .map(str::to_owned)
                .into(),
            dialog: None,
            first: None,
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
            let answer = self
                .dialog
                .as_ref()
                .and_then(|(_, part)| part.act(action.element));
            match (self.part.act(action.element).or(answer), action.kind) {
                (Some(Act::Ask(file)), ActionKind::Press) => {
                    if fault("the file goes as it is asked about") {
                        self.files.retain(|each| *each != file);
                        self.part.changed();
                    }
                    self.ask(ui, file);
                }
                (Some(Act::Cancel), ActionKind::Press) => self.close(ui),
                (_, ActionKind::Intent(Intent::Cancel)) if !fault("Escape does nothing") => {
                    self.close(ui);
                }
                (Some(Act::Delete(file)), ActionKind::Press) => {
                    self.files.retain(|each| *each != file);
                    self.part.changed();
                    if !fault("the dialog stays once answered") {
                        self.close(ui);
                    }
                }
                _ => {}
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn ask(&mut self, ui: &mut Ui, file: String) {
        let first = self.first.get_or_insert_with(|| file.clone()).clone();
        let file = if fault("the dialog keeps what it asked first") {
            first
        } else {
            file
        };
        let settings = RootSettings::on(TargetId::MAIN);
        let settings = if fault("the dialog is not modal") {
            settings
        } else {
            settings.modal()
        };
        let root = ui.add_root("dialog", settings, |s| {
            s.justify(Justify::Center).align_items(Align::Center)
        });
        let mut part = Part::of(root);
        part.build(ui, |children, acts| {
            let dialog = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .width(Dimension::Pixels(320.0))
                        .padding(20.0)
                        .row_gap(12.0)
                })
                .class("panel")
                .role(Role::Dialog)
                .named(format!("Delete {file}?"));
            children.add("dialog", dialog, |children| {
                let title = Element::label(format!("Delete {file}?"));
                children.add("title", title, |_| {});
                children.add("text", Element::label("This cannot be undone."), |_| {});
                children.add("answers", row(), |children| {
                    let mut answers = [("Cancel", Act::Cancel), ("Delete", Act::Delete(file))];
                    if fault("Delete comes first") {
                        answers.reverse();
                    }
                    for (name, act) in answers {
                        acts.push((children.add(name, Element::button(name), |_| {}), act));
                    }
                });
            });
        });
        self.dialog = Some((root, part));
    }

    fn close(&mut self, ui: &mut Ui) {
        if let Some((root, _)) = self.dialog.take() {
            ui.remove(root);
        }
    }

    fn build(&mut self, ui: &mut Ui) {
        let files = &self.files;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let count = match files.len() {
                    1 => "1 file".to_owned(),
                    count => format!("{count} files"),
                };
                children.add("count", Element::label(count), |_| {});
                for file in files {
                    children.add(file.as_str(), row(), |children| {
                        children.add("name", Element::label(file), |_| {});
                        let button = Element::button("Delete").named(format!("Delete {file}"));
                        let button = children.add("delete", button, |_| {});
                        acts.push((button, Act::Ask(file.clone())));
                    });
                }
            });
        });
    }
}
