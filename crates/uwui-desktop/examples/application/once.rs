//! `--once`: the program runs once, and its window comes to the front for each other start of it.

use uwui::host::TargetId;
use uwui::tasks::spawn;
use uwui::tree::Ui;
use uwui_desktop::Windows;
use uwui_one_instance::{Claim, Starts};
use uwui_system::{Identity, System};

use super::view::Shown;

/// Whether this start is the first: its tie to the system, by which the others reach it, and those others. It ends the process
/// where another runs, before anything is opened. `name` is the program's.
pub fn claim(name: &str) -> (System, Option<Starts>) {
    let identity = Identity::new(name).expect("the example's name is good");
    let system = System::new(identity);
    match uwui_one_instance::claim(&system) {
        Claim::First(starts) => (system, Some(starts)),
        Claim::Given => {
            println!("given to the one that runs");
            std::process::exit(0);
        }
        Claim::Alone(why) => {
            println!("running alone: {why}");
            (system, None)
        }
    }
}

/// Takes the next starts for as long as the program runs: the files that each names join the list.
pub fn follow(ui: &Ui, mut starts: Starts, shown: Shown) {
    ui.in_scope(|| {
        spawn(async move {
            while let Some(start) = starts.next().await {
                let given: Vec<_> = (start.arguments().iter())
                    .map(|argument| argument.to_string_lossy().into_owned())
                    .collect();
                println!("started again with {}", given.join(" "));
                for name in given.into_iter().filter(|name| !name.starts_with("--")) {
                    shown.rows.push(shown.rows.len(), name);
                }
                shown.called.set(Some(start.token().clone()));
            }
            println!("no more starts come");
        });
    });
}

/// Brings the first window that is open to the front for the last start, or the last notification or icon pressed.
pub fn step(windows: &mut Windows, shown: Shown) {
    if let Some(token) = shown.called.get() {
        shown.called.set(None);
        let target = windows
            .iter()
            .next()
            .map_or(TargetId::MAIN, |window| window.target());
        if let Some(window) = windows.get_mut(target) {
            window.bring_to_front_with(&token);
        }
    }
}
