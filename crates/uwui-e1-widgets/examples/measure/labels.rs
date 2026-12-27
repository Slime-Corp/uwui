//! A frame where 1,000 labels change by signals, with and without causes carried.

use std::task::Waker;

use uwui::action::Origin;
use uwui::host::{TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
use uwui::style::FlexDirection;
use uwui::time::Instant;
use uwui::tree::{Element, RootSettings, Ui};

use crate::allocations::counted;
use crate::draws::Draws;
use crate::{fonts, set_font, shares, timed};

const LABELS: usize = 1_000;

/// Frames timed of each kind, in pairs whose order alternates.
const FRAMES: usize = 1_500;

pub fn run() {
    let mut ui = Ui::new(fonts());
    set_font(&mut ui);
    let size = TargetSize::new([1920, 1080], 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
        s.direction(FlexDirection::Row)
    });
    let mut labels = Vec::new();
    ui.build(root, 0, |children| {
        // All in sight: 25 columns of 40.
        for column in 0..LABELS / 40 {
            let element = Element::container().style(|s| s.direction(FlexDirection::Column));
            children.add(column, element, |children| {
                for row in 0..40 {
                    labels.push(children.add(row as u64, Element::label("0000"), |_| {}));
                }
            });
        }
    });
    let signals = Signals::new(Waker::noop().clone());
    let values: Vec<Signal<u64>> = signals.enter(|| {
        let bound = labels.into_iter().map(|label| {
            let value = signals::signal(0);
            let shown = signals::memo(move || format!("{:04}", value.get() % 10_000));
            signals::effect(move |ui| shown.with(|text| ui.change_text(label, text.as_str())));
            value
        });
        bound.collect()
    });
    let mut draws = Draws::new([1920, 1080]);
    let mut at = 0u64;
    let mut frame = |ui: &mut Ui, causes: bool| {
        at += 1;
        signals.carry_causes(causes);
        let ((), changing) = timed(|| {
            let write = || values.iter().for_each(|value| value.set(at));
            if causes {
                signals.caused_by(Origin::Agent(1), write);
            } else {
                signals.enter(write);
            }
            signals.update(ui, Instant::from_nanos(at));
        });
        let ((list, stats), framing) = timed(|| ui.frame(TargetId::MAIN));
        let (drawing, items) = draws.draw(ui, &list);
        (changing, changing + framing + drawing, (stats, items))
    };
    // Each text laid out once, and the graph's vectors grown.
    for _ in 0..50 {
        frame(&mut ui, true);
        frame(&mut ui, false);
    }
    let mut times: [[Vec<_>; 2]; 2] = Default::default();
    for pair in 0..FRAMES {
        for causes in [pair % 2 == 0, pair % 2 != 0] {
            let (changing, whole, _) = frame(&mut ui, causes);
            let [changings, wholes] = &mut times[usize::from(causes)];
            changings.push(changing);
            wholes.push(whole);
        }
    }
    println!("{LABELS} labels changed by signals, {FRAMES} frames of each kind");
    let mut medians = Vec::new();
    for (name, times) in ["without causes", "with causes"].iter().zip(&mut times) {
        let [changing, whole] = times.each_mut().map(|times| shares(times));
        println!(
            "  {name}: the frame {:.3} ms, 90th percentile {:.3}; its signals {:.3} ms, {:.3}",
            whole[0], whole[1], changing[0], changing[1]
        );
        medians.push([changing[0], whole[0]]);
    }
    let more = |part: usize| (medians[1][part] / medians[0][part] - 1.0) * 100.0;
    println!(
        "  causes cost {:+.2} % of the frame, {:+.2} % of its signals",
        more(1),
        more(0)
    );
    for causes in [false, true] {
        let ((.., (stats, items)), taken) = counted(|| frame(&mut ui, causes));
        println!(
            "  causes {causes}: {} elements drawn, {} items, {} allocations",
            stats.painted, items, taken.calls
        );
    }
}
