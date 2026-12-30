use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::Dimension;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, column, page, row, wide};
use crate::fault;

#[derive(Clone, PartialEq)]
enum Act {
    Search,
    Name,
    Telephone,
    Choose(usize),
}

struct Contact {
    name: String,
    telephone: String,
}

pub struct Program {
    part: Part<Act>,
    list: Part<Act>,
    contacts: Vec<Contact>,
    search: String,
    chosen: Option<usize>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            list: Part::default(),
            contacts: (1..=500)
                .map(|number| Contact {
                    name: format!("Person {number}"),
                    telephone: format!("555-{number:04}"),
                })
                .collect(),
            search: String::new(),
            chosen: None,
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
        let mut actions: Vec<_> = ui.take_actions().into_iter().collect();
        if fault("the contact is chosen before the change typed for the other") {
            actions.sort_by_key(|action| action.kind != ActionKind::Press);
        }
        for action in actions {
            let entered = ui.focus_in(TargetId::MAIN) == action.element;
            if matches!(action.kind, ActionKind::Committed(_))
                && !entered
                && fault("a field left changes nothing")
            {
                continue;
            }
            let act = self.part.act(action.element);
            let act = act.or_else(|| self.list.act(action.element));
            match (act.clone(), action.kind) {
                (Some(Act::Search), ActionKind::Changed(FieldValue::Text(text))) => {
                    self.search = text;
                }
                (Some(Act::Name), ActionKind::Changed(FieldValue::Text(name)))
                    if fault("the name counts at each key") =>
                {
                    if let Some(contact) = self.edited() {
                        contact.name = name;
                    }
                }
                (Some(Act::Name), ActionKind::Committed(FieldValue::Text(name))) => {
                    let name = name.trim();
                    if name.is_empty() {
                        if fault("the name refused builds nothing again") {
                            continue;
                        }
                    } else if let Some(contact) = self.edited() {
                        contact.name = name.to_owned();
                    }
                }
                (Some(Act::Telephone), ActionKind::Committed(FieldValue::Text(telephone))) => {
                    if let Some(contact) = self.edited() {
                        contact.telephone = telephone;
                    }
                }
                (Some(Act::Choose(contact)), ActionKind::Press) => self.chosen = Some(contact),
                _ => continue,
            }
            let act = act.unwrap_or(Act::Search);
            if !(matches!(act, Act::Choose(_)) && fault("another contact builds no other fields")) {
                self.part.changed();
            }
            if !(act == Act::Name && fault("the list does not follow a name"))
                && !(act == Act::Search && fault("the list does not follow the filter"))
            {
                self.list.changed();
            }
        }
        self.build(ui);
    }
}

impl Program {
    /// The contacts that the filter keeps, by their places.
    fn found(&self) -> Vec<usize> {
        let search = self.search.to_lowercase();
        let holds = |text: &str| {
            if fault("the filter reads the capitals") {
                text.contains(&self.search)
            } else {
                text.to_lowercase().contains(&search)
            }
        };
        let kept = |contact: &Contact| holds(&contact.name) || holds(&contact.telephone);
        (0..self.contacts.len())
            .filter(|&place| kept(&self.contacts[place]))
            .collect()
    }

    /// The contact that the fields show.
    fn edited(&mut self) -> Option<&mut Contact> {
        let mut place = self.chosen?;
        if fault("the choice is a place in the list") {
            place = *self.found().get(place)?;
        }
        self.contacts.get_mut(place)
    }

    fn build(&mut self, ui: &mut Ui) {
        let found = self.found();
        let edited = self
            .edited()
            .map(|contact| (contact.name.clone(), contact.telephone.clone()));
        let (search, chosen, contacts) = (&self.search, self.chosen, &self.contacts);
        let mut list = None;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let sides = row().style(|s| {
                    s.grow(1.0)
                        .min_height(Dimension::Pixels(0.0))
                        .align_items(uwui::style::Align::Stretch)
                });
                children.add("sides", sides, |children| {
                    let left = column().style(|s| s.width(Dimension::Pixels(300.0)));
                    children.add("left", left, |children| {
                        let field = wide(Element::search_field(search)).named("Search");
                        acts.push((children.add("search", field, |_| {}), Act::Search));
                        let count = match found.len() {
                            1 => "1 contact".to_owned(),
                            count => format!("{count} contacts"),
                        };
                        children.add("count", Element::label(count), |_| {});
                        let rows = Element::list(found.len(), 32.0).named("Contacts");
                        list = Some(children.add_slot("list", rows.style(|s| s.grow(1.0))));
                    });
                    children.add("right", column(), |children| {
                        let Some((name, telephone)) = &edited else {
                            children.add("none", Element::label("No contact chosen"), |_| {});
                            return;
                        };
                        // Fields of each contact's own: what one holds never goes to another.
                        let key = chosen.unwrap_or(0) as u64;
                        children.add(key, column(), |children| {
                            let field = wide(Element::text_field(name)).named("Name");
                            acts.push((children.add("name", field, |_| {}), Act::Name));
                            let field = wide(Element::text_field(telephone)).named("Telephone");
                            acts.push((children.add("telephone", field, |_| {}), Act::Telephone));
                        });
                    });
                });
            });
        });
        if let Some(list) = list {
            self.list.moved_to(list);
        }
        self.list.build(ui, |children, acts| {
            let rows = if fault("the list's builder waits for a change") {
                0..found.len().min(20)
            } else {
                children.rows()
            };
            for place in rows {
                let Some(&contact) = found.get(place) else {
                    continue;
                };
                children.add(place as u64, row(), |children| {
                    let button = Element::button(&contacts[contact].name)
                        .style(|s| s.width(Dimension::Pixels(260.0)));
                    let button = children.add("choose", button, |_| {});
                    let chooses = if fault("the choice is a place in the list") {
                        place
                    } else {
                        contact
                    };
                    acts.push((button, Act::Choose(chooses)));
                });
            }
        });
    }
}
