//! What moving uwui's kinds out of it costs: 1,000 check boxes, then 1,000 lists to choose from,
//! that all change in a frame, uwui's own and the ones written outside it, in turn.

use std::task::Waker;

use uwui::host::{TargetId, TargetSize};
use uwui::signals::Signals;
use uwui::style::FlexDirection;
use uwui::time::Instant;
use uwui::tree::{ChoiceOption, Element, ElementId, RootSettings, Ui};
use uwui_e1_widgets::check::check_box;
use uwui_e1_widgets::choice::{Options, choice};

use crate::allocations::counted;
use crate::draws::Draws;
use crate::{fonts, set_font, shares, timed};

const SIZE: [u32; 2] = [3840, 2160];
const EACH: usize = 1_000;
/// Frames timed of each, in pairs whose order alternates.
const FRAMES: usize = 400;

struct App {
    ui: Ui,
    signals: Signals,
    root: ElementId,
    at: u64,
    draws: Draws,
    /// Built, styled, laid out and drawn again at the last frame.
    last: [usize; 4],
}

impl App {
    fn new() -> Self {
        let mut ui = Ui::new(fonts());
        set_font(&mut ui);
        let size = TargetSize::new(SIZE, 2.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Row)
        });
        Self {
            ui,
            signals: Signals::new(Waker::noop().clone()),
            root,
            at: 0,
            draws: Draws::new(SIZE),
            last: [0; 4],
        }
    }

    /// A frame where the program gives each another value, or the same.
    fn frame(&mut self, kind: &str, outside: bool, options: &Options, changes: bool) -> [f64; 2] {
        self.at += 1;
        let (root, at, ui) = (self.root, self.at, &mut self.ui);
        let turn = usize::from(changes) * at as usize;
        let ((list, stats), took) = timed(|| {
            self.signals.enter(|| {
                ui.build(root, at, |children| {
                    for column in 0..EACH / 40 {
                        let holder =
                            Element::container().style(|s| s.direction(FlexDirection::Column));
                        children.add(column, holder, |children| {
                            for row in 0..40_usize {
                                let on = (row + turn) % 2 == 0;
                                match (kind, outside) {
                                    ("check boxes", false) => {
                                        children.add(row, Element::check_box("On", on), |_| {});
                                    }
                                    ("check boxes", true) => {
                                        children.add(row, check_box("On", on), |_| {});
                                    }
                                    (_, false) => {
                                        let own = options.iter().cloned();
                                        let own = Element::choice(own, usize::from(on));
                                        children.add(row, own, |_| {});
                                    }
                                    (_, true) => {
                                        let key = NAMES[row];
                                        choice(
                                            children,
                                            key,
                                            options.clone(),
                                            usize::from(on),
                                            |e| e,
                                        );
                                    }
                                }
                            }
                        });
                    }
                });
            });
            self.signals.dispatch(ui);
            self.signals.update(ui, Instant::from_nanos(at));
            self.signals.enter(|| ui.frame(TargetId::MAIN))
        });
        let (drawing, _) = self.draws.draw(ui, &list);
        if changes && at > 60 {
            assert_eq!(stats.painted, EACH, "each is drawn again");
        }
        self.last = [stats.built, stats.styled, stats.layouts, stats.painted];
        [took, drawing].map(|part| part.as_secs_f64() * 1e3)
    }
}

const NAMES: [&str; 40] = [
    "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "b0", "b1", "b2", "b3", "b4", "b5",
    "b6", "b7", "b8", "b9", "c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9", "d0", "d1",
    "d2", "d3", "d4", "d5", "d6", "d7", "d8", "d9",
];

pub fn run() {
    let options: Options = ["Low", "High"].map(ChoiceOption::from).into();
    for kind in ["check boxes", "lists to choose from"] {
        let mut apps = [App::new(), App::new()];
        for _ in 0..40 {
            for (outside, app) in apps.iter_mut().enumerate() {
                app.frame(kind, outside == 1, &options, true);
            }
        }
        for changes in [true, false] {
            let what = if changes {
                "all change"
            } else {
                "built again, the same"
            };
            println!("{EACH} {kind}, {what}, {FRAMES} frames of each");
            let mut times: [Vec<std::time::Duration>; 2] = Default::default();
            for pair in 0..FRAMES {
                for outside in [pair % 2, 1 - pair % 2] {
                    let [cpu, drawing] = apps[outside].frame(kind, outside == 1, &options, changes);
                    times[outside].push(std::time::Duration::from_secs_f64((cpu + drawing) / 1e3));
                }
            }
            let mut medians = [0.0; 2];
            for (outside, name) in ["uwui's own", "outside it"].into_iter().enumerate() {
                let [median, ninth] = shares(&mut times[outside]);
                medians[outside] = median;
                let app = &mut apps[outside];
                let (_, taken) = counted(|| app.frame(kind, outside == 1, &options, changes));
                println!(
                    "  {name}: {median:.3} ms, 90th percentile {ninth:.3}; {} allocations; \
                     built, styled, laid out, drawn: {:?}",
                    taken.calls, app.last
                );
            }
            println!("  {:+.1} %", (medians[1] / medians[0] - 1.0) * 100.0);
        }
    }
}
