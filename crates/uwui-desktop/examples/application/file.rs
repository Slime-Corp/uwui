//! The menu *File*'s item *Open…*: a file chosen in the system's own window.

use uwui::host::TargetId;
use uwui::tasks::spawn;
use uwui::tree::{Notification, NotificationKind, Ui};
use uwui_desktop::Windows;
use uwui_file_dialogs::FileDialog;

use super::view::Shown;

/// Shows the system's window where the person asked for it, and says why none chose.
pub fn step(ui: &mut Ui, windows: &Windows, shown: Shown) {
    if shown.file_asked.get() {
        shown.file_asked.set(false);
        choose(ui, windows, shown);
    }
    if let Some(why) = shown.refused.get() {
        shown.refused.set(None);
        let text = format!("No file can be chosen: {why}");
        ui.notify(Notification::new(NotificationKind::Error, text));
    }
}

/// Has the system show its window that chooses a file over the first window, and says what the person chose there.
fn choose(ui: &Ui, windows: &Windows, shown: Shown) {
    println!("choosing a file");
    let mut dialog = FileDialog::new().title("Open a file");
    if let Some(window) = windows.get(TargetId::MAIN) {
        dialog = dialog.over(&window.as_parent());
    }
    let answer = windows.system().map(|system| dialog.open(&system));
    ui.in_scope(|| {
        spawn(async move {
            let chosen = match answer {
                Ok(answer) => answer.await.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            match chosen {
                Ok(Some(file)) => {
                    println!("chose {}", file.display());
                    let name = file.file_name().unwrap_or(file.as_os_str());
                    shown
                        .rows
                        .push(shown.rows.len(), name.to_string_lossy().into_owned());
                }
                Ok(None) => println!("chose nothing"),
                Err(error) => {
                    println!("cannot choose a file: {error}");
                    shown.refused.set(Some(error));
                }
            }
        });
    });
}
