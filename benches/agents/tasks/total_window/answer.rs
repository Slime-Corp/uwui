use std::error::Error;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::style::FlexDirection;
use uwui::tree::{Element, RootSettings, Ui};
use uwui_desktop::{App, WindowSettings, Windows};

use crate::common::{Part, page, row};
use crate::fault;

const FRUITS: [&str; 3] = ["Apples", "Pears", "Plums"];

#[derive(Clone, PartialEq)]
enum Act {
    More(usize),
    Open,
    Reset,
}

#[derive(Default)]
pub struct Program {
    part: Part<Act>,
    sold: [u32; 3],
    /// The second window, while it is open.
    total: Option<(TargetId, Part<Act>)>,
}

impl App for Program {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.part = Part::window(ui);
        self.build(ui);
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, windows: &mut Windows) {
        for action in ui.take_actions() {
            let second = self
                .total
                .as_ref()
                .and_then(|(_, part)| part.act(action.element));
            let act = self.part.act(action.element).or(second);
            match (act, action.kind) {
                (Some(Act::More(fruit)), ActionKind::Press) => self.sold[fruit] += 1,
                (Some(Act::Reset), ActionKind::Press) => self.sold = [0; 3],
                (Some(Act::Open), ActionKind::Press) => {
                    if self.total.is_some() && !fault("each press opens a window") {
                        continue;
                    }
                    let window = WindowSettings::new("Total", "org.example.Program");
                    let size = if fault("the second window has the first one's size") {
                        (900, 640)
                    } else {
                        (320, 200)
                    };
                    let target = windows.open(window.size(size.0, size.1));
                    let root = ui.add_root("total", RootSettings::on(target), |s| {
                        s.direction(FlexDirection::Column)
                    });
                    self.total = Some((target, Part::of(root)));
                }
                _ => continue,
            }
            self.part.changed();
            if let Some((_, part)) = &mut self.total
                && !fault("the second window is built as it opens alone")
            {
                part.changed();
            }
        }
        self.build(ui);
    }

    fn window_closed(&mut self, _: &mut Ui, windows: &mut Windows, target: TargetId) {
        if target == TargetId::MAIN {
            if !fault("the second window outlives the first") {
                for window in windows.iter_mut() {
                    window.close();
                }
            }
            self.part = Part::default();
        } else if self.total.as_ref().is_some_and(|(each, _)| *each == target) {
            if let Some((_, part)) = &mut self.total
                && fault("the program forgets that the window closed")
            {
                // Its root is gone all the same.
                *part = Part::default();
                return;
            }
            self.total = None;
        }
    }
}

impl Program {
    fn build(&mut self, ui: &mut Ui) {
        let sold = self.sold;
        self.part.build(ui, |children, acts| {
            children.add("page", page(), |children| {
                for (fruit, name) in FRUITS.into_iter().enumerate() {
                    children.add(name, row(), |children| {
                        let count = Element::label(format!("{name}: {}", sold[fruit]));
                        children.add("count", count, |_| {});
                        let more = Element::button("+").named(format!("More {name}"));
                        acts.push((children.add("more", more, |_| {}), Act::More(fruit)));
                    });
                }
                let open = children.add("open", Element::button("Open the total"), |_| {});
                acts.push((open, Act::Open));
            });
        });
        if let Some((_, part)) = &mut self.total {
            part.build(ui, |children, acts| {
                children.add("page", page(), |children| {
                    let total: u32 = sold.iter().sum();
                    children.add("total", Element::label(format!("Total: {total}")), |_| {});
                    let reset = children.add("reset", Element::button("Reset"), |_| {});
                    acts.push((reset, Act::Reset));
                });
            });
        }
    }
}
