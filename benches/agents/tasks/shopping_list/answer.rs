use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension};
use uwui::text::literal;
use uwui::tree::{Element, ElementId, Ui};
use uwui_components::check_box;
use uwui_desktop::{App, Windows};

use crate::common::{Part, column, enable, page, row, wide};
use crate::fault;

#[derive(Clone, PartialEq)]
enum Act {
    Field,
    Add,
    RemoveChecked,
    Check(u64),
    Remove(u64),
}

struct Item {
    number: u64,
    name: String,
    checked: bool,
}

#[derive(Default)]
pub struct Program {
    part: Part<Act>,
    list: Part<Act>,
    items: Vec<Item>,
    next: u64,
    typed: String,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
        for action in ui.take_actions() {
            let act = self.part.act(action.element);
            let act = act.or_else(|| self.list.act(action.element));
            match (act, action.kind) {
                (Some(Act::Field), ActionKind::Changed(FieldValue::Text(text))) => {
                    self.typed = text;
                    continue;
                }
                // Enter leaves the focus in the field, where a press elsewhere takes it away.
                (Some(Act::Field), ActionKind::Committed(_)) => {
                    let entered = ui.focus_in(TargetId::MAIN) == action.element;
                    if !entered && !fault("a field left adds too") {
                        continue;
                    }
                    self.add();
                }
                (Some(Act::Add), ActionKind::Press) => self.add(),
                (Some(Act::RemoveChecked), ActionKind::Press) => {
                    self.items.retain(|item| !item.checked);
                }
                (Some(Act::Check(number)), ActionKind::Changed(FieldValue::Checked(on))) => {
                    if let Some(item) = self.items.iter_mut().find(|item| item.number == number) {
                        item.checked =
                            on || (item.checked && fault("a box unchecked stays counted"));
                    }
                }
                (Some(Act::Remove(number)), ActionKind::Press) => {
                    let checked: Vec<bool> = self.items.iter().map(|item| item.checked).collect();
                    self.items.retain(|item| item.number != number);
                    if fault("the checks are known by their places") {
                        for (item, checked) in self.items.iter_mut().zip(checked) {
                            item.checked = checked;
                        }
                    }
                }
                _ => continue,
            }
            self.part.changed();
            self.list.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn add(&mut self) {
        let name = self.typed.trim().to_owned();
        let same = |item: &Item| {
            if fault("a name's capitals tell it apart") {
                item.name == name
            } else {
                item.name.to_lowercase() == name.to_lowercase()
            }
        };
        if !name.is_empty() && !self.items.iter().any(same) {
            self.items.push(Item {
                number: self.next,
                name,
                checked: false,
            });
            self.next += 1;
        }
        if !fault("the field keeps what was added") {
            self.typed.clear();
        }
    }

    fn build(&mut self, ui: &mut Ui) {
        let left = self.items.iter().filter(|item| !item.checked).count();
        let status = match left {
            _ if self.items.is_empty()
                && !(self.next > 0 && fault("a list emptied is all done")) =>
            {
                "Nothing to buy".to_owned()
            }
            0 => "All done".to_owned(),
            left => format!("{left} left"),
        };
        let (typed, items) = (&self.typed, &self.items);
        let mut list: Option<ElementId> = None;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                children.add("bar", row(), |children| {
                    let field = wide(Element::text_field(typed)).named("Item");
                    acts.push((children.add("item", field, |_| {}), Act::Field));
                    acts.push((
                        children.add("add", Element::button("Add"), |_| {}),
                        Act::Add,
                    ));
                    children.add("left", Element::label(status), |_| {});
                    let remove = Element::button("Remove checked");
                    acts.push((children.add("remove", remove, |_| {}), Act::RemoveChecked));
                });
                if fault("the list grows past the window") {
                    list = Some(children.add_slot("items", column().style(|s| s.shrink(0.0))));
                } else {
                    let rows = Element::list(items.len(), 32.0).named("Items");
                    list = Some(children.add_slot("list", rows.style(|s| s.grow(1.0))));
                }
            });
        });
        if let Some(list) = list {
            self.list.moved_to(list);
        }
        let waits = fault("the list's builder waits for a change");
        let grows = fault("the list grows past the window");
        self.list.build(ui, |children, acts| {
            let rows = if grows || waits {
                0..items.len().min(if waits { 8 } else { usize::MAX })
            } else {
                children.rows()
            };
            for place in rows {
                let Some(item) = items.get(place) else {
                    continue;
                };
                let line = row().style(|s| s.grow(1.0).align_items(Align::Center).column_gap(8.0));
                let key = if grows { item.number } else { place as u64 };
                children.add(key, line, |children| {
                    let box_ = check_box(literal(item.name.clone()), item.checked)
                        .style(|s| s.width(Dimension::Pixels(300.0)));
                    let check = children.add(format!("check-{}", item.number), box_, |_| {});
                    acts.push((check, Act::Check(item.number)));
                    let remove = Element::button("Remove").named(format!("Remove {}", item.name));
                    let remove = children.add(format!("remove-{}", item.number), remove, |_| {});
                    acts.push((remove, Act::Remove(item.number)));
                });
            }
        });
        let any = self.items.iter().any(|item| item.checked);
        let remove = self.part.doing(|act| *act == Act::RemoveChecked);
        enable(ui, remove, any);
    }
}
