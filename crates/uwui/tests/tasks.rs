//! Tasks, timers, channels, live values and the time that a program reads: what waits runs when its time or
//! its message comes, without a frame that nothing asks, and never holds the interface.
//!
//! The host here has a clock that moves as the test says, and counts the wakes that it is asked for.

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use uwui::action::{Action, ActionKind, Origin};
use uwui::clock::{Every, now, time_of_day};
use uwui::host::{TargetId, TargetSize};
use uwui::live::LiveValue;
use uwui::signals::{Memo, Signal, effect};
use uwui::style::{Dimension, StyleBuilder};
use uwui::tasks::{
    Closed, LatestSender, Sender, TrySendError, channel, latest, next_frame, sleep, spawn,
};
use uwui::text::Fonts;
use uwui::theme::StyleSheet;
use uwui::time::{FrameShown, Instant, RootClock, RootTime, TimeOfDay};
use uwui::tree::{Children, Element, ElementId, FrameStats, Kind, RootSettings, Ui};

const MAIN: TargetId = TargetId::MAIN;

/// A frame at 240 Hz, rounded up: long enough for the tasks to take another turn.
const FRAME: u64 = 5;

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn at(milliseconds: u64) -> Instant {
    Instant::ZERO + ms(milliseconds)
}

#[derive(Default)]
struct Wakes(AtomicUsize);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

struct App {
    ui: Ui,
    root: ElementId,
    wakes: Arc<Wakes>,
    /// The time now, in milliseconds.
    now: u64,
}

impl App {
    fn new(view: impl FnOnce(&mut Children<'_>)) -> Self {
        let mut app = Self::empty();
        app.ui.view(app.root, view);
        app.frame();
        app
    }

    fn empty() -> Self {
        let path = format!("{}/tests/fonts/NotoSans.ttf", env!("CARGO_MANIFEST_DIR"));
        let mut fonts = Fonts::new();
        fonts
            .register(std::fs::read(path).expect("the test font"))
            .expect("a font");
        let mut ui = Ui::new(fonts);
        let sheet = "every {\n    text { style { fonts \"Noto Sans\" } }\n}\n";
        let sheet = StyleSheet::from_text("test.style.kdl", sheet);
        ui.set_style(&[sheet], &[]).expect("a style");
        ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
        let wakes = Arc::new(Wakes::default());
        ui.set_waker(Waker::from(Arc::clone(&wakes)));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        Self {
            ui,
            root,
            wakes,
            now: 0,
        }
    }

    /// Time passes, without a wake nor a frame.
    fn pass(&mut self, milliseconds: u64) {
        self.now += milliseconds;
    }

    /// What a host does at a wake, `milliseconds` later: no frame.
    fn wake(&mut self, milliseconds: u64) {
        self.pass(milliseconds);
        self.ui.set_now(at(self.now));
        self.ui.settle();
    }

    fn frame(&mut self) -> FrameStats {
        self.ui
            .set_frame_shown(MAIN, FrameShown::simulated(at(self.now)));
        self.ui.frame(MAIN).1
    }

    fn next_frame(&mut self) -> FrameStats {
        self.pass(FRAME);
        self.frame()
    }

    /// Wakes as the interface asks, until it asks for nothing.
    fn run_until_still(&mut self) {
        for _ in 0..10_000 {
            let Some(next) = self.ui.next_wake() else {
                return;
            };
            self.now = self.now.max(next.as_nanos().div_ceil(1_000_000));
            self.wake(0);
        }
        panic!("it never rests");
    }

    /// How many wakes the host was asked for since the last call.
    fn wakes(&self) -> usize {
        self.wakes.0.swap(0, Ordering::SeqCst)
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{path}"))
            .unwrap_or_else(|| panic!("no element at {path}"))
    }

    fn text(&self, path: &str) -> &str {
        match &self.ui.element(self.id(path)).expect("there").kind {
            Kind::Label(text) => text,
            other => panic!("{path} is {other:?}"),
        }
    }

    /// The share that the bar at `path` shows.
    fn share(&self, path: &str) -> f32 {
        match &self.ui.element(self.id(path)).expect("there").kind {
            Kind::Progress { share } => share.expect("a share"),
            other => panic!("{path} is {other:?}"),
        }
    }

    fn press(&mut self, path: &str) {
        let press = Action::new(Some(self.id(path)), ActionKind::Press, Origin::Person);
        self.ui.act(press);
    }
}

/// What tasks did, in order.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn note(&self, what: impl ToString) {
        self.0.borrow_mut().push(what.to_string());
    }

    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

/// Notes that what holds it is gone.
struct Gone(Log);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.note("gone");
    }
}

fn small(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(100.0))
        .height(Dimension::Pixels(20.0))
        .shrink(0.0)
}

fn count_label(children: &mut Children<'_>, count: Signal<u32>) {
    let label = Element::label(move || format!("{}", count.get())).style(small);
    children.add("count", label, |_| {});
}

/// What the call panics with.
fn panics(run: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("it panics");
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => (*payload.downcast::<&str>().expect("a message")).to_owned(),
    }
}

/// A second window, with its root.
const OTHER: TargetId = TargetId(1);

fn other_window(app: &mut App) -> ElementId {
    let size = TargetSize::new([100, 100], 1.0).expect("a size");
    app.ui.set_target_size(OTHER, size);
    app.ui.add_root("other", RootSettings::on(OTHER), |s| s)
}

fn other_frame(app: &mut App) {
    let shown = FrameShown::simulated(at(app.now));
    app.ui.set_frame_shown(OTHER, shown);
    let _ = app.ui.frame(OTHER);
}

/// Gives `app` a clock that its host sets.
fn clocked(app: &mut App) -> Rc<Cell<Instant>> {
    let clock = Rc::new(Cell::new(Instant::ZERO));
    let read = Rc::clone(&clock);
    app.ui.set_clock(move || read.get());
    clock
}

// Timers.

#[test]
fn a_timer_ends_at_a_wake_that_the_host_was_asked_for_and_draws_nothing_itself() {
    let mut app = App::new(|children| {
        let count = Signal::new(0);
        count_label(children, count);
        spawn(async move {
            sleep(ms(100)).await;
            count.set(1);
        });
    });
    assert_eq!(app.ui.next_wake(), Some(at(100)));
    assert!(!app.ui.needs_frame(MAIN), "it waits without a frame");
    app.wake(99);
    assert_eq!(app.text("count"), "0");
    app.wake(1);
    assert_eq!(app.text("count"), "1");
    assert!(app.ui.needs_frame(MAIN), "what it changed shows");
    assert_eq!(app.ui.next_wake(), None, "nothing waits any more");
    assert_eq!(app.frame().painted, 1);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_timer_that_changes_nothing_shown_asks_for_no_frame() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |_| {
        spawn(async move {
            sleep(ms(20)).await;
            noted.note("awake");
        });
    });
    app.wake(20);
    assert_eq!(log.take(), ["awake"]);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn timers_end_in_their_order_whatever_the_order_they_were_started_in() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |_| {
        for wait in [30, 10, 20] {
            let noted = noted.clone();
            spawn(async move {
                sleep(ms(wait)).await;
                noted.note(wait);
            });
        }
    });
    assert_eq!(app.ui.next_wake(), Some(at(10)));
    app.wake(40);
    assert_eq!(log.take(), ["10", "20", "30"]);
}

