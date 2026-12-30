use std::error::Error;

use uwui::action::ActionKind;
use uwui::tree::{Element, Ui};
use uwui_desktop::{App, Windows};

use crate::common::{Part, column, enable, page, row};
use crate::fault;

const PAGES: u32 = 24;
const RESULTS: u32 = 10;

#[derive(Clone, PartialEq)]
enum Act {
    Previous,
    Next,
    Page(u32),
}

pub struct Program {
    part: Part<Act>,
    shown: u32,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            part: Part::default(),
            shown: 1,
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
            if action.kind != ActionKind::Press {
                continue;
            }
            match self.part.act(action.element) {
                Some(Act::Previous) => self.shown -= 1,
                Some(Act::Next) => self.shown += 1,
                Some(Act::Page(page)) => self.shown = page,
                None => continue,
            }
            self.part.changed();
        }
        self.build(ui);
    }
}

/// The pages that have a button, and none for each place where some are left out.
fn buttons(shown: u32) -> Vec<Option<u32>> {
    let mut given = Vec::new();
    let mut before = 0;
    for page in 1..=PAGES {
        if page != 1 && page != PAGES && page.abs_diff(shown) > 1 {
            continue;
        }
        match page - before {
            1 => {}
            2 if !fault("a single page left out is an ellipsis") => given.push(Some(page - 1)),
            _ => given.push(None),
        }
        given.push(Some(page));
        before = page;
    }
    given
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let shown = self.shown;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                let first = if fault("the results stay those of the first page") {
                    0
                } else {
                    (shown - 1) * RESULTS
                };
                children.add("results", column(), |children| {
                    for place in 1..=RESULTS {
                        let result = Element::label(format!("Result {}", first + place));
                        children.add(u64::from(place), result, |_| {});
                    }
                });
                let told = Element::label(format!("Page {shown} of {PAGES}"));
                children.add("told", told, |_| {});
                children.add("pager", row(), |children| {
                    let previous = children.add("previous", Element::button("Previous"), |_| {});
                    acts.push((previous, Act::Previous));
                    let mut gaps = 0;
                    for page in buttons(shown) {
                        let Some(page) = page else {
                            gaps += 1;
                            children.add(format!("gap-{gaps}"), Element::label("…"), |_| {});
                            continue;
                        };
                        let button =
                            Element::button(page.to_string()).named(format!("Page {page}"));
                        let button = children.add(u64::from(page), button, |_| {});
                        acts.push((button, Act::Page(page)));
                    }
                    let next = children.add("next", Element::button("Next"), |_| {});
                    acts.push((next, Act::Next));
                });
            });
        });
        let stays = fault("a button disabled stays so");
        let mut able = |act, enabled: bool| {
            let button = self.part.doing(|each| *each == act);
            if !(stays && enabled) {
                enable(ui, button, enabled);
            }
        };
        able(Act::Previous, shown > 1);
        able(Act::Next, shown < PAGES);
        for page in 1..=PAGES {
            able(Act::Page(page), page != shown);
        }
    }
}
