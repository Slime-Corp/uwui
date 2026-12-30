//! The files of a folder, each with a button that deletes it.

use std::error::Error;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::{Align, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// The program.
pub struct Program {
    root: Option<ElementId>,
    files: Vec<String>,
    /// Moved at each change of what shows.
    revision: u64,
    /// Each file's button, and the file's name.
    deletes: Vec<(ElementId, String)>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            root: None,
            files: ["Report.txt", "Photo.png", "Song.ogg"]
                .map(str::to_owned)
                .into(),
            revision: 0,
            deletes: Vec::new(),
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
            if action.kind != ActionKind::Press {
                continue;
            }
            let pressed = self
                .deletes
                .iter()
                .find(|(button, _)| Some(*button) == action.element);
            if let Some((_, name)) = pressed.cloned() {
                self.files.retain(|file| *file != name);
                self.revision += 1;
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let files = &self.files;
        let mut deletes = None;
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
                let count = match files.len() {
                    1 => "1 file".to_owned(),
                    count => format!("{count} files"),
                };
                children.add("count", Element::label(count), |_| {});
                let deletes = deletes.insert(Vec::new());
                for file in files {
                    let row = Element::container()
                        .style(|s| s.column_gap(8.0).align_items(Align::Center));
                    children.add(file.as_str(), row, |children| {
                        children.add("name", Element::label(file), |_| {});
                        let button = Element::button("Delete").named(format!("Delete {file}"));
                        let button = children.add("delete", button, |_| {});
                        deletes.push((button, file.clone()));
                    });
                }
            });
        });
        // Nothing, where the builder did not run: the buttons are those of the last time.
        if let Some(deletes) = deletes {
            self.deletes = deletes;
        }
    }
}