#[test]
fn a_timer_of_no_time_or_of_all_time_waits_without_harm() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |_| {
        spawn(async move {
            sleep(Duration::MAX).await;
        });
        spawn(async move {
            for turn in 0..3 {
                sleep(Duration::ZERO).await;
                noted.note(turn);
            }
        });
    });
    assert_eq!(log.take(), [""; 0], "the first frame goes by");
    app.frame();
    app.frame();
    assert_eq!(log.take().len(), 2, "one a frame");
}

#[test]
fn a_timer_forgotten_asks_for_no_wake() {
    let mut app = App::new(|children| {
        let shown = Signal::new(true);
        children.live("held", Element::container(), move |children| {
            if shown.get() {
                spawn(async { sleep(ms(500)).await });
            }
            children.add("text", Element::label("x"), |_| {});
        });
        let hide = Element::button("Hide").on_press(move |_| shown.set(false));
        children.add("hide", hide, |_| {});
    });
    assert_eq!(app.ui.next_wake(), Some(at(500)));
    app.press("hide");
    app.wake(1);
    assert_eq!(app.ui.next_wake(), None);
}

#[test]
fn a_timer_follows_the_clock_of_its_root_paused_slowed_and_set_back() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::empty();
    let clock = |milliseconds, speed| RootClock::new(RootTime::ZERO + ms(milliseconds), speed);
    app.ui.set_root_clock(app.root, clock(1000, 0.5));
    app.ui.view(app.root, move |_| {
        spawn(async move {
            sleep(ms(100)).await;
            noted.note("awake");
        });
    });
    app.frame();
    let next = app.ui.next_wake().expect("a timer");
    assert!(
        next >= at(200) && next < at(201),
        "at half its speed, twice as long: {next:?}"
    );
    app.wake(100);
    app.ui.set_root_clock(app.root, clock(1050, 0.0));
    assert_eq!(app.ui.next_wake(), None, "paused, it waits for ever");
    app.wake(10_000);
    assert_eq!(log.take(), [""; 0]);
    // A save loaded: the time goes back, and the timer keeps what it had left.
    app.ui.set_root_clock(app.root, clock(10, 1.0));
    app.wake(49);
    assert_eq!(log.take(), [""; 0]);
    app.wake(1);
    assert_eq!(log.take(), ["awake"]);
}

// Which tasks run, when, and for how long.

#[test]
fn timers_of_a_root_with_its_own_clock_end_in_their_order_too() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::empty();
    app.ui
        .set_root_clock(app.root, RootClock::new(RootTime::ZERO, 2.0));
    app.ui.view(app.root, move |_| {
        for wait in [30, 10, 20] {
            let noted = noted.clone();
            spawn(async move {
                sleep(ms(wait)).await;
                noted.note(wait);
            });
        }
    });
    let noted = log.clone();
    app.ui.in_scope(|| {
        // On the host's clock, between two of them.
        spawn(async move {
            sleep(ms(12)).await;
            noted.note("host");
        });
    });
    app.frame();
    app.wake(40);
    assert_eq!(log.take(), ["10", "20", "host", "30"]);
}

#[test]
fn a_timer_goes_on_by_the_hosts_clock_once_its_root_is_gone() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::empty();
    app.ui
        .set_root_clock(app.root, RootClock::new(RootTime::ZERO, 0.0));
    // Awaited in the root's task, then kept by one that outlives it.
    let kept = Rc::new(RefCell::new(None));
    let give = Rc::clone(&kept);
    app.ui.view(app.root, move |_| {
        spawn(async move {
            let mut wait = Box::pin(sleep(ms(10)));
            poll_fn(|context| {
                let _ = wait.as_mut().poll(context);
                Poll::Ready(())
            })
            .await;
            give.replace(Some(wait));
        });
    });
    app.frame();
    let wait = kept.take().expect("awaited once");
    app.ui.in_scope(|| {
        spawn(async move {
            wait.await;
            noted.note("ended");
        });
    });
    app.wake(20);
    assert!(log.take().is_empty(), "its root is paused");
    app.ui.remove(app.root);
    app.wake(9);
    assert!(log.take().is_empty(), "it had 10 ms left");
    app.wake(1);
    app.wake(FRAME);
    assert_eq!(log.take(), ["ended"]);
}

#[test]
fn a_frame_that_shows_later_moves_neither_the_present_time_nor_a_timer() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    app.ui.view(app.root, move |_| {
        spawn(async move {
            sleep(ms(100)).await;
            noted.note("ended");
        });
    });
    app.ui.settle();
    // Two refreshes at 60 Hz ahead, as a desktop's host predicts.
    clock.set(at(70));
    app.now = 103;
    app.frame();
    assert_eq!(app.ui.in_scope(now), at(70));
    assert!(log.take().is_empty(), "it ends 30 ms before its time");
    assert_eq!(app.ui.next_wake(), Some(at(100)));
    clock.set(at(100));
    app.ui.settle();
    assert_eq!(log.take(), ["ended"]);
}

#[test]
fn a_round_begins_4_ms_after_the_last_whenever_a_frame_shows() {
    let mut app = App::empty();
    let _clock = clocked(&mut app);
    app.ui.view(app.root, |_| {
        spawn(poll_fn(|context| {
            context.waker().wake_by_ref();
            Poll::<()>::Pending
        }));
    });
    app.now = 33;
    app.frame();
    assert_eq!(app.ui.next_wake(), Some(at(4)));
}

#[test]
fn a_task_goes_with_the_element_that_started_it_and_what_it_holds_is_dropped() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |children| {
        let shown = Signal::new(true);
        children.live("held", Element::container(), move |_| {
            if !shown.get() {
                return;
            }
            let gone = Gone(noted.clone());
            spawn(async move {
                sleep(ms(10)).await;
                gone.0.note("awake");
            });
        });
        let hide = Element::button("Hide").on_press(move |_| shown.set(false));
        children.add("hide", hide, |_| {});
    });
    app.press("hide");
    app.wake(1);
    assert_eq!(log.take(), ["gone"]);
    app.wake(100);
    assert_eq!(log.take(), [""; 0]);
}

#[test]
fn an_effect_that_starts_a_task_cancels_the_one_before() {
    let log = Log::default();
    let noted = log.clone();
    let typed = Rc::new(Cell::new(None));
    let kept = Rc::clone(&typed);
    let mut app = App::new(move |_| {
        let text = Signal::new("a".to_owned());
        kept.set(Some(text));
        effect(move |_| {
            let (text, noted) = (text.get(), noted.clone());
            spawn(async move {
                sleep(ms(100)).await;
                noted.note(text);
            });
        });
    });
    let text = typed.get().expect("made");
    app.wake(60);
    text.set("ab".to_owned());
    app.wake(60);
    assert_eq!(log.take(), [""; 0], "the person still types");
    app.wake(100);
    assert_eq!(log.take(), ["ab"]);
}

#[test]
fn a_task_started_by_a_task_goes_with_the_same_view_and_outlives_the_task() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |_| {
        spawn(async move {
            let inner = noted.clone();
            spawn(async move {
                sleep(ms(50)).await;
                inner.note("inner");
            });
            noted.note("outer");
        });
    });
    app.run_until_still();
    assert_eq!(log.take(), ["outer", "inner"]);
}

