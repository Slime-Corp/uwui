//! A feed of 100,000 rows of uneven heights: its frame, scrolled or not, and its choices.

use std::rc::Rc;
use std::task::Waker;

use slime_input::{ButtonState, Key as Pressed, KeyCode, KeyEvent, Modifiers, NamedKey};
use uwui::action::Origin;
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signals};
use uwui::style::Dimension;
use uwui::time::Instant;
use uwui::tree::{Element, Key, RootSettings, Ui};
use uwui_e1_widgets::feed::{Chosen, Feed};

use crate::draws::Draws;
use crate::{fonts, set_font, shares, timed};

const SIZE: [u32; 2] = [3840, 2160];
const ROWS: usize = 100_000;

pub fn run() {
    let mut ui = Ui::new(fonts());
    set_font(&mut ui);
    let size = TargetSize::new(SIZE, 2.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    let signals = Signals::new(Waker::noop().clone());
    let chosen = signals.enter(|| signals::signal(Chosen::new()));
    let entries: Rc<[Key]> = (0..ROWS).map(Key::from).collect();
    let mut draws = Draws::new(SIZE);
    let mut at = 0_u64;
    let mut frame = |ui: &mut Ui, change: &dyn Fn(&mut Ui)| {
        at += 1;
        let ((list, stats), took) = timed(|| {
            signals.caused_by(Origin::Person, || change(ui));
            signals.enter(|| {
                ui.build(root, at, |children| {
                    let feed = Feed {
                        entries: Rc::clone(&entries),
                        guess: 40.0,
                        chosen,
                    };
                    let feed = Element::from(feed).style(|s| {
                        s.width(Dimension::Pixels(1_900.0))
                            .height(Dimension::Pixels(1_080.0))
                    });
                    children.add("feed", feed, |rows| {
                        for key in rows.wanted() {
                            let Key::Index(number) = key.entry() else {
                                continue;
                            };
                            let height = 20.0 + (number.wrapping_mul(2_654_435_761) % 60) as f32;
                            let text = format!("Message {number}");
                            let row = Element::container();
                            rows.add(key, row, |row| {
                                let text = Element::label(text)
                                    .style(|s| s.height(Dimension::Pixels(height)).shrink(0.0));
                                row.add("text", text, |_| {});
                            });
                        }
                    });
                });
            });
            signals.dispatch(ui);
            signals.update(ui, Instant::from_nanos(at));
            signals.enter(|| ui.frame(TargetId::MAIN))
        });
        let (drawing, items) = draws.draw(ui, &list);
        (took + drawing, stats.painted, items)
    };
    for _ in 0..8 {
        frame(&mut ui, &|_| {});
    }
    let feed = ui.element_by_path("main/feed").expect("there");
    println!(
        "a feed of {ROWS} rows as tall as their contents, {} built",
        ui.children(feed).len()
    );
    for (what, by) in [
        ("still", 0.0_f32),
        ("scrolled by 30 pixels", 30.0),
        ("by a screen", 1_000.0),
    ] {
        let mut times = Vec::new();
        for turn in 0..400 {
            let to = [0.0, by * turn as f32];
            times.push(
                frame(&mut ui, &|ui| {
                    if by > 0.0 {
                        ui.scroll_to(feed, to)
                    }
                })
                .0,
            );
        }
        let [median, ninth] = shares(&mut times);
        println!("  {what}: {median:.3} ms, 90th percentile {ninth:.3}");
    }
    let key = |logical, text: Option<&str>| KeyEvent {
        physical: KeyCode::Unidentified,
        logical,
        text: text.map(str::to_owned),
        state: ButtonState::Pressed,
        repeat: false,
    };
    let (mut held, mut shift) = (Modifiers::default(), Modifiers::default());
    (held.control, shift.shift) = (true, true);
    let cases = [
        (
            "all chosen, Ctrl+A",
            held,
            key(Pressed::Character("a".to_owned()), None),
            ROWS,
        ),
        (
            "one chosen, Home",
            Modifiers::default(),
            key(Pressed::Named(NamedKey::Home), None),
            1,
        ),
        (
            "from the first to the last, Shift+End",
            shift,
            key(Pressed::Named(NamedKey::End), None),
            ROWS,
        ),
    ];
    let mut times = [const { Vec::new() }; 3];
    for _ in 0..20 {
        for ((_, modifiers, event, count), times) in cases.iter().zip(&mut times) {
            times.push(
                frame(&mut ui, &|ui| {
                    ui.set_focus(Some(feed));
                    ui.modifiers(*modifiers);
                    ui.key(event);
                    ui.modifiers(Modifiers::default());
                })
                .0,
            );
            let held = signals.enter(|| chosen.with(|chosen| chosen.count(ROWS, |_| true)));
            assert_eq!(held, *count, "chosen");
            for _ in 0..6 {
                frame(&mut ui, &|_| {});
            }
        }
    }
    for ((what, ..), times) in cases.iter().zip(&mut times) {
        let [median, ninth] = shares(times);
        println!("  {what}: {median:.3} ms, 90th percentile {ninth:.3}");
    }
}
