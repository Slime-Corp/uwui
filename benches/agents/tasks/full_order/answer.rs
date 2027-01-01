use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::text::literal;
use uwui::tree::{Element, Ui};
use uwui_components::check_box;
use uwui_desktop::{App, Windows};

use crate::common::{Part, enable, page};
use crate::fault;

const TOPPINGS: [&str; 5] = ["Mushrooms", "Olives", "Onions", "Peppers", "Capers"];

#[derive(Default)]
pub struct Program {
    part: Part<usize>,
    taken: [bool; TOPPINGS.len()],
    refused: bool,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let ActionKind::Changed(FieldValue::Checked(checked)) = action.kind else {
                continue;
            };
            let Some(topping) = self.part.act(action.element) else {
                continue;
            };
            self.part.changed();
            if !checked || self.count() < 3 {
                self.taken[topping] = checked;
                continue;
            }
            // Built unchecked again, the box would keep what the person did: the program gives it
            // the value that it had already.
            let left = fault("the refused box is given unchecked again, as it was")
                || (self.refused && fault("the first refusal alone is mended"));
            self.refused = true;
            if let Some(element) = action.element
                && !left
            {
                let state = ui.state(element).unwrap_or_default();
                ui.set_state(element, state.checked(false));
            }
        }
        self.build(ui);
        if fault("the other boxes are disabled at three") {
            for (topping, taken) in self.taken.into_iter().enumerate() {
                let element = self.part.doing(|each| *each == topping);
                enable(ui, element, taken || self.count() < 3);
            }
        }
    }
}

impl Program {
    fn count(&self) -> usize {
        self.taken.iter().filter(|taken| **taken).count()
    }

    fn build(&mut self, ui: &mut Ui) {
        let (taken, count) = (self.taken, self.count());
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                for (topping, name) in TOPPINGS.into_iter().enumerate() {
                    let check = check_box(literal(name), taken[topping]);
                    acts.push((children.add(name, check, |_| {}), topping));
                }
                let status = Element::label(format!("Toppings: {count} of 3"));
                children.add("status", status, |_| {});
            });
        });
    }
}