#[test]
fn a_task_started_outside_the_view_asks_for_its_first_turn() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(|_| {});
    app.wakes();
    app.ui.in_scope(|| spawn(async move { noted.note("ran") }));
    assert_eq!(app.wakes(), 1);
    app.wake(FRAME);
    assert_eq!(log.take(), ["ran"]);
}

#[test]
fn a_task_always_woken_runs_once_a_frame_and_never_holds_the_interface() {
    let turns = Rc::new(Cell::new(0));
    let counted = Rc::clone(&turns);
    let mut app = App::new(move |_| {
        spawn(poll_fn(move |context| {
            counted.set(counted.get() + 1);
            context.waker().wake_by_ref();
            Poll::<()>::Pending
        }));
    });
    assert_eq!(turns.take(), 1);
    for _ in 0..3 {
        app.next_frame();
    }
    assert_eq!(turns.take(), 3);
    // Without a frame, as in a hidden window: a turn each 4 ms at most, which it asks for.
    assert_eq!(app.ui.next_wake(), Some(at(app.now + 4)));
    app.wake(1);
    app.wake(1);
    assert_eq!(turns.take(), 0);
    app.wake(2);
    assert_eq!(turns.take(), 1);
}

#[test]
fn tasks_that_start_others_without_end_let_the_frame_go() {
    fn again(turns: Rc<Cell<u32>>) {
        spawn(async move {
            turns.set(turns.get() + 1);
            again(Rc::clone(&turns));
        });
    }
    let turns = Rc::new(Cell::new(0));
    let counted = Rc::clone(&turns);
    let mut app = App::new(move |_| again(counted));
    let first = turns.take();
    assert!(first <= 2, "{first} in one frame");
    app.next_frame();
    let second = turns.take();
    assert!((1..=2).contains(&second), "{second} in one frame");
}

#[test]
fn tasks_share_the_time_of_a_frame_and_those_left_go_first_in_the_next() {
    // Each task takes a millisecond of the host's clock, which moves by itself here.
    let clock = Rc::new(Cell::new(Instant::ZERO));
    let read = Rc::clone(&clock);
    let log = Log::default();
    let mut app = App::empty();
    app.ui.set_clock(move || read.get());
    let (noted, works) = (log.clone(), Rc::clone(&clock));
    app.ui.view(app.root, move |_| {
        for task in 0..5 {
            let (noted, works) = (noted.clone(), Rc::clone(&works));
            spawn(async move {
                works.set(works.get() + ms(1));
                noted.note(task);
            });
        }
    });
    app.frame();
    assert_eq!(log.take(), ["0", "1"], "two milliseconds a frame");
    clock.set(at(10));
    app.now = 10;
    app.frame();
    assert_eq!(log.take(), ["2", "3"]);
    clock.set(at(20));
    app.now = 20;
    app.frame();
    assert_eq!(log.take(), ["4"]);
    assert_eq!(app.ui.next_wake(), None);
}

#[test]
fn a_task_that_panics_leaves_the_interface_and_the_other_tasks_whole() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::empty();
    app.ui.view(app.root, move |_| {
        spawn(async { panic!("the program's fault") });
        spawn(async move { noted.note("ran") });
    });
    let message = panics(|| {
        app.frame();
    });
    assert_eq!(message, "the program's fault");
    app.next_frame();
    assert_eq!(log.take(), ["ran"]);
}

#[test]
fn a_message_wakes_the_host_after_a_panic_that_it_caught() {
    let kept = Rc::new(RefCell::new(None));
    let give = Rc::clone(&kept);
    let mut app = App::new(move |_| {
        let (sender, receiver) = channel::<u32>(4);
        give.replace(Some(sender));
        spawn(async move { while receiver.recv().await.is_some() {} });
        spawn(async {
            sleep(ms(10)).await;
            panic!("a fault of the program's");
        });
    });
    let message = panics(|| app.wake(10));
    assert_eq!(message, "a fault of the program's");
    app.wakes();
    let sender = kept.take().expect("given");
    sender.try_send(1).expect("room");
    assert_eq!(app.wakes(), 1);
}

#[test]
fn an_interface_closed_drops_the_tasks_that_wait() {
    let log = Log::default();
    let gone = Gone(log.clone());
    let app = App::new(move |_| {
        spawn(async move {
            let _held = gone;
            std::future::pending::<()>().await;
        });
    });
    assert_eq!(log.take(), [""; 0]);
    drop(app);
    assert_eq!(log.take(), ["gone"]);
}

#[test]
fn a_waker_kept_beyond_its_task_wakes_nothing() {
    let kept: Rc<RefCell<Option<Waker>>> = Rc::default();
    let held = Rc::clone(&kept);
    let mut app = App::new(move |_| {
        spawn(poll_fn(move |context| {
            *held.borrow_mut() = Some(context.waker().clone());
            Poll::Ready(())
        }));
    });
    let waker = kept.take().expect("polled");
    waker.wake_by_ref();
    app.wake(FRAME);
    app.next_frame();
    app.wake(FRAME);
    assert_eq!(app.ui.next_wake(), None);
    drop(app);
    waker.wake();
}

#[test]
fn what_waits_outside_a_task_is_told() {
    let ui = Ui::new(Fonts::new());
    let message = panics(|| {
        let mut wait = Box::pin(sleep(ms(1)));
        let _ = ui.in_scope(|| {
            wait.as_mut()
                .poll(&mut std::task::Context::from_waker(Waker::noop()))
        });
    });
    assert!(
        message.contains("`sleep` is awaited outside a task"),
        "{message}"
    );
    let message = panics(|| spawn(async {}));
    assert!(message.contains("a task"), "{message}");
}

// Frames.

#[test]
fn a_task_that_waits_for_frames_has_each_drawn_and_reads_when_it_shows() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |_| {
        spawn(async move {
            for _ in 0..3 {
                noted.note(next_frame().await.as_nanos() / 1_000_000);
            }
        });
    });
    for _ in 0..3 {
        assert!(app.ui.needs_frame(MAIN));
        app.next_frame();
    }
    assert_eq!(log.take(), ["5", "10", "15"]);
    assert!(!app.ui.needs_frame(MAIN), "it waits for no other");
}

#[test]
fn a_frame_awaited_asks_the_host_for_no_wake() {
    let mut app = App::new(|_| {
        spawn(async {
            loop {
                next_frame().await;
            }
        });
    });
    app.wakes();
    for _ in 0..10 {
        app.next_frame();
    }
    assert_eq!(app.wakes(), 0);
}

#[test]
fn a_task_of_a_values_closure_waits_for_the_frames_of_its_own_window() {
    let log = Log::default();
    let mut app = App::empty();
    let root = other_window(&mut app);
    let noted = log.clone();
    app.ui.view(root, move |children| {
        let label = Element::label(move || {
            let noted = noted.clone();
            spawn(async move {
                next_frame().await;
                noted.note("shown");
            });
            String::new()
        });
        children.add("text", label, |_| {});
    });
    app.frame();
    assert!(log.take().is_empty(), "the first window's is another");
    for _ in 0..2 {
        app.pass(FRAME);
        other_frame(&mut app);
    }
    assert_eq!(log.take(), ["shown"]);
}

