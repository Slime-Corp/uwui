use std::error::Error;

use uwui::action::ActionKind;
use uwui::style::Align;
use uwui::tree::{Along, Element, ElementId, ItemMark, Layer, Place, Side, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, enable, page};
use crate::fault;

#[derive(Clone, PartialEq)]
enum Act {
    Actions,
    Rename,
    Duplicate,
    Lock,
    Delete,
}

pub struct Program {
    part: Part<Act>,
    /// The menu, while it is open: its layer and its items.
    menu: Option<(ElementId, Part<Act>)>,
    name: Option<&'static str>,
    told: &'static str,
    locked: bool,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            menu: None,
            name: Some("Report"),
            told: "Nothing done",
            locked: false,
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
            let item = self
                .menu
                .as_ref()
                .and_then(|(_, items)| items.act(action.element));
            let act = self.part.act(action.element).or(item);
            match (act, action.kind) {
                (Some(Act::Actions), ActionKind::Press) => {
                    let open = self.menu.take();
                    if let Some((layer, _)) = &open {
                        ui.remove(*layer);
                    }
                    if open.is_none() || fault("the button opens it again at each press") {
                        self.open_menu(ui, action.element);
                    }
                    continue;
                }
                (Some(Act::Rename), ActionKind::Press) => {
                    self.name = Some("Report 2");
                    self.told = "Renamed";
                }
                (Some(Act::Duplicate), ActionKind::Press) => self.told = "Duplicated",
                (Some(Act::Lock), ActionKind::Press) => {
                    self.locked = !self.locked;
                    self.told = if self.locked { "Locked" } else { "Unlocked" };
                }
                (Some(Act::Delete), ActionKind::Press) => {
                    self.name = None;
                    self.told = "Deleted";
                }
                // uwui closed the menu: an item was pressed, or the person left it.
                (_, ActionKind::Dismissed) => {
                    if !fault("the menu closed by uwui is still held open") {
                        self.menu = None;
                    }
                }
                _ => continue,
            }
            if !fault("what an item did is not built") {
                self.part.changed();
            }
        }
        self.build(ui);
    }
}

impl Program {
    fn open_menu(&mut self, ui: &mut Ui, button: Option<ElementId>) {
        let Some(element) = button else { return };
        let place = Place::Beside {
            element,
            side: Side::Below,
            along: Along::Start,
        };
        let layer = if fault("the menu does not close as the person leaves it") {
            Layer::new(place)
        } else {
            Layer::new(place).dismiss()
        };
        let layer = ui.open_layer("actions", layer, |s| s);
        let mut items = Part::of(layer);
        let locked = self.locked && !fault("the lock is not checked");
        items.build(ui, |children, acts| {
            children.add("menu", Element::menu().named("Actions"), |children| {
                for (name, mark, act) in [
                    ("Rename", ItemMark::None, Act::Rename),
                    ("Duplicate", ItemMark::None, Act::Duplicate),
                    ("Lock", ItemMark::Check(locked), Act::Lock),
                    ("Delete", ItemMark::None, Act::Delete),
                ] {
                    let item = Element::menu_item(name, "", mark);
                    acts.push((children.add(name, item, |_| {}), act));
                }
            });
        });
        for act in [Act::Rename, Act::Delete] {
            let item = items.doing(|each| *each == act);
            enable(
                ui,
                item,
                !self.locked || fault("the items are never disabled"),
            );
        }
        self.menu = Some((layer, items));
    }

    fn build(&mut self, ui: &mut Ui) {
        let (name, told) = (self.name, self.told);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let name = Element::label(name.unwrap_or("No document"));
                children.add("name", name, |_| {});
                let button = Element::button("Actions").style(|s| s.align_self(Some(Align::Start)));
                acts.push((children.add("actions", button, |_| {}), Act::Actions));
                children.add("told", Element::label(told), |_| {});
            });
        });
        let button = self.part.doing(|act| *act == Act::Actions);
        let any = self.name.is_some() || fault("Actions is never disabled");
        enable(ui, button, any);
    }
}
