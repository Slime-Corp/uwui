//! An application run without a window, for its tests, with the feature `testing`.
//!
//! [`open`] starts an [`App`] as [`run`](crate::run) does, its calls in the same order, on a platform that
//! is simulated: no window opens, no display nor compositor is needed, and time moves only as the test
//! asks. The test then uses the program as a person does, through [`Tested`]:
//!
//! ```
//! use std::error::Error;
//!
//! use uwui::action::ActionKind;
//! use uwui::host::TargetId;
//! use uwui::text::Fonts;
//! use uwui::tree::{Element, ElementId, RootSettings, Ui};
//! use uwui_desktop::testing::{self, Role};
//! use uwui_desktop::{App, Look, WindowSettings, Windows};
//!
//! #[derive(Default)]
//! struct Counter {
//!     root: Option<ElementId>,
//!     add: Option<ElementId>,
//!     count: u64,
//! }
//!
//! impl Counter {
//!     fn build(&mut self, ui: &mut Ui) {
//!         let Some(root) = self.root else { return };
//!         let (count, add) = (self.count, &mut self.add);
//!         ui.build(root, count, |children| {
//!             children.add("count", Element::label(format!("{count} pressed")), |_| {});
//!             *add = Some(children.add("add", Element::button("Add"), |_| {}));
//!         });
//!     }
//! }
//!
//! impl App for Counter {
//!     fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
//!         self.root = Some(ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s));
//!         self.build(ui);
//!         Ok(())
//!     }
//!
//!     fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
//!         for action in ui.take_actions() {
//!             if action.element == self.add && matches!(action.kind, ActionKind::Press) {
//!                 self.count += 1;
//!             }
//!         }
//!         self.build(ui);
//!     }
//! }
//!
//! let look = Look {
//!     fonts: Fonts::with_system_fonts(),
//!     kinds: Vec::new(),
//!     sheets: Vec::new(),
//!     themes: Vec::new(),
//! };
//! let window = WindowSettings::new("Counter", "org.example.Counter");
//! let mut app = testing::open(look, window, Counter::default());
//! app.find(Role::Button, "Add").press();
//! app.shows("1 pressed");
//! ```
//!
//! What it simulates: a window at the size that its settings give, at the scale 1, in use as it opens,
//! under a bar of the platform's; one that fills the display, of 1920 × 1080, where the application asks
//! it; a clipboard of the test's own; the [time of day](uwui::clock::time_of_day), noon on the first of
//! January 2026, UTC, as the test starts. What it leaves out: the system's answers to the other requests of a
//! [`Window`](crate::Window), which do nothing; the crash directory, for a panic fails the test; and the
//! agents' channel, though [`Windows`] tells an application that asked to listen that it does.
//!
//! The application's own files, threads and connections are real: a test gives it a place of its own to
//! write in. Its value is dropped as the test ends, without [`App::stop`] unless the run ended before, as
//! by [`Tested::close`]; a test that fails leaves it, as [`run`](crate::run) does after a panic: its code
//! runs no more.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::task::{Wake, Waker};
use std::time::Duration;

use uwui::display::DisplayList;
use uwui::host::{Event, Input, ReadId, TargetId, TargetSize};
use uwui::time::{EventTime, FrameShown, Instant, TimeOfDay};
use uwui::tree::Ui;
use uwui_testing::Program;

pub use uwui_testing::{Found, Picture, REPORT_ENV_VAR, Role, Tested, Window};

use crate::app::{App, Asked, Look, WindowSettings, Windows};
use crate::gpu;
use crate::preferences::Followed;
use crate::session::{Session, StartError, Unwound};

/// The size of the display that a window fills where the application asks it.
const DISPLAY: [u32; 2] = [1920, 1080];

/// The host's time as the application starts: above the clock's zero, as on any machine.
const START: Instant = Instant::from_nanos(1_000_000_000);

/// The time of day at which every test starts, the same on any machine: noon on the first of January 2026, UTC,
/// since the start of 1970.
const DAY: Duration = Duration::from_secs(1_767_268_800);

