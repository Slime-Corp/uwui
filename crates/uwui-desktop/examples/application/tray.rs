//! `icon`: the program's icon in the tray, by which a person comes back to it once it has no window.

use std::cell::RefCell;
use std::rc::Rc;

use uwui::tasks::spawn;
use uwui::tree::Ui;
use uwui_desktop::Windows;
use uwui_tray::{Entry, Icon, Tray};

use super::notices::disc;
use super::view::Shown;

/// The sides of the icon's images, in pixels: what a bar shows at the usual densities.
const SIDES: [u32; 4] = [16, 24, 32, 48];

/// The program's icon, once it had one.
#[derive(Default)]
pub struct InTheTray(Option<Mine>);

#[derive(Clone)]
struct Mine {
    tray: Tray,
    says: Rc<RefCell<Says>>,
}

/// What the icon says now.
#[derive(Clone, Default)]
struct Says {
    tooltip: String,
    quiet: bool,
}

impl InTheTray {
    /// Does what `command` asks, where it is of the icon: whether it is.
    pub fn takes(&mut self, command: &str, ui: &Ui, windows: &Windows, shown: Shown) -> bool {
        if command == "icon" {
            println!("hiding the icon");
            if let Some(mine) = &self.0 {
                mine.tray.hide();
            }
            return true;
        }
        let Some(tooltip) = command.strip_prefix("icon ") else {
            return false;
        };
        println!("showing the icon");
        let mine = match (&self.0, windows.system()) {
            (Some(mine), _) => mine,
            (None, Ok(system)) => {
                let mine = Mine {
                    tray: Tray::new(&system, "uwui application"),
                    says: Rc::default(),
                };
                mine.follow(ui, shown);
                self.0.insert(mine)
            }
            (None, Err(error)) => {
                println!("no icon: {error}");
                return true;
            }
        };
        tooltip.clone_into(&mut mine.says.borrow_mut().tooltip);
        mine.show();
        true
    }
}

impl Mine {
    fn show(&self) {
        let Says { tooltip, quiet } = self.says.borrow().clone();
        let [first, others @ ..] = SIDES.map(disc);
        let icon = (others.into_iter()).fold(Icon::new(first), Icon::image);
        let icon = (icon.tooltip(tooltip))
            .entry(Entry::new("open", "Open"))
            .entry(Entry::new("quiet", "Quiet").checked(quiet))
            .separator()
            .entry(Entry::new("quit", "Quit"));
        if let Err(error) = self.tray.show(icon) {
            println!("no icon: {error}");
        }
    }

    /// Says each press for as long as the program runs, and does what it asks.
    fn follow(&self, ui: &Ui, shown: Shown) {
        let mine = self.clone();
        ui.in_scope(|| {
            spawn(async move {
                loop {
                    let press = mine.tray.pressed().await;
                    println!("pressed {} of the icon", press.entry().unwrap_or("nothing"));
                    match press.entry() {
                        None | Some("open") => shown.called.set(Some(press.token().clone())),
                        Some("quiet") => {
                            mine.says.borrow_mut().quiet ^= true;
                            mine.show();
                        }
                        _ => shown.quits.set(true),
                    }
                }
            });
        });
    }
}
