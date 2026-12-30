use std::error::Error;

use uwui::action::{ActionKind, FieldValue};
use uwui::host::TargetId;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, enable, page, row, wide};
use crate::fault;

const MOST: usize = 5;

#[derive(Clone, PartialEq)]
enum Act {
    Field,
    Remove(String),
}

pub struct Program {
    part: Part<Act>,
    tags: Vec<String>,
    typed: String,
    /// The tag typed that is there already.
    again: Option<String>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            tags: vec!["rust".to_owned(), "ui".to_owned()],
            typed: String::new(),
            again: None,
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
                (Some(Act::Field), ActionKind::Changed(FieldValue::Text(text))) => {
                    if !fault("the tag there already is told for ever") {
                        self.again = None;
                    }
                    self.typed = text;
                    if self.typed.contains(',') && !fault("the comma stays in the field") {
                        self.typed = self.typed.replace(',', "");
                        self.give();
                        // The person has not committed what the field holds: the text that the
                        // build gives, the same as at the build before, would leave it there.
                        if let Some(field) = action.element
                            && self.typed.is_empty()
                            && !fault("the field is emptied by its build alone")
                        {
                            ui.set_value(field, "");
                        }
                    }
                }
                (Some(Act::Field), ActionKind::Committed(_)) => {
                    let entered = ui.focus_in(TargetId::MAIN) == action.element;
                    if entered || fault("a field left gives its tag") {
                        self.give();
                    }
                }
                (Some(Act::Remove(tag)), ActionKind::Press) => {
                    let last = self.tags.len() == 1 && fault("the last tag stays");
                    self.tags.retain(|each| *each != tag || last);
                }
                _ => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

impl Program {
    fn give(&mut self) {
        let tag = self.typed.trim().to_lowercase();
        if self.tags.contains(&tag) {
            self.again = Some(tag);
            return;
        }
        if !tag.is_empty() || fault("an empty tag is given") {
            self.tags.push(tag);
        }
        if !fault("the field keeps what was given") {
            self.typed.clear();
        }
    }

    fn build(&mut self, ui: &mut Ui) {
        let (tags, typed, again) = (&self.tags, &self.typed, &self.again);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                children.add("tags", row(), |children| {
                    for tag in tags {
                        children.add(format!("tag-{tag}"), row(), |children| {
                            children.add("name", Element::label(tag), |_| {});
                            let remove = Element::button("x").named(format!("Remove {tag}"));
                            let remove = children.add("remove", remove, |_| {});
                            acts.push((remove, Act::Remove(tag.clone())));
                        });
                    }
                    let key = if fault("the field is made again at each tag") {
                        format!("field-{}", tags.len())
                    } else {
                        "field".to_owned()
                    };
                    let field = wide(Element::text_field(typed)).named("New tag");
                    acts.push((children.add(key, field, |_| {}), Act::Field));
                });
                if let Some(tag) = again {
                    let told = format!("{tag} is there already");
                    children.add("again", Element::label(told), |_| {});
                }
                if tags.len() >= MOST {
                    children.add("most", Element::label("Five tags at most"), |_| {});
                }
                let all = if tags.is_empty() {
                    "none".to_owned()
                } else {
                    tags.join(", ")
                };
                children.add("all", Element::label(format!("Tags: {all}")), |_| {});
            });
        });
        let free = self.tags.len() < MOST;
        if !(free && fault("the field stays disabled")) {
            enable(ui, self.part.doing(|act| *act == Act::Field), free);
        }
    }
}