#[test]
fn a_task_waits_for_the_frames_of_its_own_window() {
    let other = TargetId(1);
    let mut app = App::new(|_| {});
    app.ui
        .set_target_size(other, TargetSize::new([100, 100], 1.0).expect("a size"));
    let root = app.ui.add_root("other", RootSettings::on(other), |s| s);
    let log = Log::default();
    let noted = log.clone();
    app.ui.view(root, move |_| {
        spawn(async move {
            next_frame().await;
            noted.note("shown");
        });
    });
    app.next_frame();
    app.next_frame();
    assert_eq!(log.take(), [""; 0]);
    assert!(app.ui.needs_frame(other));
    assert!(!app.ui.needs_frame(MAIN));
    app.pass(FRAME);
    app.ui
        .set_frame_shown(other, FrameShown::simulated(at(app.now)));
    let _ = app.ui.frame(other);
    assert_eq!(log.take(), ["shown"]);
}

#[test]
fn a_handler_reads_when_its_window_shows_its_frame() {
    let read = Rc::new(Cell::new(Instant::ZERO));
    let kept = Rc::clone(&read);
    let mut app = App::new(move |children| {
        let button = Element::button("Start");
        let button = button.on_press(move |ui| {
            let id = ui.element_by_path("main/start").expect("there");
            kept.set(ui.shown_at(id));
        });
        children.add("start", button, |_| {});
    });
    app.press("start");
    // The host wakes at 5 ms for a frame that shows at 12.
    app.pass(FRAME);
    app.ui.set_now(at(app.now));
    app.ui.set_frame_shown(MAIN, FrameShown::simulated(at(12)));
    let _ = app.ui.frame(MAIN);
    assert_eq!(read.get(), at(12));
}

// Channels.

/// A view with a task that notes each message, and the channel's sender.
fn receiving(capacity: usize, log: &Log) -> (App, Sender<u32>) {
    let noted = log.clone();
    let sent = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&sent);
    let app = App::new(move |_| {
        let (sender, receiver) = channel(capacity);
        *kept.borrow_mut() = Some(sender);
        spawn(async move {
            while let Some(message) = receiver.recv().await {
                noted.note(message);
            }
            noted.note("end");
        });
    });
    let sender = sent.take().expect("made");
    (app, sender)
}

#[test]
fn another_threads_messages_come_in_order_and_wake_the_host_once() {
    let log = Log::default();
    let (mut app, sender) = receiving(8, &log);
    app.wakes();
    std::thread::spawn(move || {
        for message in 0..5 {
            sender.try_send(message).expect("room");
        }
    })
    .join()
    .expect("sent");
    assert_eq!(app.wakes(), 1, "a burst wakes the host once");
    app.wake(FRAME);
    app.run_until_still();
    assert_eq!(log.take(), ["0", "1", "2", "3", "4", "end"]);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_channel_full_gives_the_message_back_and_one_whose_receiver_is_gone_too() {
    let log = Log::default();
    let (mut app, sender) = receiving(2, &log);
    assert_eq!(sender.try_send(1), Ok(()));
    assert_eq!(sender.try_send(2), Ok(()));
    assert_eq!(sender.try_send(3), Err(TrySendError::Full(3)));
    app.wake(FRAME);
    assert_eq!(sender.try_send(3), Ok(()));
    app.wake(FRAME);
    assert_eq!(log.take(), ["1", "2", "3"]);
    drop(app);
    assert_eq!(sender.try_send(4), Err(TrySendError::Closed(4)));
    assert_eq!(sender.send_blocking(5), Err(Closed(5)));
}

#[test]
fn a_thread_faster_than_the_interface_waits_and_loses_nothing() {
    let log = Log::default();
    let (mut app, sender) = receiving(4, &log);
    let threads: Vec<_> = (0..3)
        .map(|_| {
            let sender = sender.clone();
            std::thread::spawn(move || {
                for message in 0..500 {
                    sender.send_blocking(message).expect("received");
                }
            })
        })
        .collect();
    drop(sender);
    let mut messages = Vec::new();
    while messages.last().is_none_or(|last| last != "end") {
        app.wake(FRAME);
        messages.extend(log.take());
        std::thread::yield_now();
    }
    for thread in threads {
        thread.join().expect("sent all");
    }
    assert_eq!(messages.len(), 1501);
}

#[test]
fn a_task_that_sends_more_than_the_room_waits_for_the_one_that_reads() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::new(move |_| {
        let (sender, receiver) = channel(2);
        spawn(async move {
            for message in 0..10 {
                sender.send(message).await.expect("received");
            }
        });
        spawn(async move {
            while let Some(message) = receiver.recv().await {
                noted.note(message);
            }
        });
    });
    app.run_until_still();
    assert_eq!(log.take().len(), 10);
}

#[test]
fn a_view_closed_ends_the_sends_that_wait() {
    let log = Log::default();
    let (app, sender) = receiving(1, &log);
    sender.try_send(1).expect("room");
    let (ends, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut send = pin!(sender.send(2));
        let mut told = false;
        let sent = loop {
            let thread = Waker::from(Arc::new(Unpark(std::thread::current())));
            match send.as_mut().poll(&mut Context::from_waker(&thread)) {
                Poll::Ready(sent) => break sent,
                // Told once it waits, for the view to close only then.
                Poll::Pending if !told => {
                    told = true;
                    ends.send(None).expect("the test listens");
                }
                Poll::Pending => {}
            }
            std::thread::park();
        };
        ends.send(Some(sent)).expect("the test listens");
    });
    let long = Duration::from_secs(10);
    assert_eq!(ended.recv_timeout(long), Ok(None));
    drop(app);
    assert_eq!(ended.recv_timeout(long), Ok(Some(Err(Closed(2)))));
}