/// Starts `app` without a window, in `look`, its first window as `window` says, and lets it come to
/// rest, for a test to use as a person does.
///
/// # Panics
///
/// Where its look does not read or its [`App::start`] fails, with why.
#[track_caller]
pub fn open<A: App>(look: Look, window: WindowSettings, app: A) -> Tested<Windowless<A>> {
    match Windowless::start(look, window, app) {
        Ok(program) => Tested::new(program, START),
        Err(StartError::Look(errors)) => panic!("the application's look does not read:\n{errors}"),
        Err(StartError::Kinds(error)) => panic!("the application's look is refused:\n{error}"),
        Err(StartError::App(error)) => panic!(
            "the application cannot start: {error}\n  fix: give the test what `App::start` asks for, or \
             mend what it refuses"
        ),
    }
}

/// An application running without a window ([`open`]).
pub struct Windowless<A: App> {
    session: Unwound<Session<A>>,
    /// What the application says that the person chose: no system says more.
    preferences: Followed,
    /// Each window open, in their order.
    shown: Vec<Shown>,
    woken: Arc<Woken>,
    /// The reads of the clipboard that the application is owed, answered at the next turn, as a
    /// platform's own.
    reads: Vec<(TargetId, ReadId)>,
    clipboard: Option<String>,
    /// Whether the run ended and the application was stopped.
    ended: bool,
    /// The time simulated, which the time of day follows.
    now: Rc<Cell<Instant>>,
}

/// A window open.
struct Shown {
    target: TargetId,
    /// The size of its content while it does not fill the display.
    size: [u32; 2],
    /// What its last frame drew.
    drawn: Option<Drawn>,
}

/// A frame's lists, the program's then the person's, and the size that they were laid out at.
struct Drawn {
    list: DisplayList,
    person: Option<DisplayList>,
    size: [u32; 2],
}

/// Whether the interface's waker was called since the last turn.
#[derive(Default)]
struct Woken {
    woken: Mutex<bool>,
    changed: Condvar,
}

impl Woken {
    fn get(&self) -> bool {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits at most `limit` for a wake: whether one came.
    fn wait(&self, limit: Duration) -> bool {
        let woken = self.woken.lock().unwrap_or_else(PoisonError::into_inner);
        let (woken, _) = self
            .changed
            .wait_timeout_while(woken, limit, |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner);
        *woken
    }

    fn clear(&self) {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner) = false;
    }
}

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        *self.woken.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }
}

impl<A: App> Windowless<A> {
    fn start(look: Look, window: WindowSettings, app: A) -> Result<Self, StartError> {
        let woken = Arc::new(Woken::default());
        let waker = Waker::from(Arc::clone(&woken));
        let mut session = Session::new(look, Windows::new(window), app, waker, START)?;
        let now = Rc::new(Cell::new(START));
        let read = Rc::clone(&now);
        session
            .ui
            .set_time_of_day(move || TimeOfDay::new(DAY + (read.get() - START), "UTC", 0));
        let mut program = Self {
            session: Unwound::new(session),
            preferences: Followed::default(),
            shown: Vec::new(),
            woken,
            reads: Vec::new(),
            clipboard: None,
            ended: false,
            now,
        };
        program.show(TargetId::MAIN, START);
        program.session.start(&mut program.preferences)?;
        Ok(program)
    }

    /// Opens the window of `target`, which takes the keyboard from the one before.
    fn show(&mut self, target: TargetId, now: Instant) {
        let Some(window) = self.session.windows.get_mut(target) else {
            return;
        };
        let size = window.size();
        if window.take_opening_requests() {
            window.configured(DISPLAY, true);
        }
        let ui = &mut self.session.ui;
        let mut focus = |target, given| {
            let _ = ui.event(Event::new(
                target,
                EventTime::simulated(now),
                Input::Focus(given),
            ));
        };
        if let Some(before) = self.shown.last() {
            focus(before.target, false);
        }
        focus(target, true);
        self.shown.push(Shown {
            target,
            size,
            drawn: None,
        });
    }

    /// Reads what `ui` asks for `target`: a text written on the clipboard, and its reads, kept in
    /// `reads`. The rest, the pointer's shape, an input method and a window's own frame, serves a platform
    /// alone.
    fn serve(
        ui: &mut Ui,
        target: TargetId,
        clipboard: &mut Option<String>,
        reads: &mut Vec<(TargetId, ReadId)>,
    ) {
        let outputs = ui.outputs(target);
        if let Some(text) = outputs.clipboard_write {
            *clipboard = Some(text);
        }
        reads.extend(
            outputs
                .clipboard_reads
                .into_iter()
                .map(|read| (target, read)),
        );
    }

