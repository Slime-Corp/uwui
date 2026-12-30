//! A small editor of one text, which the person saves.

use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// The program.
pub struct Program {
    root: Option<ElementId>,
    /// The text as it was last saved.
    saved: String,
    /// The text as it is.
    text: String,
    /// Moved at each change of what shows.
    revision: u64,
    /// The field and the button that saves.
    elements: Option<(ElementId, ElementId)>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            root: None,
            saved: "Hello".to_owned(),
            text: "Hello".to_owned(),
            revision: 0,
            elements: None,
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
            let Some(((text, save), element)) = self.elements.zip(action.element) else {
                continue;
            };
            match action.kind {
                ActionKind::Committed(FieldValue::Text(written)) if element == text => {
                    self.text = written;
                }
                ActionKind::Press if element == save => self.saved.clone_from(&self.text),
                _ => continue,
            }
            self.revision += 1;
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let (text, saved) = (&self.text, &self.saved);
        let mut elements = None;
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
                let field = Element::text_area(text).named("Text").style(|s| {
                    s.width(Dimension::Pixels(500.0))
                        .height(Dimension::Pixels(300.0))
                });
                let field = children.add("text", field, |_| {});
                let row =
                    Element::container().style(|s| s.column_gap(8.0).align_items(Align::Center));
                children.add("bar", row, |children| {
                    let save = children.add("save", Element::button("Save"), |_| {});
                    let state = if text == saved { "Saved" } else { "Not saved" };
                    children.add("state", Element::label(state), |_| {});
                    elements = Some((field, save));
                });
            });
        });
        // Nothing, where the builder did not run: the elements are those of the last time.
        self.elements = elements.or(self.elements);
    }
}
