use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, page, row};
use crate::fault;

#[derive(Clone)]
enum Act {
    Quantity(u64),
    Remove(u64),
}

struct Line {
    number: u64,
    name: &'static str,
    price: u32,
    quantity: u32,
}

pub struct Program {
    part: Part<Act>,
    lines: Vec<Line>,
}

impl Default for Program {
    fn default() -> Self {
        let lines = [("Bread", 3, 1), ("Cheese", 7, 2), ("Olives", 5, 1)];
        let lines = (0..)
            .zip(lines)
            .map(|(number, (name, price, quantity))| Line {
                number,
                name,
                price,
                quantity,
            });
        Self {
            part: Part::default(),
            lines: lines.collect(),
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
            let things: u32 = self.lines.iter().map(|line| line.quantity).sum();
            match (self.part.act(action.element), action.kind) {
                (
                    Some(Act::Quantity(number)),
                    ActionKind::Committed(FieldValue::Number(quantity)),
                ) => {
                    if let Some(line) = self.lines.iter_mut().find(|line| line.number == number) {
                        line.quantity = quantity.max(0.0) as u32;
                    }
                }
                (Some(Act::Remove(number)), ActionKind::Press) => {
                    self.lines.retain(|line| line.number != number);
                }
                _ => continue,
            }
            let left: u32 = self.lines.iter().map(|line| line.quantity).sum();
            if left != things || !fault("the revision is how many things there are") {
                self.part.changed();
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let lines = &self.lines;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                for line in lines {
                    children.add(line.number, row(), |children| {
                        let name = Element::label(format!("{}, {} each", line.name, line.price));
                        children.add("name", name, |_| {});
                        let quantity = Element::number_field(f64::from(line.quantity), 1.0)
                            .named(format!("Quantity of {}", line.name));
                        let quantity = children.add("quantity", quantity, |_| {});
                        acts.push((quantity, Act::Quantity(line.number)));
                        let remove =
                            Element::button("Remove").named(format!("Remove {}", line.name));
                        let remove = children.add("remove", remove, |_| {});
                        acts.push((remove, Act::Remove(line.number)));
                    });
                }
                let total: u32 = lines.iter().map(|line| line.price * line.quantity).sum();
                children.add("total", Element::label(format!("Total: {total}")), |_| {});
            });
        });
    }
}
