//! A frame of two of the contract's cases: a list in whose row a person types, and a palette of
//! commands.

use std::rc::Rc;
use std::task::Waker;
use std::time::Duration;

use slime_input::{ButtonState, Key as Pressed, KeyCode, KeyEvent, NamedKey};
use uwui::declaration::{Actions, Declaration};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signals};
use uwui::style::Dimension;
use uwui::time::Instant;
use uwui::tree::{Element, ElementId, Key, RootSettings, Ui};
use uwui_e1_widgets::button::button;
use uwui_e1_widgets::field;
use uwui_e1_widgets::list::List;
use uwui_e1_widgets::palette::palette;

use crate::allocations::counted;
use crate::draws::Draws;
use crate::{fonts, set_font, shares, timed};

const SIZE: [u32; 2] = [3840, 2160];
const FRAMES: usize = 400;

fn window() -> (Ui, ElementId) {
    let mut ui = Ui::new(fonts());
    set_font(&mut ui);
    let size = TargetSize::new(SIZE, 2.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    (ui, root)
}

fn press(ui: &mut Ui, logical: Pressed, text: Option<&str>) {
    ui.key(&KeyEvent {
        physical: KeyCode::Unidentified,
        logical,
        text: text.map(str::to_owned),
        state: ButtonState::Pressed,
        repeat: false,
    });
}

/// A letter typed, then erased.
fn types(ui: &mut Ui, at: usize) {
    if at % 2 == 0 {
        press(ui, Pressed::Character("a".to_owned()), Some("a"));
    } else {
        press(ui, Pressed::Named(NamedKey::Backspace), None);
    }
}

/// Times `frame`, which gives the time of the CPU, the elements drawn and the items sent.
fn report(what: &str, mut frame: impl FnMut(usize) -> (Duration, usize, usize)) {
    for at in 0..50 {
        frame(at);
    }
    let mut times: Vec<_> = (0..FRAMES).map(|at| frame(at).0).collect();
    let [median, ninth] = shares(&mut times);
    let ((_, drawn, items), taken) = counted(|| frame(FRAMES));
    println!(
        "  {what}: {median:.3} ms, 90th percentile {ninth:.3}; {drawn} drawn, {items} items, {} \
         allocations",
        taken.calls
    );
}

pub fn run() {
    let mut draws = Draws::new(SIZE);
    rows(&mut draws);
    commands(&mut draws);
}

fn rows(draws: &mut Draws) {
    println!("a list of 10,000 rows, 45 in view, each a field and a button; a person in one");
    let (mut ui, root) = window();
    let mut entries: Vec<Key> = (0..10_000_u64).map(Key::from).collect();
    let mut shown: Rc<[Key]> = entries.iter().cloned().collect();
    let mut revision = 0;
    let build = |ui: &mut Ui, revision: u64, shown: &Rc<[Key]>| {
        ui.build(root, revision, |children| {
            let list = List {
                entries: Rc::clone(shown),
                row: 24.0,
            };
            let list = Element::from(list).style(|s| {
                s.width(Dimension::Pixels(600.0))
                    .height(Dimension::Pixels(1080.0))
                    .shrink(0.0)
            });
            children.add("list", list, |rows| {
                for key in rows.wanted() {
                    let name = format!("Task {key}");
                    rows.add(key, Element::container(), |row| {
                        let name =
                            field::text_field(&name).style(|s| s.width(Dimension::Pixels(300.0)));
                        row.add("name", name, |_| {});
                        row.add("done", button("Done"), |_| {});
                    });
                }
            });
        });
    };
    for _ in 0..4 {
        build(&mut ui, revision, &shown);
        ui.frame(TargetId::MAIN);
    }
    let edited = ui.element_by_path("main/list/#5/name");
    let edited = edited.unwrap_or_else(|| {
        let list = ui.element_by_path("main/list").expect("a list");
        ui.children(ui.children(list)[5])[0]
    });
    ui.set_focus(Some(edited));
    for what in ["still", "a letter typed", "a row moved across it"] {
        report(what, |at| {
            let ((list, stats), took) = timed(|| {
                match what {
                    "a letter typed" => types(&mut ui, at),
                    "a row moved across it" => {
                        let row = entries.remove(if at % 2 == 0 { 2 } else { 8 });
                        entries.insert(if at % 2 == 0 { 8 } else { 2 }, row);
                        shown = entries.iter().cloned().collect();
                        revision += 1;
                    }
                    _ => {}
                }
                build(&mut ui, revision, &shown);
                ui.frame(TargetId::MAIN)
            });
            ui.take_actions();
            let (drawing, items) = draws.draw(&ui, &list);
            (took + drawing, stats.painted, items)
        });
    }
}

fn commands(draws: &mut Draws) {
    println!("a palette of 100 commands, open");
    let (mut ui, root) = window();
    let names: Vec<String> = (0..100).map(|at| format!("Command {at}")).collect();
    let id = |name: &str| name.replace(' ', "_").to_lowercase();
    let each = names
        .iter()
        .map(|name| Declaration::new(id(name), name.clone(), "file").described("Does it."));
    let actions = Actions::new(each).expect("a set of actions");
    let calls = names.iter().map(|name| {
        (
            name.clone(),
            actions.bare_call(&id(name)).expect("declared"),
        )
    });
    let calls = calls.collect();
    ui.set_actions(actions);
    let mut opener = None;
    ui.build(root, 0, |children| {
        opener = Some(children.add_slot("opener", button("Commands")));
    });
    let opener = opener.expect("built");
    ui.frame(TargetId::MAIN);
    let signals = Signals::new(Waker::noop().clone());
    let open = signals.enter(|| palette(opener, signals::signal(calls)));
    signals.enter(|| open.set(true));
    let mut now = 1_000_000_000_u64;
    let mut frame = |ui: &mut Ui, change: &dyn Fn(&mut Ui)| {
        now += 4_000_000;
        let ((list, stats), took) = timed(|| {
            change(ui);
            signals.dispatch(ui);
            signals.update(ui, Instant::from_nanos(now));
            signals.enter(|| ui.frame(TargetId::MAIN))
        });
        let (drawing, items) = draws.draw(ui, &list);
        (took + drawing, stats.painted, items)
    };
    for _ in 0..4 {
        frame(&mut ui, &|_| {});
    }
    assert!(ui.focus().is_some(), "its field has the focus");
    for what in ["still", "an arrow", "a letter typed or erased"] {
        report(what, |at| {
            frame(&mut ui, &|ui| match what {
                "an arrow" => press(ui, Pressed::Named(NamedKey::ArrowDown), None),
                "a letter typed or erased" => types(ui, at),
                _ => {}
            })
        });
    }
}
