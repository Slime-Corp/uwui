//! Asks for files in the system's own window, without uwui's interface, and writes what was chosen.
//!
//! `cargo run -p uwui-file-dialogs --example choose -- one|several|folder|save [the folder to begin in]`

use std::error::Error;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use uwui_file_dialogs::FileDialog;
use uwui_system::{Identity, System};

/// Wakes the program's one thread.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let system = System::new(Identity::new("org.example.Choose")?);
    let mut arguments = std::env::args().skip(1);
    let what = arguments.next().unwrap_or_default();
    let mut dialog = FileDialog::new().title(format!("Choose: {what}"));
    if let Some(folder) = arguments.next() {
        dialog = dialog.folder(folder);
    }
    let one = |file: Option<PathBuf>| file.map(|file| vec![file]);
    let chosen = match &*what {
        "one" => one(wait(&system, dialog.open(&system))?),
        "several" => wait(&system, dialog.open_several(&system))?,
        "folder" => one(wait(&system, dialog.open_folder(&system))?),
        "save" => one(wait(&system, dialog.save(&system, "notes.txt"))?),
        _ => return Err("say what to choose: one, several, folder or save".into()),
    };
    match chosen {
        Some(files) => files.iter().for_each(|file| println!("{}", file.display())),
        None => println!("nothing"),
    }
    Ok(())
}

/// What `future` gives. A program with a loop has a task await it, and its loop turn the system.
fn wait<T>(system: &System, future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(given) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
            return given;
        }
        sleep(system);
    }
}

/// Sleeps until the desktop says something.
#[cfg(target_os = "linux")]
fn sleep(system: &System) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};

    // The turn's work is done, and the program goes on: another function of the system may have something to say.
    system.speak();
    let due = system.due().and_then(|due| Timespec::try_from(due).ok());
    let waited = match system.watched() {
        Some((socket, writes)) => {
            let mut flags = PollFlags::IN;
            flags.set(PollFlags::OUT, writes);
            poll(&mut [PollFd::new(&*socket, flags)], due.as_ref())
        }
        None => poll(&mut [], due.as_ref()),
    };
    // A signal ends the wait early: the next turn waits again.
    if waited.is_ok() {
        system.read();
    }
}

/// Sleeps until the person answered: a thread of the crate's own shows the window, and wakes this one.
#[cfg(not(target_os = "linux"))]
fn sleep(_: &System) {
    thread::park();
}
