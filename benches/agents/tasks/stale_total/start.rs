//! A basket: what each line costs, how many of it, and what the whole comes to.

use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

/// A line of the basket, known by its number.
struct Line {
    number: u64,
    name: &'static str,
    /// What one costs.
    price: u32,
    quantity: u32,
}

/// The program.
pub struct Program {
    root: Option<ElementId>,
    lines: Vec<Line>,
    /// Each line's number, its field and its button.
    elements: Vec<(u64, ElementId, ElementId)>,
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
            root: None,
            lines: lines.collect(),
            elements: Vec::new(),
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
            let Some(element) = action.element else {
                continue;
            };
            let known = |(_, field, remove): &&(u64, ElementId, ElementId)| {
                *field == element || *remove == element
            };
            let Some(&(number, ..)) = self.elements.iter().find(known) else {
                continue;
            };
            match action.kind {
                ActionKind::Committed(FieldValue::Number(quantity)) => {
                    let line = self.lines.iter_mut().find(|line| line.number == number);
                    if let Some(line) = line {
                        line.quantity = quantity.max(0.0) as u32;
                    }
                }
                ActionKind::Press => self.lines.retain(|line| line.number != number),
                _ => {}
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let lines = &self.lines;
        let mut elements = None;
        ui.build(root, lines.len() as u64, |children| {
            let page = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .grow(1.0)
                        .padding(20.0)
                        .row_gap(12.0)
                })
                .class("window");
            children.add("page", page, |children| {
                let mut built = Vec::new();
                for line in lines {
                    let row = Element::container()
                        .style(|s| s.column_gap(8.0).align_items(Align::Center));
                    children.add(line.number, row, |children| {
                        let name = Element::label(format!("{}, {} each", line.name, line.price))
                            .style(|s| s.width(Dimension::Pixels(160.0)));
                        children.add("name", name, |_| {});
                        let quantity = Element::number_field(f64::from(line.quantity), 1.0)
                            .named(format!("Quantity of {}", line.name))
                            .style(|s| s.width(Dimension::Pixels(80.0)));
                        let quantity = children.add("quantity", quantity, |_| {});
                        let remove =
                            Element::button("Remove").named(format!("Remove {}", line.name));
                        let remove = children.add("remove", remove, |_| {});
                        built.push((line.number, quantity, remove));
                    });
                }
                let total: u32 = lines.iter().map(|line| line.price * line.quantity).sum();
                children.add("total", Element::label(format!("Total: {total}")), |_| {});
                elements = Some(built);
            });
        });
        // Nothing, where the builder did not run: the elements are those of the last time.
        if let Some(elements) = elements {
            self.elements = elements;
        }
    }
}
