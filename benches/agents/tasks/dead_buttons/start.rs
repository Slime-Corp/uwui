//! The volume of a radio, from 0 to 5, and whether it is muted.

use std::error::Error;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::{Align, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

const LOUDEST: u32 = 5;

/// The program.
#[derive(Default)]
pub struct Program {
    root: Option<ElementId>,
    volume: u32,
    muted: bool,
    /// Moved at each change of what shows.
    revision: u64,
    buttons: Buttons,
}

/// The elements whose actions the program reads.
#[derive(Default)]
struct Buttons {
    quieter: Option<ElementId>,
    louder: Option<ElementId>,
    mute: Option<ElementId>,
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
            let before = (self.volume, self.muted);
            if action.element == self.buttons.louder {
                self.volume = (self.volume + 1).min(LOUDEST);
            } else if action.element == self.buttons.quieter {
                self.volume = self.volume.saturating_sub(1);
            } else if action.element == self.buttons.mute {
                self.muted = !self.muted;
            }
            if (self.volume, self.muted) != before {
                self.revision += 1;
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let (volume, muted) = (self.volume, self.muted);
        let mut buttons = Buttons::default();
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
                let status = if muted {
                    "Muted".to_owned()
                } else {
                    format!("Volume: {volume}")
                };
                children.add("status", Element::label(status), |_| {});
                let row =
                    Element::container().style(|s| s.column_gap(8.0).align_items(Align::Center));
                children.add("bar", row, |children| {
                    buttons.quieter =
                        Some(children.add("quieter", Element::button("Quieter"), |_| {}));
                    buttons.louder =
                        Some(children.add("louder", Element::button("Louder"), |_| {}));
                    let mute = Element::button(if muted { "Unmute" } else { "Mute" });
                    buttons.mute = Some(children.add("mute", mute, |_| {}));
                });
            });
        });
        self.buttons = buttons;
    }
}
