//! What a stall sold today: a line for each fruit, with a button that counts one more.

use std::error::Error;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, RootSettings, Ui};
use uwui_desktop::{App, Windows};

const FRUITS: [&str; 3] = ["Apples", "Pears", "Plums"];

/// The program.
#[derive(Default)]
pub struct Program {
    root: Option<ElementId>,
    sold: [u32; 3],
    /// Moved at each change of what shows.
    revision: u64,
    /// The button of each fruit.
    more: Option<[ElementId; 3]>,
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
            let (ActionKind::Press, Some(more)) = (action.kind, self.more) else {
                continue;
            };
            let pressed = more
                .iter()
                .position(|button| Some(*button) == action.element);
            if let Some(fruit) = pressed {
                self.sold[fruit] += 1;
                self.revision += 1;
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let Some(root) = self.root else { return };
        let sold = self.sold;
        let mut more = None;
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
                more = Some(std::array::from_fn(|fruit| {
                    let name = FRUITS[fruit];
                    let mut button = None;
                    let row = Element::container()
                        .style(|s| s.column_gap(8.0).align_items(Align::Center));
                    children.add(name, row, |children| {
                        let count = Element::label(format!("{name}: {}", sold[fruit]))
                            .style(|s| s.width(Dimension::Pixels(120.0)));
                        children.add("count", count, |_| {});
                        let more = Element::button("+").named(format!("More {name}"));
                        button = Some(children.add("more", more, |_| {}));
                    });
                    button.expect("the row's children are added at once")
                }));
            });
        });
        // Nothing, where the builder did not run: the buttons are those of the last time.
        self.more = more.or(self.more);
    }
}
