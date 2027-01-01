//! A pizza to order: three toppings at most.

use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::FlexDirection;
use uwui::text::literal;
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_components::check_box;
use uwui_desktop::{App, Windows};

const TOPPINGS: [&str; 5] = ["Mushrooms", "Olives", "Onions", "Peppers", "Capers"];
const MOST: usize = 3;

/// The program.
#[derive(Default)]
pub struct Program {
    root: Option<ElementId>,
    /// Whether each topping is taken.
    taken: [bool; TOPPINGS.len()],
    /// Moved at each change of what shows.
    revision: u64,
    /// The box of each topping.
    boxes: Vec<ElementId>,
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
            let ActionKind::Changed(FieldValue::Checked(checked)) = action.kind else {
                continue;
            };
            let turned = self
                .boxes
                .iter()
                .position(|each| Some(*each) == action.element);
            let Some(topping) = turned else { continue };
            // A fourth is refused: the box stays unchecked.
            if checked && self.count() == MOST {
                continue;
            }
            self.taken[topping] = checked;
            self.revision += 1;
        }
        self.build(ui);
    }
}

impl Program {
    /// How many toppings are taken.
    fn count(&self) -> usize {
        self.taken.iter().filter(|taken| **taken).count()
    }

    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let (taken, count) = (self.taken, self.count());
        let mut boxes = Vec::new();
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
                for (name, taken) in TOPPINGS.into_iter().zip(taken) {
                    boxes.push(children.add(name, check_box(literal(name), taken), |_| {}));
                }
                let status = Element::label(format!("Toppings: {count} of {MOST}"));
                children.add("status", status, |_| {});
            });
        });
        // None, where the builder did not run: the boxes are those of the last time.
        if !boxes.is_empty() {
            self.boxes = boxes;
        }
    }
}