struct Unpark(std::thread::Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[test]
fn a_send_that_would_wait_on_the_interfaces_thread_is_told() {
    let ui = Ui::new(Fonts::new());
    let (sender, _receiver) = channel(1);
    let message = panics(|| {
        let _ = ui.in_scope(|| sender.send_blocking(1));
    });
    assert!(message.contains("would wait for itself"), "{message}");
    // Outside what the interface calls too: the program's own step.
    let message = panics(|| {
        let _ = sender.send_blocking(1);
    });
    assert!(message.contains("would wait for itself"), "{message}");
    drop(ui);
    assert_eq!(sender.send_blocking(1), Ok(()));
}

#[test]
fn a_sender_without_end_slows_the_frames_and_never_stops_them() {
    // Each message read costs 0.1 ms of the host's clock.
    let clock = Rc::new(Cell::new(Instant::ZERO));
    let read = Rc::clone(&clock);
    let taken = Rc::new(Cell::new(0));
    let counted = Rc::clone(&taken);
    let mut app = App::empty();
    app.ui.set_clock(move || read.get());
    let works = Rc::clone(&clock);
    app.ui.view(app.root, move |_| {
        let (sender, receiver) = channel(1000);
        for message in 0..1000 {
            sender.try_send(message).expect("room");
        }
        spawn(async move {
            while receiver.recv().await.is_some() {
                works.set(works.get() + Duration::from_micros(100));
                counted.set(counted.get() + 1);
            }
        });
    });
    app.frame();
    assert_eq!(taken.take(), 20, "two milliseconds of them");
    assert!(app.ui.next_wake().is_some(), "it asks for the rest");
    clock.set(at(10));
    app.now = 10;
    app.frame();
    assert_eq!(taken.take(), 20);
}

#[test]
fn a_host_without_a_clock_has_a_task_take_16384_messages_a_turn() {
    let log = Log::default();
    let (mut app, sender) = receiving(20_000, &log);
    for message in 0..20_000 {
        sender.try_send(message).expect("room");
    }
    app.next_frame();
    assert_eq!(log.take().len(), 16_384);
    app.next_frame();
    assert_eq!(log.take().len(), 20_000 - 16_384);
}

#[test]
fn the_last_value_alone_comes_and_the_end_after_it() {
    let log = Log::default();
    let noted = log.clone();
    let sent: Rc<RefCell<Option<LatestSender<u32>>>> = Rc::default();
    let kept = Rc::clone(&sent);
    let mut app = App::new(move |_| {
        let (sender, receiver) = latest();
        *kept.borrow_mut() = Some(sender);
        spawn(async move {
            while let Some(value) = receiver.recv().await {
                noted.note(value);
            }
            noted.note("end");
        });
    });
    let sender = sent.take().expect("made");
    app.wakes();
    for value in 0..100 {
        sender.send(value).expect("received");
    }
    assert_eq!(app.wakes(), 1);
    app.wake(FRAME);
    assert_eq!(log.take(), ["99"]);
    sender.send(7).expect("received");
    drop(sender);
    app.wake(FRAME);
    assert_eq!(log.take(), ["7", "end"]);
}

#[test]
fn fifteen_streams_of_which_one_shows_build_no_view_for_the_others() {
    let senders: Rc<RefCell<Vec<Sender<String>>>> = Rc::default();
    let kept = Rc::clone(&senders);
    let mut app = App::new(move |children| {
        let shown = Signal::new(0_usize);
        let texts: Vec<Signal<String>> = (0..15)
            .map(|_| {
                let text = Signal::new(String::new());
                let (sender, receiver) = channel::<String>(64);
                kept.borrow_mut().push(sender);
                spawn(async move {
                    while let Some(part) = receiver.recv().await {
                        text.update(|text| text.push_str(&part));
                    }
                });
                text
            })
            .collect();
        children.live("stream", Element::container(), move |children| {
            let text = texts[shown.get()];
            let label = Element::label(move || text.get()).style(small);
            children.add("text", label, |_| {});
        });
        let next = Element::button("Next").on_press(move |_| shown.set(3));
        children.add("next", next, |_| {});
    });
    for (stream, sender) in senders.borrow().iter().enumerate().skip(1) {
        for part in 0..20 {
            sender.try_send(format!("{stream}.{part} ")).expect("room");
        }
    }
    app.wake(FRAME);
    assert!(!app.ui.needs_frame(MAIN), "none of those shows");
    senders.borrow()[0].try_send("shown".into()).expect("room");
    app.wake(FRAME);
    assert!(app.ui.needs_frame(MAIN));
    let stats = app.frame();
    assert_eq!((stats.built, stats.followed, stats.painted), (0, 1, 1));
    assert_eq!(app.text("stream/text"), "shown");
    app.press("next");
    app.next_frame();
    assert!(
        app.text("stream/text").starts_with("3.0 3.1 "),
        "none was lost"
    );
}

// The host's wakes.

#[test]
fn a_wake_of_the_programs_own_is_told_from_those_of_the_tasks() {
    let log = Log::default();
    let (mut app, sender) = receiving(8, &log);
    app.wakes();
    sender.try_send(1).expect("room");
    assert_eq!(app.wakes(), 1);
    assert!(!app.ui.take_woken_by_the_program());
    app.wake(FRAME);
    app.ui.waker().wake_by_ref();
    assert_eq!(app.wakes(), 1);
    assert!(app.ui.take_woken_by_the_program());
    assert!(!app.ui.take_woken_by_the_program(), "once told, no more");
}

#[test]
fn an_interface_whose_tasks_all_wait_asks_for_nothing() {
    let mut app = App::new(|_| {
        for _ in 0..1000 {
            spawn(std::future::pending());
        }
    });
    app.next_frame();
    app.wakes();
    assert!(!app.ui.needs_frame(MAIN));
    assert_eq!(app.ui.next_wake(), None);
    assert_eq!(app.ui.next_frame_due(MAIN), None);
    app.wake(1000);
    assert_eq!(app.wakes(), 0);
}

// Live values.

fn meters(level: &LiveValue) -> App {
    let shown = level.clone();
    App::new(move |children| {
        for row in 0..10_u64 {
            children.add(row, Element::label("still").style(small), |_| {});
        }
        children.add("level", Element::progress(shown).style(small), |_| {});
    })
}

#[test]
fn a_live_value_draws_its_element_alone_and_runs_nothing() {
    let level = LiveValue::new(0.25);
    let mut app = meters(&level);
    assert!((app.share("level") - 0.25).abs() < f32::EPSILON);
    app.wakes();
    let written = level.clone();
    std::thread::spawn(move || {
        written.set(0.5);
        written.set(0.75);
    })
    .join()
    .expect("written");
    assert_eq!(app.wakes(), 1);
    app.wake(FRAME);
    assert!(app.ui.needs_frame(MAIN));
    let stats = app.frame();
    assert!((app.share("level") - 0.75).abs() < f32::EPSILON);
    let ran = (stats.built, stats.followed, stats.styled, stats.layouts);
    assert_eq!(ran, (0, 0, 0, 0));
    assert_eq!(stats.painted, 1);
    assert!(!app.ui.needs_frame(MAIN));
    level.set(0.75);
    assert_eq!(app.wakes(), 0, "the same value changes nothing");
}

#[test]
fn a_meter_misses_no_peak_between_two_frames() {
    let level = LiveValue::highest(0.0);
    let mut app = meters(&level);
    for heard in [0.2, 0.9, 0.1] {
        level.set(heard);
    }
    app.next_frame();
    assert!((app.share("level") - 0.9).abs() < f32::EPSILON);
    assert!(
        app.ui.needs_frame(MAIN),
        "what it fell back to is drawn next"
    );
    app.next_frame();
    assert!((app.share("level") - 0.1).abs() < f32::EPSILON);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_live_value_shown_twice_gives_both_the_same_peak() {
    let level = LiveValue::highest(0.0);
    let (first, second) = (level.clone(), level.clone());
    let mut app = App::new(move |children| {
        children.add("first", Element::progress(first), |_| {});
        children.add("second", Element::progress(second), |_| {});
    });
    level.set(0.8);
    level.set(0.3);
    app.next_frame();
    assert!((app.share("first") - 0.8).abs() < f32::EPSILON);
    assert!((app.share("second") - 0.8).abs() < f32::EPSILON);
}

#[test]
fn a_live_value_whose_element_went_asks_for_no_frame() {
    let level = LiveValue::new(0.0);
    let given = level.clone();
    let mut app = App::new(move |children| {
        let shown = Signal::new(true);
        children.live("held", Element::container(), move |children| {
            if shown.get() {
                children.add("level", Element::progress(given.clone()), |_| {});
            }
        });
        let hide = Element::button("Hide").on_press(move |_| shown.set(false));
        children.add("hide", hide, |_| {});
    });
    app.press("hide");
    app.next_frame();
    level.set(0.5);
    app.wake(FRAME);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_change_reaches_the_elements_there_when_another_is_given_the_same_value() {
    let level = LiveValue::new(0.0);
    let (first, second) = (level.clone(), level.clone());
    let page = Rc::new(Cell::new(None));
    let give = Rc::clone(&page);
    let mut app = App::new(move |children| {
        let page = Signal::new(0);
        give.set(Some(page));
        children.add("first", Element::progress(first), |_| {});
        children.live("page", Element::container(), move |children| {
            if page.get() > 0 {
                children.add("second", Element::progress(second.clone()), |_| {});
            }
        });
    });
    level.set(0.5);
    page.take().expect("given").set(1);
    app.next_frame();
    let shown = [app.share("first"), app.share("page/second")];
    assert_eq!(shown.map(f32::to_bits), [0.5_f32.to_bits(); 2]);
}

#[test]
fn a_change_is_not_lost_as_a_debug_build_tries_a_builder() {
    let level = LiveValue::new(0.0);
    let shown = level.clone();
    let page = Rc::new(Cell::new(None));
    let give = Rc::clone(&page);
    let mut app = App::new(move |children| {
        let page = Signal::new(0);
        give.set(Some(page));
        children.live("outer", Element::container(), move |children| {
            let _ = page.get();
            let shown = shown.clone();
            children.live("inner", Element::container(), move |children| {
                children.add("bar", Element::progress(shown.clone()), |_| {});
            });
        });
    });
    level.set(0.5);
    page.take().expect("given").set(1);
    app.next_frame();
    app.next_frame();
    assert!((app.share("outer/inner/bar") - 0.5).abs() < f32::EPSILON);
}

// The time that a program reads.

#[test]
fn the_present_time_is_the_hosts_and_nothing_follows_it() {
    let mut app = App::new(|children| {
        let label = Element::label(|| format!("{}", now().as_nanos() / 1_000_000));
        children.add("now", label, |_| {});
    });
    app.wake(40);
    assert!(!app.ui.needs_frame(MAIN));
    let read = app.ui.in_scope(now);
    assert_eq!(read, at(40));
    app.ui.set_clock(|| at(1234));
    assert_eq!(app.ui.in_scope(now), at(1234));
}

/// Half past nine in the evening of a day, UTC, and `milliseconds` more.
fn evening(milliseconds: u64, offset: i32) -> TimeOfDay {
    let start = 20_000 * 24 * 3600 + 21 * 3600 + 30 * 60;
    TimeOfDay::new(
        Duration::from_secs(start) + ms(milliseconds),
        "Europe/Paris",
        offset,
    )
}

#[test]
fn a_clock_on_screen_runs_again_as_each_minute_starts_and_not_before() {
    let clock = Rc::new(Cell::new(45_000));
    let offset = Rc::new(Cell::new(3600));
    let (read, zone) = (Rc::clone(&clock), Rc::clone(&offset));
    let mut app = App::empty();
    app.ui
        .set_time_of_day(move || evening(read.get(), zone.get()));
    app.ui.view(app.root, |children| {
        let label = Element::label(|| {
            let time = time_of_day(Every::Minute);
            format!(
                "{:02}:{:02}:{:02}",
                time.hour(),
                time.minute(),
                time.second()
            )
        });
        children.add("time", label, |_| {});
    });
    app.frame();
    assert_eq!(app.text("time"), "22:30:00", "the start of its minute");
    let due = app.ui.next_frame_due(MAIN).expect("the next minute");
    assert!(due >= at(15_000) && due <= at(15_010), "{due:?}");
    assert_eq!(
        app.ui.next_wake(),
        None,
        "a wake without a frame has no use"
    );
    app.pass(10_000);
    clock.set(55_000);
    assert_eq!(app.frame().followed, 0);
    app.pass(5_002);
    clock.set(60_002);
    assert_eq!(app.frame().followed, 1);
    assert_eq!(app.text("time"), "22:31:00");
    // The person lands elsewhere: the system tells that it resumed, and the zone is read again.
    offset.set(-5 * 3600);
    app.ui.resumed(ms(1000));
    app.next_frame();
    assert_eq!(app.text("time"), "16:31:00");
}

#[test]
fn a_time_of_day_that_no_one_reads_any_more_asks_for_no_frame() {
    let mut app = App::empty();
    app.ui.set_time_of_day(|| evening(0, 0));
    app.ui.view(app.root, |children| {
        let shown = Signal::new(true);
        let label = Element::label(move || {
            if shown.get() {
                format!("{}", time_of_day(Every::Second).second())
            } else {
                "hidden".to_owned()
            }
        });
        children.add("time", label, |_| {});
        let hide = Element::button("Hide").on_press(move |_| shown.set(false));
        children.add("hide", hide, |_| {});
    });
    app.frame();
    assert!(app.ui.next_frame_due(MAIN).is_some());
    app.press("hide");
    app.next_frame();
    assert_eq!(app.ui.next_frame_due(MAIN), None);
}

#[test]
fn a_time_of_day_that_no_host_gives_is_told() {
    let ui = Ui::new(Fonts::new());
    let message = panics(|| {
        let _ = ui.in_scope(|| time_of_day(Every::Second));
    });
    assert!(message.contains("Ui::set_time_of_day"), "{message}");
}

/// A clock of a host's, and its time of day, one with the other.
fn timed(app: &mut App) -> Rc<Cell<Instant>> {
    let clock = clocked(app);
    let read = Rc::clone(&clock);
    app.ui
        .set_time_of_day(move || evening(read.get().as_nanos() / 1_000_000, 0));
    clock
}

#[test]
fn a_memo_reads_one_time_of_day_though_a_second_starts_as_it_runs() {
    let mut app = App::empty();
    let clock = timed(&mut app);
    let works = Rc::clone(&clock);
    let slow = Rc::new(Cell::new(false));
    let slowed = Rc::clone(&slow);
    let asked = app.ui.in_scope(|| Signal::new(0));
    app.ui.view(app.root, move |children| {
        let shown = Memo::new(move || {
            let _ = asked.get();
            let minute = time_of_day(Every::Second).minute();
            if slowed.get() {
                // The second starts between the two reads.
                works.set(at(1002));
            }
            format!("{minute}:{}", time_of_day(Every::Second).second())
        });
        children.add("time", Element::label(move || shown.get()), |_| {});
    });
    app.frame();
    clock.set(at(990));
    app.now = 990;
    slow.set(true);
    asked.set(1);
    app.frame();
    app.now = 1002;
    app.frame();
    assert_eq!(app.text("time"), "30:1");
}

#[test]
fn a_frame_that_shows_later_ends_no_timer_of_a_roots_clock_early() {
    let log = Log::default();
    let noted = log.clone();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    app.ui
        .set_root_clock(app.root, RootClock::new(RootTime::ZERO, 1.0));
    app.ui.view(app.root, move |_| {
        spawn(async move {
            sleep(ms(100)).await;
            noted.note("ended");
        });
    });
    app.ui.settle();
    clock.set(at(70));
    app.now = 103;
    app.ui.set_frame_shown(MAIN, FrameShown::simulated(at(103)));
    let shows = RootTime::from_nanos(103_000_000);
    app.ui.set_root_clock(app.root, RootClock::new(shows, 1.0));
    let _ = app.ui.frame(MAIN);
    app.ui.settle();
    assert!(log.take().is_empty(), "it ends 30 ms before its time");
}

#[test]
fn a_timer_whose_root_goes_as_a_frame_shows_later_keeps_its_time() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    app.ui
        .set_root_clock(app.root, RootClock::new(RootTime::ZERO, 1.0));
    let kept = Rc::new(RefCell::new(None));
    let give = Rc::clone(&kept);
    app.ui.view(app.root, move |_| {
        spawn(async move {
            let mut wait = Box::pin(sleep(ms(200)));
            poll_fn(|context| {
                let _ = wait.as_mut().poll(context);
                Poll::Ready(())
            })
            .await;
            give.replace(Some(wait));
        });
    });
    app.ui.settle();
    let wait = kept.take().expect("awaited once");
    let noted = log.clone();
    app.ui.in_scope(|| {
        spawn(async move {
            wait.await;
            noted.note("ended");
        });
    });
    app.ui.settle();
    clock.set(at(70));
    app.ui.set_frame_shown(MAIN, FrameShown::simulated(at(103)));
    let shows = RootTime::from_nanos(103_000_000);
    app.ui.set_root_clock(app.root, RootClock::new(shows, 1.0));
    let _ = app.ui.frame(MAIN);
    app.ui.remove(app.root);
    app.ui.settle();
    assert_eq!(app.ui.next_wake(), Some(at(200)));
}

#[test]
fn a_task_that_a_memo_starts_awaits_the_frames_of_the_window_that_made_the_memo() {
    let log = Log::default();
    let mut app = App::empty();
    let root = other_window(&mut app);
    let noted = log.clone();
    app.ui.view(root, move |children| {
        let memo = Memo::new(move || {
            let noted = noted.clone();
            spawn(async move {
                next_frame().await;
                noted.note("shown");
            });
            String::new()
        });
        children.add("text", Element::label(move || memo.get()), |_| {});
    });
    app.frame();
    app.next_frame();
    assert!(log.take().is_empty(), "the first window's is another");
}

#[test]
fn a_message_wakes_the_host_after_its_time_of_day_panicked() {
    let kept = Rc::new(RefCell::new(None));
    let give = Rc::clone(&kept);
    let mut app = App::empty();
    let fails = Rc::new(Cell::new(false));
    let read = Rc::clone(&fails);
    app.ui.set_time_of_day(move || {
        assert!(!read.get(), "no time");
        evening(0, 0)
    });
    app.ui.view(app.root, move |children| {
        let (sender, receiver) = channel::<u32>(4);
        give.replace(Some(sender));
        spawn(async move { while receiver.recv().await.is_some() {} });
        let label = Element::label(|| time_of_day(Every::Second).second().to_string());
        children.add("time", label, |_| {});
    });
    app.frame();
    fails.set(true);
    assert_eq!(panics(|| app.wake(1002)), "no time");
    app.wakes();
    kept.take().expect("given").try_send(1).expect("room");
    assert_eq!(app.wakes(), 1);
}

/// An interface whose label follows the seconds, drawn once.
fn with_seconds() -> (App, Rc<Cell<Instant>>) {
    let mut app = App::empty();
    let clock = timed(&mut app);
    app.ui.view(app.root, |children| {
        let label = Element::label(|| time_of_day(Every::Second).second().to_string());
        children.add("time", label, |_| {});
    });
    app.frame();
    (app, clock)
}

fn clock_of(app: &mut App, shows: u64, time: u64, speed: f64) {
    app.ui
        .set_frame_shown(MAIN, FrameShown::simulated(at(shows)));
    let time = RootTime::ZERO + ms(time);
    app.ui.set_root_clock(app.root, RootClock::new(time, speed));
}

fn noted_sleep(app: &mut App, log: &Log, wait: u64) {
    let noted = log.clone();
    app.ui.view(app.root, move |_| {
        spawn(async move {
            sleep(ms(wait)).await;
            noted.note("ended");
        });
    });
}

/// The millisecond at which the timer ends, woken each millisecond from `from` on.
fn ends_at(app: &mut App, clock: &Rc<Cell<Instant>>, log: &Log, from: u64) -> u64 {
    for now in from..from + 1000 {
        clock.set(at(now));
        app.ui.settle();
        if !log.take().is_empty() {
            return now;
        }
    }
    panic!("it never ends");
}

/// The window was hidden, or the host rested, for 30 seconds: the program reads the time of day.
#[test]
fn the_program_reads_the_present_time_of_day_where_a_label_follows_it() {
    let (app, clock) = with_seconds();
    assert_eq!(app.ui.next_wake(), None, "no wake is asked for the label");
    clock.set(at(30_500));
    assert_eq!(app.ui.in_scope(|| time_of_day(Every::Second).second()), 30);
}

/// After a resume, before the interface settles.
#[test]
fn the_program_reads_the_present_time_of_day_after_a_resume() {
    let (mut app, clock) = with_seconds();
    clock.set(at(30_500));
    app.ui.resumed(ms(30_000));
    assert_eq!(app.ui.in_scope(|| time_of_day(Every::Second).second()), 30);
}

/// The game pauses at a frame that shows later: at 70 the root's clock is short of 100, and stays at 103
/// from 103 on.
#[test]
fn a_pause_given_for_a_frame_that_shows_later_ends_no_timer_early() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 0, 0, 1.0);
    noted_sleep(&mut app, &log, 100);
    app.ui.settle();
    clock.set(at(70));
    clock_of(&mut app, 103, 103, 0.0);
    app.ui.settle();
    assert_eq!(ends_at(&mut app, &clock, &log, 70), 100);
}

