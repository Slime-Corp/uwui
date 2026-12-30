use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::style::Align;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, enable, page, row, wide};
use crate::fault;

const TIPS: [u32; 3] = [10, 15, 20];
const MOST: u32 = 12;

#[derive(Clone, PartialEq)]
enum Act {
    Bill,
    Tip,
    Fewer,
    More,
}

pub struct Program {
    part: Part<Act>,
    bill: f64,
    tip: usize,
    people: u32,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            bill: 0.0,
            tip: 0,
            people: 2,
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
                (Some(Act::Bill), ActionKind::Committed(FieldValue::Number(bill))) => {
                    self.bill = bill;
                }
                (Some(Act::Bill), ActionKind::Changed(FieldValue::Number(bill)))
                    if fault("the bill counts at each key") =>
                {
                    self.bill = bill;
                }
                (Some(Act::Tip), ActionKind::Changed(FieldValue::Chosen(tip))) => {
                    self.tip = tip;
                    if fault("the tip moves no revision") {
                        continue;
                    }
                }
                (Some(Act::Fewer), ActionKind::Press) => self.people -= 1,
                (Some(Act::More), ActionKind::Press) => self.people += 1,
                _ => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let (bill, tip, people) = (self.bill, self.tip, self.people);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let field = wide(Element::number_field(bill, 1.0)).named("Bill");
                acts.push((children.add("bill", field, |_| {}), Act::Bill));
                let tips = Element::segments(tip)
                    .named("Tip")
                    .style(|s| s.align_self(Some(Align::Start)));
                let tips = children.add("tips", tips, |children| {
                    for tip in TIPS {
                        let segment = Element::segment(format!("{tip} %"));
                        children.add(u64::from(tip), segment, |_| {});
                    }
                });
                acts.push((tips, Act::Tip));
                children.add("people", row(), |children| {
                    let fewer = children.add("fewer", Element::button("Fewer"), |_| {});
                    let count = match people {
                        1 => "1 person".to_owned(),
                        people => format!("{people} people"),
                    };
                    children.add("count", Element::label(count), |_| {});
                    let more = children.add("more", Element::button("More"), |_| {});
                    acts.extend([(fewer, Act::Fewer), (more, Act::More)]);
                });
                let total = bill * (1.0 + f64::from(TIPS[tip]) / 100.0);
                let each = total / f64::from(people);
                children.add(
                    "total",
                    Element::label(format!("Total: {total:.2}")),
                    |_| {},
                );
                children.add("each", Element::label(format!("Each: {each:.2}")), |_| {});
            });
        });
        if !fault("the buttons are never disabled") {
            let find = |act| self.part.doing(|each| *each == act);
            enable(ui, find(Act::Fewer), people > 1);
            enable(ui, find(Act::More), people < MOST);
        }
    }
}
