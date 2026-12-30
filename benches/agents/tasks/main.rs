//! Every task's answer, judged by its hidden tests, for `scripts/agent-bench.py check`.
//!
//! An answer holds its own mistakes: where it asks [`fault`], it does as an agent that misread uwui, or
//! the brief, would. The check runs the hidden tests on the answer as it stands, which they pass, then
//! once for each of its mistakes and once on what the agent starts from, which they fail as the
//! task's `task.toml` says; those that hold on the start are run on a program that does nothing too. So a
//! hidden test is known to see what it is there for.

use std::error::Error;

use uwui::host::TargetId;
use uwui::tree::Ui;
use uwui_desktop::testing::{self, Role, Tested, Windowless};
use uwui_desktop::{App as Application, Asked, Close, WindowSettings, Windows};

#[path = "../../../crates/uwui-desktop/examples/application/look.rs"]
mod look;
/// What an agent starts from where its task gives no program.
#[path = "../project/src/program.rs"]
mod program;

mod common;

mod actions_menu;
mod close_unsaved;
mod confirm_delete;
mod contacts;
mod dead_buttons;
mod full_order;
mod pager;
mod shopping_list;
mod sign_up;
mod silent_load;
mod sort_songs;
mod sound_settings;
mod split_the_bill;
mod stale_total;
mod star_rating;
mod tag_field;
mod task_board;
mod total_window;
mod undo;
mod wrong_section;

/// Whether the answer is to make the mistake `name`.
fn fault(name: &str) -> bool {
    std::env::var("AGENT_BENCH_FAULT").is_ok_and(|asked| asked == name)
}

/// The program that the tests run on in the answer's place, if any.
fn in_its_place<Start: Application + Default + 'static>() -> Option<Box<dyn Application>> {
    match std::env::var("AGENT_BENCH_PROGRAM").as_deref() {
        Ok("start") => Some(Box::new(Start::default())),
        Ok("empty") => Some(Box::new(program::Program::default())),
        _ => None,
    }
}

/// The program under test.
type App = Tested<Windowless<Any>>;

/// An answer, or a start: one type for the hidden tests, whatever they run on.
struct Any(Box<dyn Application>);

fn opened(program: Box<dyn Application>) -> App {
    // As `project/src/lib.rs`.
    let window = WindowSettings::new("Program", "org.example.Program").size(900, 640);
    testing::open(look::look(), window, Any(program))
}

/// Has a task's hidden tests open its answer, or what its agent starts from.
macro_rules! judged {
    ($answer:path, $start:path) => {
        use crate::{App, Role};

        fn open() -> App {
            let asked = crate::in_its_place::<$start>();
            crate::opened(asked.unwrap_or_else(|| Box::new(<$answer>::default())))
        }
    };
}
use judged;

impl Application for Any {
    fn start(&mut self, ui: &mut Ui, windows: &mut Windows) -> Result<(), Box<dyn Error>> {
        self.0.start(ui, windows)
    }

    fn step(&mut self, ui: &mut Ui, windows: &mut Windows) {
        self.0.step(ui, windows);
    }

    fn close_requested(&mut self, ui: &mut Ui, windows: &mut Windows, asked: Asked) -> Close {
        self.0.close_requested(ui, windows, asked)
    }

    fn window_closed(&mut self, ui: &mut Ui, windows: &mut Windows, target: TargetId) {
        self.0.window_closed(ui, windows, target);
    }

    fn stays_open(&self) -> bool {
        self.0.stays_open()
    }

    fn reopened(&mut self, ui: &mut Ui, windows: &mut Windows) {
        self.0.reopened(ui, windows);
    }

    fn stop(&mut self, ui: &mut Ui) {
        self.0.stop(ui);
    }
}
