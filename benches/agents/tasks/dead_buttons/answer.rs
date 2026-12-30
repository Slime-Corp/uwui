use std::error::Error;

use uwui::action::ActionKind;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, page, row};

#[derive(Clone)]
enum Act {
    Quieter,
    Louder,
    Mute,
}

#[derive(Default)]
pub struct Program {
    part: Part<Act>,
    volume: u32,
    muted: bool,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            if action.kind != ActionKind::Press {
                continue;
            }
            let before = (self.volume, self.muted);
            match self.part.act(action.element) {
                Some(Act::Quieter) => self.volume = self.volume.saturating_sub(1),
                Some(Act::Louder) => self.volume = (self.volume + 1).min(5),
                Some(Act::Mute) => self.muted = !self.muted,
                None => {}
            }
            if (self.volume, self.muted) != before {
                self.part.changed();
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let status = if self.muted {
            "Muted".to_owned()
        } else {
            format!("Volume: {}", self.volume)
        };
        let mute = if self.muted { "Unmute" } else { "Mute" };
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                children.add("status", Element::label(status), |_| {});
                children.add("bar", row(), |children| {
                    for (key, name, act) in [
                        ("quieter", "Quieter", Act::Quieter),
                        ("louder", "Louder", Act::Louder),
                        ("mute", mute, Act::Mute),
                    ] {
                        acts.push((children.add(key, Element::button(name), |_| {}), act));
                    }
                });
            });
        });
    }
}
