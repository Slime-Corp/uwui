use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::message;
use uwui::tree::{Element, Ui};
use uwui_components::check_box;
use uwui_desktop::{App, Windows};

use crate::common::{Part, enable, page, wide};
use crate::fault;

#[derive(Clone, PartialEq)]
enum Act {
    Email,
    Password,
    Again,
    Terms,
    Create,
}

#[derive(Default)]
pub struct Program {
    part: Part<Act>,
    email: String,
    password: String,
    again: String,
    terms: bool,
    made: bool,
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
            let value = match action.kind {
                ActionKind::Press if act == Some(Act::Create) => {
                    self.made = true;
                    self.part.changed();
                    continue;
                }
                ActionKind::Changed(value) if !fault("the fields are read once left alone") => {
                    value
                }
                ActionKind::Committed(value) => value,
                _ => continue,
            };
            match (act, value) {
                (Some(Act::Email), FieldValue::Text(text)) => self.email = text,
                (Some(Act::Password), FieldValue::Text(text)) => self.password = text,
                (Some(Act::Again), FieldValue::Text(text)) => self.again = text,
                (Some(Act::Terms), FieldValue::Checked(on)) => self.terms = on,
                _ => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn ready(&self) -> bool {
        let address = self.email.split_once('@').is_some_and(|(name, host)| {
            (!name.is_empty() || fault("an address may start with its @")) && !host.is_empty()
        });
        let least = if fault("eight characters are too few") {
            9
        } else {
            8
        };
        address
            && (self.password.chars().count() >= least
                || fault("the password's length is not read"))
            && self.password == self.again
            && (self.terms || fault("the terms count for nothing"))
    }

    fn build(&mut self, ui: &mut Ui) {
        let (email, password, again) = (&self.email, &self.password, &self.again);
        let (terms, made) = (self.terms, self.made);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                if made {
                    children.add("made", Element::label(format!("Welcome, {email}")), |_| {});
                    if !fault("the form stays") {
                        return;
                    }
                }
                let fields = [
                    ("Email", Element::text_field(email), Act::Email),
                    ("Password", Element::secret_field(password), Act::Password),
                    ("Password again", Element::secret_field(again), Act::Again),
                    (
                        "I accept the terms",
                        check_box(message!("accept-terms", "I accept the terms"), terms),
                        Act::Terms,
                    ),
                ];
                for (name, field, act) in fields {
                    acts.push((children.add(name, wide(field).named(name), |_| {}), act));
                }
                if !again.is_empty() && password != again {
                    children.add("differ", Element::label("The passwords differ"), |_| {});
                }
                let create =
                    children.add("create", wide(Element::button("Create account")), |_| {});
                acts.push((create, Act::Create));
            });
        });
        let create = self.part.doing(|act| *act == Act::Create);
        enable(ui, create, self.ready());
    }
}
