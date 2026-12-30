use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension};
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, column, page, row, wide};
use crate::fault;

const COLUMNS: [&str; 3] = ["To do", "Doing", "Done"];

#[derive(Clone, PartialEq)]
enum Act {
    New,
    /// The card of this number, to this column.
    Move(u64, usize),
}

#[derive(Clone)]
struct Card {
    number: u64,
    title: String,
    column: usize,
}

pub struct Program {
    part: Part<Act>,
    /// From the first to come in its column to the last.
    cards: Vec<Card>,
    typed: String,
}

impl Default for Program {
    fn default() -> Self {
        let cards = [("Paint", 0), ("Sand", 0), ("Saw", 1)];
        let numbered = (0..).zip(cards);
        Self {
            part: Part::default(),
            cards: numbered
                .map(|(number, (title, column))| Card {
                    number,
                    title: title.to_owned(),
                    column,
                })
                .collect(),
            typed: String::new(),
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
            match (self.part.act(action.element), action.kind) {
                (Some(Act::New), ActionKind::Changed(FieldValue::Text(text))) => {
                    self.typed = text;
                    continue;
                }
                (Some(Act::New), ActionKind::Committed(_)) => {
                    let entered = ui.focus_in(TargetId::MAIN) == action.element;
                    if !entered && !fault("a field left adds its card") {
                        continue;
                    }
                    let title = self.typed.trim().to_owned();
                    if !title.is_empty() {
                        let last = self.cards.iter().map(|card| card.number).max();
                        self.cards.push(Card {
                            number: last.map_or(0, |last| last + 1),
                            title,
                            column: 0,
                        });
                    }
                    if !fault("the field keeps what was added") {
                        self.typed.clear();
                    }
                }
                (Some(Act::Move(number, to)), ActionKind::Press) => self.send(number, to),
                _ => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn send(&mut self, number: u64, to: usize) {
        let Some(place) = self.cards.iter().position(|card| card.number == number) else {
            return;
        };
        let title = self.cards[place].title.clone();
        if fault("the cards are known by their titles") {
            for card in self.cards.iter_mut().filter(|card| card.title == title) {
                card.column = to;
            }
            return;
        }
        let mut card = self.cards.remove(place);
        card.column = to;
        if fault("a card goes above the others") {
            self.cards.insert(0, card);
        } else {
            self.cards.push(card);
        }
    }

    fn build(&mut self, ui: &mut Ui) {
        let (typed, cards) = (&self.typed, &self.cards);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let field = wide(Element::text_field(typed)).named("New card");
                acts.push((children.add("new", field, |_| {}), Act::New));
                let columns = row().style(|s| s.grow(1.0).align_items(Align::Stretch));
                children.add("columns", columns, |children| {
                    for (place, name) in COLUMNS.into_iter().enumerate() {
                        let group = column()
                            .style(|s| s.grow(1.0).width(Dimension::Pixels(0.0)))
                            .named(name);
                        children.add(name, group, |children| {
                            let held = cards.iter().filter(|card| card.column == place);
                            let count = held.clone().count();
                            let header = Element::label(format!("{name} ({count})"));
                            children.add("header", header, |_| {});
                            if count == 0 {
                                children.add("empty", Element::label("Empty"), |_| {});
                            }
                            for card in held {
                                children.add(card.number, column(), |children| {
                                    children.add("title", Element::label(&card.title), |_| {});
                                    for (way, to) in
                                        [("left", place.checked_sub(1)), ("right", Some(place + 1))]
                                    {
                                        let to = to.filter(|to| *to < COLUMNS.len());
                                        let Some(to) = to else { continue };
                                        let button = Element::button(way)
                                            .named(format!("Move {} {way}", card.title));
                                        let button = children.add(way, button, |_| {});
                                        acts.push((button, Act::Move(card.number, to)));
                                    }
                                });
                            }
                        });
                    }
                });
            });
        });
    }
}
