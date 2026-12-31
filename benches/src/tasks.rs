//! Tasks: what one holds of memory and allocates, what those that wait cost, a burst of messages read, a live
//! value drawn, and how long another thread's message takes to be shown.

use std::future::pending;
use std::sync::{Arc, mpsc};
use std::task::{Wake, Waker};
use std::time::Duration;

use uwui::host::TargetId;
use uwui::live::LiveValue;
use uwui::signals::Signal;
use uwui::tasks::{channel, sleep, spawn};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, Ui};

use crate::allocations::counted;
use crate::editor::{SCREEN, column, give_screen};
use crate::measure::{Context, RUNS, Row, timed, times};
use crate::text::{latin, latin_style};

const MANY: u32 = 10_000;

/// The tasks that wait while something else happens.
const WAITING: usize = 1_000;

/// Longer than the interface leaves between two turns of its tasks.
const APART: Duration = Duration::from_millis(5);

/// An interface, and the time that its host gave last.
struct Page {
    ui: Ui,
    now: Instant,
}

impl Page {
    fn new() -> Result<Self, String> {
        Ok(Self {
            ui: Ui::new(latin()?),
            now: Instant::ZERO,
        })
    }

    fn wake(&mut self) {
        self.now += APART;
        self.ui.set_now(self.now);
        self.ui.settle();
    }

    /// The elements that the next frame draws.
    fn frame(&mut self) -> usize {
        self.now += APART;
        let shown = FrameShown::simulated(self.now);
        self.ui.set_frame_shown(TargetId::MAIN, shown);
        self.ui.frame(TargetId::MAIN).1.painted
    }
}

/// What a task holds while it waits, and what it allocates from its start to its end.
fn memory() -> Result<Vec<Row>, String> {
    let many = u64::from(MANY);
    let mut page = Page::new()?;
    let ((), waits) = counted(|| {
        page.ui
            .in_scope(|| (0..MANY).for_each(|_| spawn(pending())));
        page.wake();
    });

    let mut page = Page::new()?;
    let sleeps = |page: &mut Page| {
        page.ui
            .in_scope(|| (0..MANY).for_each(|_| spawn(sleep(APART))));
        page.wake();
        page.wake();
        page.wake();
    };
    // The room that the lists take stays, for those that follow.
    sleeps(&mut page);
    let ((), whole) = counted(|| sleeps(&mut page));
    Ok(vec![
        Row::count(
            "bytes held by a task that waits",
            (waits.taken - waits.freed) / many,
        ),
        Row::count(
            "allocations of a task that sleeps once, then ends",
            whole.calls / many,
        ),
        Row::count(
            "bytes still held once 10,000 tasks ended",
            whole.taken.saturating_sub(whole.freed),
        ),
    ])
}

/// A view with a label that a task writes, a meter, and [`WAITING`] tasks that wait for nothing.
fn at_rest(context: &Context) -> Result<Vec<Row>, String> {
    let mut page = Page::new()?;
    give_screen(&mut page.ui);
    let level = LiveValue::new(0.0);
    let shown = level.clone();
    let root = page.ui.add_root("main", SCREEN, column);
    page.ui.view(root, |children| {
        (0..WAITING).for_each(|_| spawn(pending()));
        children.add("level", Element::progress(shown), |_| {});
    });
    page.frame();
    let mut heard = 0.0_f32;
    let mut change = |page: &mut Page| {
        heard = (heard + 0.1) % 1.0;
        level.set(heard);
        page.frame()
    };
    for _ in 0..20 {
        change(&mut page);
    }
    let (drawn, live) = counted(|| change(&mut page));
    let ((), wake) = counted(|| page.wake());
    let runs = context.runs(RUNS);
    let wakes = times(runs, || page.wake());
    let lives = times(runs, || change(&mut page));
    let mut rows = vec![
        Row::count(
            "elements drawn by the frame after a live value changed",
            drawn,
        ),
        Row::count(
            "allocations of the frame after a live value changed",
            live.calls,
        ),
        Row::count("allocations of a wake while 1,000 tasks wait", wake.calls),
    ];
    rows.extend(Row::times("a wake while 1,000 tasks wait", &wakes));
    rows.extend(Row::times("the frame after a live value changed", &lives));
    Ok(rows)
}

/// A burst of messages, each written in a signal that a label follows: the wake that reads them all, whose
/// share of the time no clock bounds here.
fn burst(context: &Context) -> Result<Vec<Row>, String> {
    let mut page = Page::new()?;
    let (sender, receiver) = channel(MANY as usize);
    let count = page.ui.in_scope(|| Signal::new(0_u32));
    page.ui.in_scope(|| {
        spawn(async move {
            while let Some(message) = receiver.recv().await {
                count.update(|count| *count = count.wrapping_add(message));
            }
        });
    });
    page.wake();
    let mut series = Vec::new();
    for _ in 0..context.runs(RUNS) {
        for message in 0..MANY {
            sender.try_send(message).map_err(|full| full.to_string())?;
        }
        series.push(timed(|| page.wake()).1);
    }
    Ok(Row::times("the wake that reads 10,000 messages", &series).into())
}

struct Parked(std::thread::Thread);

impl Wake for Parked {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// From another thread's send to the display list that shows its message, the host at rest, on its own clock.
fn across_threads(context: &Context) -> Result<Vec<Row>, String> {
    let start = std::time::Instant::now();
    let read = move || Instant::ZERO + start.elapsed();
    let mut ui = Ui::new(latin()?);
    ui.set_waker(Waker::from(Arc::new(Parked(std::thread::current()))));
    ui.set_clock(read);
    give_screen(&mut ui);
    let root = ui.add_root("main", SCREEN, column);
    let (sender, receiver) = channel(1);
    ui.view(root, |children| {
        let shown = Signal::new(start);
        let text = latin_style();
        let label = Element::label(move || format!("{:?}", shown.get()));
        let label = label.style(|s| s.fonts(text.fonts).locale(text.locale));
        children.add("shown", label, |_| {});
        spawn(async move {
            while let Some(sent) = receiver.recv().await {
                shown.set(sent);
            }
        });
    });
    ui.set_now(read());
    ui.frame(TargetId::MAIN);

    let (go, asked) = mpsc::channel::<()>();
    let (tell, sent) = mpsc::channel();
    std::thread::spawn(move || {
        while asked.recv().is_ok() {
            std::thread::sleep(APART);
            let now = std::time::Instant::now();
            if sender.try_send(now).is_err() || tell.send(now).is_err() {
                return;
            }
        }
    });
    let mut series = Vec::new();
    for _ in 0..context.runs(RUNS) {
        go.send(()).map_err(|gone| gone.to_string())?;
        while !ui.needs_frame(TargetId::MAIN) {
            std::thread::park();
            ui.set_now(read());
            ui.settle();
        }
        ui.frame(TargetId::MAIN);
        let shown = std::time::Instant::now();
        series.push(shown - sent.recv().map_err(|gone| gone.to_string())?);
    }
    Ok(Row::times(
        "from another thread's send to the frame that shows it",
        &series,
    )
    .into())
}

/// What tasks cost.
pub fn tasks(context: &Context) -> Result<Vec<Row>, String> {
    let mut rows = memory()?;
    rows.extend(at_rest(context)?);
    rows.extend(burst(context)?);
    rows.extend(across_threads(context)?);
    Ok(rows)
}
