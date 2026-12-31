//! Runs once, without uwui's interface, and writes what each other start of it was given.
//!
//! `cargo run -p uwui-one-instance --example once -- [anything]`, then the same in another terminal.

use std::error::Error;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::Instant;

use uwui_one_instance::Claim;
use uwui_system::{Identity, System};

/// Wakes the program's one thread.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let system = System::new(Identity::new("org.example.Once")?);
    let begun = Instant::now();
    let claimed = uwui_one_instance::claim(&system);
    let took = begun.elapsed();
    let mut starts = match claimed {
        Claim::First(starts) => starts,
        Claim::Given => {
            println!("given to the one that runs, in {took:?}");
            return Ok(());
        }
        Claim::Alone(why) => {
            println!("alone, after {took:?}: {why}");
            return Ok(());
        }
    };
    println!("the first, after {took:?}");
    while let Some(start) = wait(&system, starts.next()) {
        println!(
            "started again with {:?} in {:?}",
            start.arguments(),
            start.folder()
        );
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

    // What it took is answered: it goes on.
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

/// Sleeps until another start wakes this thread.
#[cfg(not(target_os = "linux"))]
fn sleep(system: &System) {
    // What it took is answered: it goes on.
    #[cfg(windows)]
    system.speak();
    #[cfg(not(windows))]
    let _ = system;
    thread::park();
}