/// The first clock of a root, at zero, for a frame that shows 33 ms later: a timer that had 100 left.
#[test]
fn a_first_clock_at_zero_leaves_a_timer_what_it_had() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    noted_sleep(&mut app, &log, 100);
    app.ui.settle();
    clock_of(&mut app, 33, 0, 1.0);
    app.ui.settle();
    assert_eq!(ends_at(&mut app, &clock, &log, 0), 100);
}

/// The wakes that a host makes for one timer while the clock is held at its zero.
#[test]
fn a_timer_that_ends_before_its_clocks_zero_wakes_the_host_once() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 33, 0, 1.0);
    noted_sleep(&mut app, &log, 1);
    app.ui.settle();
    let mut wakes = 0;
    while log.take().is_empty() {
        clock.set(app.ui.next_wake().expect("it waits"));
        app.ui.settle();
        wakes += 1;
    }
    assert!(wakes <= 2, "{wakes}");
}

/// Frames at any pace, each shown later than it starts, at a steady speed, the clock well past zero: a timer
/// ends at its time, neither early nor late, and asks for one wake.
#[test]
fn frames_at_any_pace_end_the_timers_of_a_roots_clock_at_their_time() {
    let mut seed = 7_u64;
    let mut random = move |most: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % most
    };
    for _ in 0..300 {
        let log = Log::default();
        let mut app = App::empty();
        let clock = clocked(&mut app);
        let speed = [0.25, 0.5, 1.0, 2.0][random(4) as usize];
        let shown = |shows: Instant| {
            let gone = shows.as_nanos() as f64 * speed;
            RootClock::new(RootTime::from_nanos(1_000_000_000 + gone as u64), speed)
        };
        app.ui.set_root_clock(app.root, shown(Instant::ZERO));
        let started = random(20_000_000);
        clock.set(Instant::from_nanos(started));
        let wait = random(100_000_000);
        let noted = log.clone();
        app.ui.view(app.root, move |_| {
            spawn(async move {
                sleep(Duration::from_nanos(wait)).await;
                noted.note("ended");
            });
        });
        app.ui.settle();
        let due = started as f64 + wait as f64 / speed;
        let mut frame = started + 1;
        let ended = loop {
            let wake = app.ui.next_wake().map_or(u64::MAX, Instant::as_nanos);
            if wake <= frame {
                clock.set(Instant::from_nanos(wake.max(clock.get().as_nanos())));
                app.ui.settle();
            } else {
                clock.set(Instant::from_nanos(frame));
                let shows = Instant::from_nanos(frame + random(33_000_000));
                app.ui.set_frame_shown(MAIN, FrameShown::simulated(shows));
                let shows = app.ui.shown_at(app.root);
                app.ui.set_root_clock(app.root, shown(shows));
                let _ = app.ui.frame(MAIN);
                frame += 1 + random(16_000_000);
            }
            if !log.take().is_empty() {
                break clock.get().as_nanos() as f64;
            }
        };
        assert!(
            (-20.0..4_000_100.0).contains(&(ended - due)),
            "{ended} for {due}, speed {speed}"
        );
    }
}

