//! `tell` and `untell`: the system's notifications, whose press brings the window to the front.

use uwui::tasks::spawn;
use uwui::tree::Ui;
use uwui_desktop::Windows;
use uwui_notifications::{Image, Notification, Notifications};

use super::view::Shown;

/// The side of the image that each shows, in pixels.
const SIDE: u32 = 48;

/// The program's notifications, once it told of something.
#[derive(Default)]
pub struct Notices(Option<Notifications>);

impl Notices {
    /// Does what `command` asks, where it is of a notification: whether it is.
    pub fn takes(&mut self, command: &str, ui: &Ui, windows: &Windows, shown: Shown) -> bool {
        let mut words = command.splitn(3, ' ');
        match (words.next(), words.next(), words.next()) {
            (Some("tell"), Some(name), Some(title)) => {
                println!("telling of {name}");
                self.tell(name.to_owned(), title, ui, windows, shown);
            }
            (Some("untell"), Some(name), None) => {
                println!("telling of {name} no more");
                if let Some(notifications) = &self.0 {
                    notifications.withdraw(name);
                }
            }
            _ => return false,
        }
        true
    }

    fn tell(&mut self, name: String, title: &str, ui: &Ui, windows: &Windows, shown: Shown) {
        let notifications = match (&self.0, windows.system()) {
            (Some(notifications), _) => notifications.clone(),
            (None, Ok(system)) => {
                let notifications = Notifications::new(&system, "uwui application");
                follow(ui, notifications.clone(), shown);
                self.0.insert(notifications).clone()
            }
            (None, Err(error)) => {
                println!("cannot tell of {name}: {error}");
                return;
            }
        };
        let notification = Notification::new(title)
            .text("Keep it, or remove it from the list?")
            .image(disc(SIDE))
            .button("keep", "Keep")
            .button("remove", "Remove");
        let answer = notifications.show(name.clone(), notification);
        ui.in_scope(|| {
            spawn(async move {
                match answer.await {
                    Ok(()) => println!("told of {name}"),
                    Err(error) => println!("cannot tell of {name}: {error}"),
                }
            });
        });
    }
}

/// Says each press for as long as the program runs, and brings a window to the front for it.
fn follow(ui: &Ui, notifications: Notifications, shown: Shown) {
    ui.in_scope(|| {
        spawn(async move {
            loop {
                let press = notifications.pressed().await;
                let name = press.notification();
                match press.button() {
                    Some(button) => println!("pressed {button} of {name}"),
                    None => println!("pressed {name}"),
                }
                shown.called.set(Some(press.token().clone()));
            }
        });
    });
}

/// A disc of two colours, on nothing, `side` pixels wide.
pub fn disc(side: u32) -> Image {
    let middle = f64::from(side) / 2.0;
    let pixels: Vec<u8> = (0..side * side)
        .flat_map(|place| {
            let [x, y] = [place % side, place / side].map(|at| f64::from(at) + 0.5 - middle);
            let opacity = (middle - x.hypot(y)).clamp(0.0, 1.0) * 255.0;
            let [red, green, blue] = if x < 0.0 {
                [46, 160, 100]
            } else {
                [70, 90, 220]
            };
            [red, green, blue, opacity as u8]
        })
        .collect();
    Image::new(side, side, pixels).expect("its sides are good")
}
