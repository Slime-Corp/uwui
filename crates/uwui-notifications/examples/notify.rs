//! Shows a notification, without uwui's interface, and writes what the person pressed.
//!
//! `cargo run -p uwui-notifications --example notify -- <title> [text] [the label of each button]…`. It is replaced by another after
//! the first press, then withdrawn by the next.

use std::error::Error;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::Instant;

use uwui_notifications::{Image, Notification, Notifications};
use uwui_system::{Identity, System};

/// Wakes the program's one thread.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let title = arguments.next().ok_or("say a title")?;
    let mut notification = Notification::new(title)
        .text(arguments.next().unwrap_or_default())
        .image(Image::new(64, 64, squares())?);
    for label in arguments {
        notification = notification.button(label.clone(), label);
    }
    let system = System::new(Identity::new("org.example.Notify")?);
    let notifications = Notifications::new(&system, "Notify");
    let begun = Instant::now();
    wait(&system, notifications.show("example", notification))?;
    println!("shown, in {:?}", begun.elapsed());
    say(&wait(&system, notifications.pressed()));

    let again = Notification::new("Pressed").text("Press this one too: <b>&amp;");
    wait(&system, notifications.show("example", again))?;
    say(&wait(&system, notifications.pressed()));
    Ok(())
}

fn say(press: &uwui_notifications::Press) {
    println!(
        "pressed {:?}, button {:?}, {:?}",
        press.notification(),
        press.button(),
        press.token()
    );
}

/// Four squares, one of which shows what is behind.
fn squares() -> Vec<u8> {
    let colour = |place: u32| match (place % 64 < 32, place / 64 < 32) {
        (true, true) => [46, 160, 100, 255],
        (false, true) => [70, 90, 220, 255],
        (true, false) => [220, 90, 70, 255],
        (false, false) => [0; 4],
    };
    (0..64 * 64).flat_map(colour).collect()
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

    // What the program asked since the last turn goes now.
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

/// Sleeps until a press wakes this thread.
#[cfg(not(target_os = "linux"))]
fn sleep(_: &System) {
    thread::park();
}