/// The host's clock panics as a frame starts, rather than a wake.
#[test]
fn a_message_wakes_the_host_after_its_clock_panicked_as_a_frame_started() {
    let kept = Rc::new(RefCell::new(None));
    let give = Rc::clone(&kept);
    let mut app = App::empty();
    let fails = Rc::new(Cell::new(false));
    let read = Rc::clone(&fails);
    app.ui.set_clock(move || {
        assert!(!read.get(), "no clock");
        at(0)
    });
    app.ui.view(app.root, move |_| {
        let (sender, receiver) = channel::<u32>(4);
        give.replace(Some(sender));
        spawn(async move { while receiver.recv().await.is_some() {} });
    });
    app.frame();
    app.frame();
    fails.set(true);
    let message = panics(|| {
        app.next_frame();
    });
    assert_eq!(message, "no clock");
    fails.set(false);
    app.wakes();
    kept.take().expect("given").try_send(1).expect("room");
    assert_eq!(app.wakes(), 1);
}

/// A game paused at 50 and resumed at 500, for a frame that shows at 533: its clock goes on from 50 at 500, and
/// shows 83 at 533. A timer due at 70 ends at 520.
#[test]
fn a_resume_given_for_a_frame_that_shows_later_ends_no_timer_early() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 0, 0, 1.0);
    noted_sleep(&mut app, &log, 70);
    app.ui.settle();
    clock.set(at(50));
    clock_of(&mut app, 50, 50, 0.0);
    app.ui.settle();
    clock.set(at(500));
    clock_of(&mut app, 533, 83, 1.0);
    app.ui.settle();
    assert_eq!(ends_at(&mut app, &clock, &log, 500), 520);
}

