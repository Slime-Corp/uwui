//! Tasks: what a program does over time, on the interface's thread, without ever holding it.
//!
//! A task waits, for a time ([`sleep`]), for a message of another thread ([`channel()`]), for the next
//! frame ([`next_frame`]), then writes the [signals](crate::signals) that the interface follows:
//!
//! ```
//! use std::time::Duration;
//!
//! use uwui::signals::Signal;
//! use uwui::tasks::{channel, sleep, spawn};
//! use uwui::tree::{Children, Element};
//!
//! fn songs(children: &mut Children<'_>) {
//!     let found = Signal::new(Vec::new());
//!     let saved = Signal::new(false);
//!     let (sender, songs) = channel(64);
//!     std::thread::spawn(move || {
//!         for song in ["Blue Train", "Naima"] {
//!             // Fails once the view is gone: nobody wants the others.
//!             if sender.send_blocking(song).is_err() {
//!                 return;
//!             }
//!         }
//!     });
//!     spawn(async move {
//!         while let Some(song) = songs.recv().await {
//!             found.update(|found| found.push(song));
//!         }
//!     });
//!     children.add("count", Element::label(move || format!("{} songs", found.with(Vec::len))), |_| {});
//!     let save = Element::button("Save").on_press(move |_| {
//!         saved.set(true);
//!         spawn(async move {
//!             sleep(Duration::from_secs(2)).await;
//!             saved.set(false);
//!         });
//!     });
//!     children.add("save", save, |_| {});
//! }
//! # let mut ui = uwui::tree::Ui::new(uwui::text::Fonts::new());
//! # let on = uwui::tree::RootSettings::on(uwui::host::TargetId::MAIN);
//! # let root = ui.add_root("main", on, |s| s);
//! # ui.view(root, songs);
//! ```
//!
//! - **A task goes with what starts it,** as a signal does: the view, a child made again, the element of a
//!   handler. It is then cancelled where it waits, and what it holds is dropped. An
//!   [`effect`](crate::signals::effect) that starts one starts it anew each time that it runs, the one
//!   before cancelled: a search that waits for the person to stop typing. A task that a task starts
//!   goes with what the first goes with.
//! - **Tasks run after the person's input, before the frame,** each once a frame at most; what follows the
//!   signals that they wrote runs once, after them. A window that no one sees runs its tasks and draws
//!   nothing.
//! - **Nothing of a task's may block:** a file read or a long computation goes on another thread, which
//!   gives what it has by a channel. The crate `uwui-work` does so in one call.
//! - **Other threads hold a channel's sender, never a signal.** [`channel()`] keeps each message, up to a
//!   number; [`latest`] keeps the last alone. A value that moves at each frame, a level of sound, needs no
//!   task: a [`LiveValue`](crate::live::LiveValue).
//! - **Any future runs in a task,** another library's channel too, unless it needs that library's own
//!   executor. One that never waits, always ready, would hold the interface: uwui's channels alone know
//!   when a task has taken its share of the frame's time.

use std::future::Future;
use std::panic::Location;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

mod channel;
mod latest;
mod receiving;
mod timers;
pub(crate) mod turns;
pub(crate) mod woken;

pub use channel::{Receiver, Recv, Sender, Sending, TrySendError, channel};
pub use latest::{LatestReceiver, LatestRecv, LatestSender, latest};
pub use receiving::Closed;

use crate::signals::{graph, making};
use crate::time::Instant;

/// Starts `task` on the interface's thread, which runs it from the next frame, or wake, on. It goes with
/// what makes it, cancelled where it waits.
///
/// In a debug build, the builder of a live child tried again for nothing starts none.
///
/// # Panics
///
/// Outside a view, a handler, an effect, a task and [`Ui::in_scope`](crate::tree::Ui::in_scope).
#[track_caller]
pub fn spawn(task: impl Future<Output = ()> + 'static) {
    let at = Location::caller();
    making("a task", at).spawn(Box::pin(task), at);
}

/// Waits for `time`, from when it is first awaited, on the clock of the task's root: the host's, unless the
/// host gave that root a clock of its own, which a game pauses or slows
/// ([`Ui::set_root_clock`](crate::tree::Ui::set_root_clock)). A task made in
/// [`Ui::in_scope`](crate::tree::Ui::in_scope) follows the host's. Time goes on while the machine sleeps.
///
/// It lets at least the frame under way go by, even for no time. The host wakes for it without a frame, as
/// soon as its platform lets it.
///
/// # Panics
///
/// Awaited elsewhere than in a task of the interface.
pub fn sleep(time: Duration) -> Sleep {
    Sleep { time, timer: None }
}

/// The wait of [`sleep`].
#[derive(Debug)]
#[must_use = "it waits only once it is awaited"]
pub struct Sleep {
    time: Duration,
    /// Once it waits.
    timer: Option<turns::Timer>,
}

impl Future for Sleep {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if let Some(timer) = &self.timer {
            return timer.poll(context.waker());
        }
        let graph = polling("sleep");
        self.timer = Some(graph.tasks.timer(self.time, context.waker()));
        Poll::Pending
    }
}

/// Waits for the next frame of the window that shows what started the task, and gives the time at which
/// that frame shows: for what a program works out at each frame. The window draws frames for as long as a
/// task waits so, none while no one sees it. What moves by a style, a transition, needs no task.
///
/// A task made in [`Ui::in_scope`](crate::tree::Ui::in_scope) waits for the first window's.
///
/// # Panics
///
/// Awaited elsewhere than in a task of the interface.
pub fn next_frame() -> NextFrame {
    NextFrame { waits: None }
}

/// The wait of [`next_frame`].
#[derive(Debug)]
#[must_use = "it waits only once it is awaited"]
pub struct NextFrame {
    waits: Option<turns::FrameWait>,
}

impl Future for NextFrame {
    type Output = Instant;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Instant> {
        if let Some(waits) = &self.waits {
            return waits.poll(context.waker());
        }
        let graph = polling("next_frame");
        self.waits = Some(graph.tasks.frame_wait(context.waker()));
        Poll::Pending
    }
}

/// The graph whose task is polled now, which awaits `what`.
fn polling(what: &str) -> std::rc::Rc<graph::Graph> {
    graph::current()
        .filter(|graph| graph.tasks.is_polling())
        .unwrap_or_else(|| {
            panic!(
                "`{what}` is awaited outside a task of the interface\n  fix: await it in what \
                 `uwui::tasks::spawn` is given"
            )
        })
}
