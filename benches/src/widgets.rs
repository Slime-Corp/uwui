//! What a widget written on the contract costs a frame: 1 000 check boxes, which the program's builder gives
//! again, each changed or each the same.

use std::time::Duration;

use uwui::host::TargetId;
use uwui::style::FlexDirection;
use uwui::text::literal;
use uwui::tree::{Element, ElementId, FrameStats, RootSettings, Ui};
use uwui_components::check_box;

use crate::allocations::counted;
use crate::editor::give_screen;
use crate::measure::{Context, Row, timed};
use crate::text::{latin, latin_style};

const BOXES: usize = 1_000;
const COLUMN: usize = 40;
/// How many frames are timed of each kind: more than of others, since what is told apart is a microsecond
/// for each box.
const FRAMES: usize = 400;
/// How many go before, for the texts kept from one frame to the next and the memory to settle.
const BEFORE: usize = 40;

struct Panel {
    ui: Ui,
    root: ElementId,
    frames: u64,
}

impl Panel {
    fn new() -> Result<Self, String> {
        let mut ui = Ui::new(latin()?);
        give_screen(&mut ui);
        let settings = RootSettings::on(TargetId::MAIN);
        let root = ui.add_root("main", settings, |s| s.direction(FlexDirection::Row));
        let mut panel = Self {
            ui,
            root,
            frames: 0,
        };
        for _ in 0..BEFORE {
            panel.frame(true);
        }
        Ok(panel)
    }

    /// A frame where the program gives each box again, checked otherwise for one that `changes`.
    fn frame(&mut self, changes: bool) -> FrameStats {
        self.frames += 1;
        let turn = if changes { self.frames as usize } else { 0 };
        let look = latin_style();
        self.ui.build(self.root, self.frames, |children| {
            for column in 0..BOXES / COLUMN {
                let holder = Element::container().style(|s| s.direction(FlexDirection::Column));
                children.add(column, holder, |children| {
                    for row in 0..COLUMN {
                        let element = check_box(literal("On"), (row + turn).is_multiple_of(2));
                        let element = element.style(|s| s.fonts(look.fonts.clone()));
                        children.add(row, element, |_| {});
                    }
                });
            }
        });
        self.ui.frame(TargetId::MAIN).1
    }
}

pub fn measure(context: &Context) -> Result<Vec<Row>, String> {
    let mut panel = Panel::new()?;
    let mut rows = Vec::new();
    for (what, changes) in [("each changed", true), ("each the same", false)] {
        // The one that turns from the frames before is not counted among those that stay the same.
        panel.frame(changes);
        panel.frame(changes);
        let times: Vec<Duration> = (0..context.runs(FRAMES))
            .map(|_| timed(|| panel.frame(changes)).1)
            .collect();
        let title = format!("{BOXES} check boxes given again, {what}");
        rows.extend(Row::times(&title, &times));
        let (stats, taken) = counted(|| panel.frame(changes));
        rows.push(Row::count(format!("allocations, {title}"), taken.calls));
        rows.push(Row::count(
            format!("elements drawn, {title}"),
            stats.painted,
        ));
    }
    Ok(rows)
}