/// The pause of `a_pause_given_for_a_frame_that_shows_later_ends_no_timer_early`, and the frame after it, which
/// starts before the first shows.
#[test]
fn a_pause_given_again_at_the_next_frame_ends_no_timer_early() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 0, 0, 1.0);
    noted_sleep(&mut app, &log, 100);
    app.ui.settle();
    clock.set(at(70));
    clock_of(&mut app, 103, 103, 0.0);
    app.ui.settle();
    clock.set(at(87));
    clock_of(&mut app, 120, 103, 0.0);
    app.ui.settle();
    let ended = ends_at(&mut app, &clock, &log, 87);
    assert!(ended >= 100, "{ended}");
}

/// The greatest speed that `Ui::set_root_clock` takes.
#[test]
fn the_greatest_speed_never_panics() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 0, 1, f64::MAX);
    noted_sleep(&mut app, &log, 100);
    app.ui.settle();
    clock.set(at(10));
    app.ui.settle();
    assert!(!log.take().is_empty());
}

#[test]
fn the_greatest_speed_for_a_frame_to_come_never_panics() {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 0, 1, f64::MAX);
    clock_of(&mut app, 33, 1, 1.0);
    noted_sleep(&mut app, &log, 100);
    app.ui.settle();
    clock.set(at(200));
    app.ui.settle();
    assert!(!log.take().is_empty());
}

/// Clocks whose speed changes at each frame, paused, set back, with frames to come: a host that follows
/// `next_wake` always goes on, and wakes little.
#[test]
fn a_host_wakes_little_for_a_timer_whatever_its_clock() {
    let mut seed = 11_u64;
    let mut random = move |most: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % most
    };
    let mut most = 0;
    for _ in 0..400 {
        let log = Log::default();
        let mut app = App::empty();
        let clock = clocked(&mut app);
        let speeds = [0.0, 0.1, 0.3, 1.0 / 3.0, 1.0, 1.7, 1e-6, 1e6];
        let wait = random(100_000_000);
        let noted = log.clone();
        app.ui.view(app.root, move |_| {
            spawn(async move {
                sleep(Duration::from_nanos(wait)).await;
                noted.note("ended");
            });
        });
        app.ui.settle();
        let mut now = 0;
        for _ in 0..20 {
            let shows = Instant::from_nanos(now + random(33_000_000));
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(shows));
            let time = RootTime::from_nanos(random(200_000_000));
            let clocks = RootClock::new(time, speeds[random(8) as usize]);
            app.ui.set_root_clock(app.root, clocks);
            app.ui.settle();
            let end = now + 1 + random(20_000_000);
            let mut wakes = 0;
            while let Some(wake) = app.ui.next_wake().filter(|wake| wake.as_nanos() <= end) {
                assert!(
                    wake.as_nanos() > clock.get().as_nanos(),
                    "a wake now, again"
                );
                clock.set(wake);
                app.ui.settle();
                wakes += 1;
            }
            most = most.max(wakes);
            now = end;
            clock.set(Instant::from_nanos(now));
            app.ui.settle();
        }
    }
    assert!(most <= 4, "{most}");
}

/// When a timer of `wait` ends on a clock that goes at `speed` from its 103 on, given at each frame, 4 ms
/// apart from 70 on, each shown 33 ms later.
fn ends_as_the_clock_slows(wait: u64, speed: f64) -> u64 {
    let log = Log::default();
    let mut app = App::empty();
    let clock = clocked(&mut app);
    clock_of(&mut app, 0, 0, 1.0);
    noted_sleep(&mut app, &log, wait);
    app.ui.settle();
    let ends = (70..3000).find(|&now| {
        clock.set(at(now));
        if (now - 70) % 4 == 0 {
            let shows = at(now + 33);
            app.ui.set_frame_shown(MAIN, FrameShown::simulated(shows));
            let time = RootTime::ZERO + ms(103) + ms(now - 70).mul_f64(speed);
            app.ui.set_root_clock(app.root, RootClock::new(time, speed));
        }
        app.ui.settle();
        !log.take().is_empty()
    });
    ends.expect("it ends")
}

#[test]
fn a_pause_given_at_each_frame_puts_off_no_timer() {
    for wait in [100, 102, 103] {
        assert_eq!(ends_as_the_clock_slows(wait, 0.0), wait);
    }
}

/// Never early; late by what the frames to come make of the change, which wears off.
#[test]
fn a_clock_that_slows_ends_a_timer_35_ms_late_at_most() {
    for (wait, due) in [(90, 90), (103, 103), (105, 123), (110, 173), (120, 273)] {
        let ended = ends_as_the_clock_slows(wait, 0.1);
        assert!((due..=due + 35).contains(&ended), "{ended} for {due}");
    }
}
