use std::error::Error;

use uwui::action::{ActionKind, FieldValue, Intent};
use uwui::host::TargetId;
use uwui::style::{Align, Dimension, FlexDirection, Justify};
use uwui::tree::{Element, ElementId, Role, RootSettings, Ui};
use uwui_desktop::{App, Asked, Close, Windows};

use crate::common::{Part, page, row};
use crate::fault;

#[derive(Clone, PartialEq)]
enum Act {
    Text,
    Save,
    SaveAndClose,
    Discard,
    Cancel,
}

pub struct Program {
    part: Part<Act>,
    dialog: Option<(ElementId, Part<Act>)>,
    saved: String,
    text: String,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            dialog: None,
            saved: "Hello".to_owned(),
            text: "Hello".to_owned(),
        }
    }
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, windows: &mut Windows) {
        for action in ui.take_actions() {
            let answer = self
                .dialog
                .as_ref()
                .and_then(|(_, part)| part.act(action.element));
            let act = self.part.act(action.element).or(answer);
            let (mut answered, mut closes) = (false, false);
            match (act, action.kind) {
                (Some(Act::Text), ActionKind::Changed(FieldValue::Text(text)))
                    if !fault("what the field holds uncommitted is not seen") =>
                {
                    self.text = text;
                }
                (Some(Act::Text), ActionKind::Committed(FieldValue::Text(text))) => {
                    self.text = text;
                    if fault("a text left alone is taken for saved") {
                        self.saved.clone_from(&self.text);
                    }
                }
                (Some(Act::Save), ActionKind::Press) => self.saved.clone_from(&self.text),
                (Some(Act::SaveAndClose), ActionKind::Press) => {
                    self.saved.clone_from(&self.text);
                    (answered, closes) = (true, true);
                }
                (Some(Act::Discard), ActionKind::Press) => (answered, closes) = (true, true),
                (Some(Act::Cancel), ActionKind::Press) => answered = true,
                (_, ActionKind::Intent(Intent::Cancel)) if !fault("Escape does nothing") => {
                    answered = true;
                }
                _ => continue,
            }
            if answered && let Some((root, _)) = self.dialog.take() {
                ui.remove(root);
            }
            if closes
                && !fault("the window never closes once asked")
                && let Some(window) = windows.get_mut(TargetId::MAIN)
            {
                window.close();
            }
            self.part.changed();
        }
        self.build(ui);
    }

    fn close_requested(&mut self, ui: &mut Ui, _: &mut Windows, _: Asked) -> Close {
        if self.text == self.saved && !fault("it asks though all is saved") {
            return Close::Allow;
        }
        if self.dialog.is_none() || fault("each close opens a dialog") {
            self.ask(ui);
        }
        Close::Keep
    }
}

impl Program {
    fn ask(&mut self, ui: &mut Ui) {
        let settings = RootSettings::on(TargetId::MAIN).modal();
        let root = ui.add_root("dialog", settings, |s| {
            s.justify(Justify::Center).align_items(Align::Center)
        });
        let mut part = Part::of(root);
        part.build(ui, |children, acts| {
            let dialog = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .width(Dimension::Pixels(320.0))
                        .padding(20.0)
                        .row_gap(12.0)
                })
                .class("panel")
                .role(Role::Dialog)
                .named("Save before closing?");
            children.add("dialog", dialog, |children| {
                children.add("title", Element::label("Save before closing?"), |_| {});
                children.add("answers", row(), |children| {
                    for (name, act) in [
                        ("Save", Act::SaveAndClose),
                        ("Discard", Act::Discard),
                        ("Cancel", Act::Cancel),
                    ] {
                        acts.push((children.add(name, Element::button(name), |_| {}), act));
                    }
                });
            });
        });
        self.dialog = Some((root, part));
    }

    fn build(&mut self, ui: &mut Ui) {
        let (text, saved) = (&self.text, &self.saved);
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let field = Element::text_area(text).named("Text").style(|s| {
                    s.width(Dimension::Pixels(500.0))
                        .height(Dimension::Pixels(300.0))
                });
                acts.push((children.add("text", field, |_| {}), Act::Text));
                children.add("bar", row(), |children| {
                    acts.push((
                        children.add("save", Element::button("Save"), |_| {}),
                        Act::Save,
                    ));
                    let state = if text == saved { "Saved" } else { "Not saved" };
                    children.add("state", Element::label(state), |_| {});
                });
            });
        });
    }
}
