//! Puts an icon in the tray, without uwui's interface, and writes what the person pressed.
//!
//! `cargo run -p uwui-tray --example tray`. Its menu greys a line, marks another as it is pressed, hides the icon for three seconds, and
//! ends the program.

use std::error::Error;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::Duration;

use uwui_system::{Identity, System};
use uwui_tray::{Entry, Icon, Image, ImageError, Tray};

/// Wakes the program's one thread.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let system = System::new(Identity::new("org.example.Tray")?);
    let tray = Tray::new(&system, "Tray");
    let mut quiet = false;
    loop {
        tray.show(icon(quiet)?)?;
        let press = wait(&system, tray.pressed());
        println!("pressed {:?}, {:?}", press.entry(), press.token());
        match press.entry() {
            Some("quiet") => quiet = !quiet,
            Some("hide") => {
                tray.hide();
                // A program with a loop goes on meanwhile.
                turn(&system);
                thread::sleep(Duration::from_secs(3));
            }
            Some("quit") => return Ok(()),
            _ => {}
        }
    }
}

fn icon(quiet: bool) -> Result<Icon, ImageError> {
    let icon = [24, 32, 48].into_iter().try_fold(
        Icon::new(disc(16)?).tooltip(if quiet { "Quiet" } else { "Three to do" }),
        |icon, side| Ok(icon.image(disc(side)?)),
    )?;
    Ok(icon
        .entry(Entry::new("open", "Open my_notes & more"))
        .entry(Entry::new("quiet", "Quiet").checked(quiet))
        .entry(Entry::new("grey", "Nothing to send").disabled())
        .separator()
        .entry(Entry::new("hide", "Hide for three seconds"))
        .entry(Entry::new("quit", "Quit")))
}

/// A disc whose edge lets what is behind show through, its left half of one colour and its right of another.
fn disc(side: u32) -> Result<Image, ImageError> {
    let middle = f64::from(side) / 2.0;
    let pixel = |place: u32| {
        let (x, y) = (f64::from(place % side) + 0.5, f64::from(place / side) + 0.5);
        let inside = (middle - (x - middle).hypot(y - middle) + 0.5).clamp(0.0, 1.0);
        let [red, green, blue] = if x < middle {
            [46, 160, 100]
        } else {
            [220, 90, 70]
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to 255"
        )]
        let opacity = (inside * 255.0).round() as u8;
        [red, green, blue, opacity]
    };
    Image::new(
        side,
        side,
        (0..side * side).flat_map(pixel).collect::<Vec<u8>>(),
    )
}

/// What `future` gives. A program with a loop has a task await it, and its loop turn the system.
fn wait<T>(system: &System, future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut future = pin!(future);
    loop {
        if let Poll::Ready(given) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
            return given;
        }
        sleep(system, None);
    }
}

/// Gives the system what the program asked, without waiting.
fn turn(system: &System) {
    sleep(system, Some(Duration::ZERO));
}

/// Sleeps until the desktop says something, `most` at most.
#[cfg(target_os = "linux")]
fn sleep(system: &System, most: Option<Duration>) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};

    // What the program asked since the last turn goes now.
    system.speak();
    let due = [system.due(), most].into_iter().flatten().min();
    let due = due.and_then(|due| Timespec::try_from(due).ok());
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

/// Sleeps until a press wakes this thread, `most` at most.
#[cfg(not(target_os = "linux"))]
fn sleep(_: &System, most: Option<Duration>) {
    match most {
        Some(most) => thread::park_timeout(most),
        None => thread::park(),
    }
}