    /// Serves every window.
    fn serve_all(&mut self) {
        for shown in &self.shown {
            let ui = &mut self.session.ui;
            Self::serve(ui, shown.target, &mut self.clipboard, &mut self.reads);
        }
    }

    /// Closes the windows that close, then opens those that the application asked, those that it opened
    /// as one closed among them.
    fn close_and_open(&mut self, now: Instant) {
        let (clipboard, reads) = (&mut self.clipboard, &mut self.reads);
        let closed = self
            .session
            .close_windows(&mut self.preferences, |ui, target| {
                Self::serve(ui, target, clipboard, reads)
            });
        self.shown.retain(|shown| !closed.contains(&shown.target));
        if self.session.ending() {
            return;
        }
        for target in self.session.windows.take_opening() {
            self.show(target, now);
        }
    }

    /// Answers what the application asked of its windows: whether they fill the display.
    fn answer_requests(&mut self) {
        for shown in &self.shown {
            if let Some(window) = self.session.windows.get_mut(shown.target)
                && let Some(fullscreen) = window.take_requests().fullscreen
            {
                let size = if fullscreen { DISPLAY } else { shown.size };
                window.configured(size, fullscreen);
            }
        }
        #[cfg(feature = "agents")]
        if let Some(listens) = self.session.windows.take_agents_asked() {
            self.session.windows.set_agents_listening(listens);
        }
    }

    /// Draws each window that needs a frame at `now`.
    fn draw(&mut self, now: Instant) {
        let Session { ui, windows, .. } = &mut *self.session;
        for shown in &mut self.shown {
            let target = shown.target;
            let Some(size) = windows.get(target).map(crate::app::Window::size) else {
                continue;
            };
            let resized = shown.drawn.as_ref().is_none_or(|drawn| drawn.size != size);
            let due = ui.next_frame_due(target).is_some_and(|due| due <= now);
            if !(resized || due || ui.needs_frame(target)) {
                continue;
            }
            // Refused for a side of zero alone, which `WindowSettings::size` never gives.
            if let Ok(size) = TargetSize::new(size, 1.0) {
                ui.set_target_size(target, size);
            }
            ui.set_frame_shown(target, FrameShown::simulated(now));
            let (list, _) = ui.frame(target);
            shown.drawn = Some(Drawn {
                list,
                person: ui.person_frame(target),
                size,
            });
        }
    }

    /// Ends the run where it ends: the application's last call.
    fn end_if_asked(&mut self) -> bool {
        if self.session.ending() && !self.ended {
            self.serve_all();
            self.session.stop();
            self.shown.clear();
            self.ended = true;
        }
        self.ended
    }
}

impl<A: App> Program for Windowless<A> {
    fn ui(&self) -> &Ui {
        &self.session.ui
    }

    fn ui_mut(&mut self) -> &mut Ui {
        &mut self.session.ui
    }

    fn windows(&self) -> Vec<Window> {
        self.shown
            .iter()
            .filter_map(|shown| self.session.windows.get(shown.target))
            .map(|window| Window::new(window.target(), window.title(), window.size()))
            .collect()
    }

    // In the order of `host.rs`'s own turn, the platform's part left out.
    fn turn(&mut self, now: Instant) {
        if self.end_if_asked() {
            return;
        }
        self.woken.clear();
        self.now.set(now);
        self.session.ui.set_now(now);
        for (target, read) in std::mem::take(&mut self.reads) {
            let text = self.clipboard.as_deref();
            let input = Input::ClipboardText { read, text };
            let _ = self
                .session
                .ui
                .event(Event::new(target, EventTime::simulated(now), input));
        }
        // What the person's input asked, before the step: a cut is on the clipboard then.
        self.serve_all();
        self.session.step(&mut self.preferences);
        self.serve_all();
        if self.end_if_asked() {
            return;
        }
        self.close_and_open(now);
        if self.end_if_asked() {
            return;
        }
        self.answer_requests();
        self.draw(now);
        self.serve_all();
    }

    fn turn_asked(&self) -> bool {
        self.woken.get() || !self.reads.is_empty()
    }

    fn wait_for_wake(&mut self, limit: Duration) -> bool {
        self.woken.wait(limit)
    }

    fn ask_to_close(&mut self, target: TargetId) {
        self.session.close_requested(Asked::Window(target));
    }

