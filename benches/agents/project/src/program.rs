//! The program: what it holds, what it shows, and what it does of the person's acts.

use std::error::Error;

use uwui::host::TargetId;
use uwui::style::FlexDirection;
use uwui::tree::{ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// The program.
#[derive(Default)]
pub struct Program {
    root: Option<ElementId>,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.root = Some(ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        }));
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for _action in ui.take_actions() {}
    }
}