    fn picture(&self, target: TargetId) -> Result<Picture, String> {
        let drawn = self
            .shown
            .iter()
            .find(|shown| shown.target == target)
            .and_then(|shown| shown.drawn.as_ref())
            .ok_or("it drew no frame")?;
        let fonts = self.session.ui.fonts();
        gpu::picture(fonts, &drawn.list, drawn.person.as_ref(), drawn.size)
            .map(|pixels| Picture::new(drawn.size, pixels))
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread::JoinHandle;

    use uwui::preferences::{ColorScheme, Preferences};
    use uwui::text::Fonts;
    use uwui::tree::{Element, ElementId, RootSettings};

    use super::*;

    /// A program whose thread reads something aside, once told to, then wakes the interface.
    struct Reader {
        go: Option<Receiver<()>>,
        read: Arc<Mutex<Option<&'static str>>>,
        thread: Arc<Mutex<Option<JoinHandle<()>>>>,
        root: Option<ElementId>,
        shows: u64,
    }

    impl App for Reader {
        fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
            self.root = Some(ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s));
            let (go, read) = (
                self.go.take().expect("started once"),
                Arc::clone(&self.read),
            );
            let waker = ui.waker().clone();
            let thread = std::thread::spawn(move || {
                go.recv().expect("the test");
                *read.lock().expect("the program") = Some("what was read");
                waker.wake();
            });
            *self.thread.lock().expect("the test") = Some(thread);
            Ok(())
        }

        fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
            let Some(root) = self.root else { return };
            let read = self.read.lock().expect("the thread").unwrap_or("reading");
            self.shows += 1;
            ui.build(root, self.shows, |children| {
                children.add("read", Element::label(read), |_| {});
            });
        }
    }

    fn look() -> Look {
        Look {
            fonts: Fonts::with_system_fonts(),
            kinds: Vec::new(),
            sheets: Vec::new(),
            themes: Vec::new(),
        }
    }

    type Thread = Arc<Mutex<Option<JoinHandle<()>>>>;

    fn reader() -> (Tested<Windowless<Reader>>, Sender<()>, Thread) {
        let (told, go) = channel();
        let thread = Thread::default();
        let reader = Reader {
            go: Some(go),
            read: Arc::default(),
            thread: Arc::clone(&thread),
            root: None,
            shows: 0,
        };
        let window = WindowSettings::new("Reader", "org.example.Reader");
        (open(look(), window, reader), told, thread)
    }

    #[test]
    fn what_a_thread_does_shows_whether_it_ended_before_the_wait_or_not() {
        let (mut app, go, _) = reader();
        app.shows("reading");
        go.send(()).expect("the thread waits");
        app.wait_to_show("what was read");

        let (mut app, go, thread) = reader();
        go.send(()).expect("the thread waits");
        let thread = thread.lock().expect("the program").take();
        thread.expect("started").join().expect("no panic");
        // A turn takes the wake, before the wait.
        app.wait(Duration::ZERO);
        app.shows("what was read");
        app.wait_to_show("what was read");
    }

    /// A page of settings whose choice of colours the application follows in its step, from the interface's preferences.
    struct Themed {
        /// What it last read there.
        read: Rc<Cell<Option<ColorScheme>>>,
        chooses_in_step: bool,
    }

    impl Themed {
        fn choose(windows: &mut Windows) {
            windows.set_preferences(Preferences::default().color_scheme(ColorScheme::Dark));
        }
    }

    impl App for Themed {
        fn start(&mut self, _: &mut Ui, windows: &mut Windows) -> Result<(), Box<dyn Error>> {
            windows.open(WindowSettings::new("Settings", "org.example.Test"));
            Ok(())
        }

        fn step(&mut self, ui: &mut Ui, windows: &mut Windows) {
            self.read.set(ui.preferences().color_scheme);
            if self.chooses_in_step {
                Self::choose(windows);
            }
        }

        fn window_closed(&mut self, _: &mut Ui, windows: &mut Windows, _: TargetId) {
            Self::choose(windows);
        }
    }

    #[test]
    fn preferences_chosen_after_the_step_read_them_are_read_by_another() {
        for chooses_in_step in [true, false] {
            let read = Rc::new(Cell::new(None));
            let themed = Themed {
                read: Rc::clone(&read),
                chooses_in_step,
            };
            let window = WindowSettings::new("Main", "org.example.Test");
            let mut app = open(look(), window, themed);
            if !chooses_in_step {
                app.close();
            }
            assert_eq!(read.get(), Some(ColorScheme::Dark), "{chooses_in_step}");
        }
    }
}
