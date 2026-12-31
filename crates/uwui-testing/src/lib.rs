//! Tests of a program on uwui, without a window: act by role and name as a person does, read the
//! interface as text, assert.
//!
//! This crate drives an interface and knows no window: its host opens the program without one, as a
//! [`Program`]. An application on `uwui-desktop` is opened by `uwui_desktop::testing::open`, with that
//! crate's feature `testing`; what follows is the same on any host.
//!
//! ```ignore
//! let mut app = uwui_desktop::testing::open(look(), window(), Shopping::default());
//! app.find(Role::TextInput, "name").write("Milk");
//! app.find(Role::Button, "Add").press();
//! app.shows("Milk");
//! ```
//!
//! A test fails too on what the program runs on with and that no call told it ([`Ui::problems`]): a token
//! that no list declares, a text whose style names no font that is there, a shortcut that runs nothing, a class
//! that no rule names, two children of one key, a widget that ignores each new description. Each is told
//! where it is written, then what to write instead; there is no other way to silence one.
//!
//! And on a [widget](uwui::behaviour) whose drawing, size or meaning changes by what tells of no change, a
//! clock, a cell, a static: each frame of a test makes these calls again, and compares.
//!
//! What a test does passes where a person's own input does: a press moves the pointer to the middle of
//! what shows of the element and clicks there, and fails where something covers it, where it is out of
//! sight or disabled. Time is simulated: a test never waits for an animation, and gives the same result on
//! a slow machine.
//!
//! A test that fails, by any panic, tells on the standard error the interface as text and where the
//! picture of each window was written: `cargo test` gives the error, the tree and an image. With
//! [`REPORT_ENV_VAR`] set, a test that passes tells them too.
#![warn(clippy::exhaustive_enums)]

mod find;
mod kit;
mod picture;
mod report;
#[cfg(test)]
mod tests;
mod tree;

use std::time::Duration;

use uwui::declaration::Asks;
use uwui::host::{Event, Input, TargetId};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, Modifiers, NamedKey};
use uwui::shortcuts;
use uwui::time::{EventTime, Instant};
use uwui::tree::Ui;

pub use find::Found;
pub use kit::{Kit, Tried, Way};
pub use picture::Picture;
pub use report::REPORT_ENV_VAR;
pub use uwui::tree::Role;

/// The names of the actions of `ui` that the person alone runs.
fn kept_from_agents(ui: &Ui) -> Vec<String> {
    let kept = ui
        .actions()
        .iter()
        .filter(|action| action.asks() == Asks::Person);
    kept.map(|action| action.name().to_owned()).collect()
}

/// The time between two frames of what moves, as on a display at 60 Hz.
const FRAME: Duration = Duration::from_nanos(16_666_667);

/// How long what moves is followed after each act: an animation without an end, a bar of progress
/// without a share, moves on from there at the next.
const SETTLES_WITHIN: Duration = Duration::from_secs(1);

/// The time that a person takes before each press: above what makes two clicks one double click, and
/// above the half second for which a guarded element refuses a press that may have been meant for
/// what it covered.
const BEFORE_A_PRESS: Duration = Duration::from_millis(600);

/// How long, on the machine's clock, a test waits for what a thread of the program does to show.
const SHOWS_WITHIN: Duration = Duration::from_secs(10);

/// A window that a program has open.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Window {
    /// The interface's target that it shows.
    pub target: TargetId,
    /// Its title.
    pub title: String,
    /// The size of its content, in logical pixels.
    pub size: [u32; 2],
}

impl Window {
    /// The window titled `title`, its content of `size`, which shows `target`.
    pub fn new(target: TargetId, title: impl Into<String>, size: [u32; 2]) -> Self {
        Self {
            target,
            title: title.into(),
            size,
        }
    }
}

/// A program that its host runs without a window, for [`Tested`] to drive. A host of uwui's writes it
/// once for all its programs.
pub trait Program {
    /// The program's interface, whole after the program ended too.
    fn ui(&self) -> &Ui;

    /// The program's interface, to give it a person's input.
    fn ui_mut(&mut self) -> &mut Ui;

    /// The windows open, in the order that they opened; none once the program ended.
    fn windows(&self) -> Vec<Window>;

    /// A turn of the host's loop at `now`: the outputs of what came since the last one served, the
    /// program's step, its windows opened and closed, then a frame of each window that needs one.
    fn turn(&mut self, now: Instant);

    /// Whether something that no frame shows asks another turn at once: a wake that the interface asked for,
    /// an answer owed to the program.
    fn turn_asked(&self) -> bool;

    /// Waits at most `limit`, on the machine's clock, for a wake asked by a thread of the program, by a
    /// channel or by the interface's waker: whether one came since the last turn began, at once where it did
    /// already.
    fn wait_for_wake(&mut self, limit: Duration) -> bool;

    /// The person asks the window of `target` closed, as by its button.
    fn ask_to_close(&mut self, target: TargetId);

    /// What the window of `target` showed at its last frame.
    ///
    /// # Errors
    ///
    /// What kept it from being drawn, in words: no GPU, no frame yet.
    fn picture(&self, target: TargetId) -> Result<Picture, String>;
}

/// A program under test: its interface found, used and read as a person does.
///
/// Every act lets the program step and its interface draw until nothing moves, for a second of
/// simulated time at most, so that what follows reads its effect. A method that cannot do what it is
/// asked, or finds otherwise than it asserts, panics at the test's own line.
pub struct Tested<P: Program> {
    program: P,
    now: Instant,
}

impl<P: Program> Tested<P> {
    /// Drives `program`, started at `now`, once it is at rest.
    ///
    /// # Panics
    ///
    /// Where something is wrong in the program that it runs on with ([`Ui::problems`]), as after every
    /// act: each problem says what to write instead.
    #[track_caller]
    pub fn new(program: P, now: Instant) -> Self {
        let mut tested = Self { program, now };
        tested.program.ui_mut().check_behaviours(true);
        tested.settle();
        tested
    }

    /// The program's interface, to read what this crate gives no word for.
    pub fn ui(&self) -> &Ui {
        self.program.ui()
    }

    /// The windows open, in the order that they opened; none once the program ended.
    pub fn windows(&self) -> Vec<Window> {
        self.program.windows()
    }

    /// The one element of `role` named `name`, in any window: what it is and says to who does not
    /// see it, as [`Tested::tree`] writes them. An element without a name is found by `""`.
    ///
    /// # Panics
    ///
    /// Where none is, or several are: [`Found::find`] looks below one element alone.
    #[track_caller]
    pub fn find(&mut self, role: Role, name: &str) -> Found<'_, P> {
        Found::below(self, None, role, name)
    }

    /// Asserts that a window shows `text`, in sight: the whole of an element's name or of its value, within
    /// its window and what scrolls it. What another root draws over it is not looked at: a
    /// [`picture`](Tested::picture) tells it, and a press there fails.
    ///
    /// # Panics
    ///
    /// Where none does.
    #[track_caller]
    pub fn shows(&self, text: &str) {
        let found = self.saying(text);
        let Some(first) = found.first() else {
            fail(format!("nothing says {text:?}"), &self.near(text));
        };
        if found.iter().all(|each| each.bounds.is_none()) {
            fail(
                format!("{} says {text:?} out of sight", find::named(first)),
                find::OUT_OF_SIGHT,
            );
        }
    }

    /// Asserts that no window shows `text` in sight, as [`Tested::shows`] reads it.
    ///
    /// # Panics
    ///
    /// Where one does.
    #[track_caller]
    pub fn hides(&self, text: &str) {
        if let Some(shown) = self
            .saying(text)
            .into_iter()
            .find(|each| each.bounds.is_some())
        {
            fail(
                format!("{} says {text:?}, at {}", find::named(&shown), shown.path),
                "do first what takes it away, or `wait` for as long as it stays",
            );
        }
    }

    /// The interface as text, each window then its elements that mean something, one a line, each below
    /// what holds it: its role, its name, then what it holds and its states.
    pub fn tree(&self) -> String {
        tree::text(self.program.ui(), &self.program.windows())
    }

    /// The names of the declared actions that no agent may run, which are the person's alone, in the order of
    /// their declaration: for a test that holds a program to those that it means to keep so. One forgotten,
    /// without its [`Declaration::for_agents`](uwui::declaration::Declaration::for_agents), is among them.
    ///
    /// ```ignore
    /// assert_eq!(app.actions_kept_from_agents(), ["account.pay"]);
    /// ```
    pub fn actions_kept_from_agents(&self) -> Vec<String> {
        kept_from_agents(self.ui())
    }

    /// What the window of `target` shows.
    ///
    /// # Panics
    ///
    /// Where it cannot be drawn, as on a machine without a GPU nor a driver that draws on the processor.
    #[track_caller]
    pub fn picture(&self, target: TargetId) -> Picture {
        match self.program.picture(target) {
            Ok(picture) => picture,
            Err(cause) => fail(
                format!("window {} cannot be drawn: {cause}", target.0),
                "ask for a window that is open, on a machine with a graphics card or a driver that draws \
                 on the processor, as lavapipe on Linux",
            ),
        }
    }

    /// Presses the keys of `chord` in the window in use, as a table of shortcuts writes them: `F11`,
    /// `Escape`, `Primary+Shift+Z`, where `Primary` is Ctrl, or ⌘ on macOS.
    ///
    /// # Panics
    ///
    /// Where `chord` writes no keys, or the program ended.
    #[track_caller]
    pub fn press_keys(&mut self, chord: &str) {
        self.check_open("press keys");
        let platform = self.program.ui().platform();
        let (modifiers, key) = match shortcuts::keys(chord, platform) {
            Ok(keys) => keys,
            Err(why) => panic!("no such keys: {why}"),
        };
        let target = self.program.ui().active_target();
        let held = modifiers != Modifiers::default();
        if held {
            self.give(target, Input::Modifiers(modifiers));
        }
        // A key held with a modifier but Shift gives no text.
        let types = !(modifiers.control || modifiers.alt || modifiers.super_key);
        let text = text_of(&key).filter(|_| types);
        self.strike(target, key, text);
        if held {
            self.give(target, Input::Modifiers(Modifiers::default()));
        }
        self.settle();
    }

    /// Lets `time` pass, simulated: what waits for it comes, as a notification's end.
    #[track_caller]
    pub fn wait(&mut self, time: Duration) {
        self.pass(time);
        self.settle();
    }

    /// Waits for `text` to show, as [`Tested::shows`] reads it, ten seconds at most of the machine's own
    /// clock: for what a thread of the program does aside, as a file that it reads. The program steps
    /// each time that a thread sends it something ([`uwui::tasks`]), or wakes it ([`Ui::waker`]).
    ///
    /// # Panics
    ///
    /// Where it does not show in time, or the program ended.
    #[track_caller]
    pub fn wait_to_show(&mut self, text: &str) {
        let start = std::time::Instant::now();
        let mut wakes = 0;
        while self.saying(text).iter().all(|each| each.bounds.is_none()) {
            self.check_open("wait");
            let left = SHOWS_WITHIN.saturating_sub(start.elapsed());
            if left.is_zero() || !self.program.wait_for_wake(left) {
                fail(
                    format!(
                        "{text:?} did not show within {} s; wakes of the interface by the program's \
                         threads meanwhile: {wakes}",
                        SHOWS_WITHIN.as_secs()
                    ),
                    "have the thread send what it has by a channel of `uwui::tasks`, and a task of the \
                     program's write it in a signal; `tree` tells what shows",
                );
            }
            wakes += 1;
            self.settle();
        }
    }

    /// Asks the window in use closed, as the person does by its button: the program chooses. The program
    /// ends with its last window: [`Tested::windows`] is then empty.
    ///
    /// # Panics
    ///
    /// Where the program ended.
    #[track_caller]
    pub fn close(&mut self) {
        self.check_open("close a window");
        let target = self.program.ui().active_target();
        self.program.ask_to_close(target);
        self.settle();
    }

    /// Checks that a window is open, to `act` in.
    #[track_caller]
    fn check_open(&self, act: &str) {
        if self.program.windows().is_empty() {
            fail(
                format!("cannot {act}: the program ended, or has no window open"),
                "do it before the window closes, or open one",
            );
        }
    }

    /// Gives the interface one event of the person's on `target`, now.
    fn give(&mut self, target: TargetId, input: Input<'_>) {
        let event = Event::new(target, EventTime::simulated(self.now), input);
        // Taken or not: a key that no element takes is a key pressed for nothing, as a person may.
        let _ = self.program.ui_mut().event(event);
    }

    /// Presses and releases one key, which gives `text`.
    fn strike(&mut self, target: TargetId, key: Key, text: Option<String>) {
        let event = |state| KeyEvent::new(KeyCode::Unidentified, key.clone(), state);
        self.give(target, Input::Key(&event(ButtonState::Pressed).text(text)));
        self.give(target, Input::Key(&event(ButtonState::Released)));
    }

    /// Lets the program step and its windows draw until nothing moves, within [`SETTLES_WITHIN`], then
    /// checks that nothing is wrong in it.
    #[track_caller]
    fn settle(&mut self) {
        self.program.turn(self.now);
        let end = self.now + SETTLES_WITHIN;
        while self.moves() && self.now < end {
            self.now += FRAME;
            self.program.turn(self.now);
        }
        let problems: Vec<String> = self.ui().problems().map(ToString::to_string).collect();
        assert!(
            problems.is_empty(),
            "the program runs on with what is wrong in it:\n{}",
            problems.join("\n")
        );
    }

    /// Lets `time` pass, with a turn for each frame of what moves and at each time that a window or a task
    /// waits for.
    fn pass(&mut self, time: Duration) {
        let end = self.now + time;
        loop {
            let next = self.now + FRAME;
            let next = if self.moves() {
                next
            } else {
                match self.due() {
                    Some(due) => due.max(next),
                    None => break,
                }
            };
            if next > end {
                break;
            }
            self.now = next;
            self.program.turn(self.now);
        }
        self.now = end;
    }

    /// Whether a window or the program asks another turn at once.
    fn moves(&self) -> bool {
        let windows = self.program.windows();
        let soon = self.now + FRAME;
        !windows.is_empty()
            && (self.program.turn_asked()
                || self.program.ui().next_wake().is_some_and(|at| at <= soon)
                || windows
                    .iter()
                    .any(|window| self.program.ui().needs_frame(window.target)))
    }

    /// The first time that a window or a task waits for.
    fn due(&self) -> Option<Instant> {
        let (ui, windows) = (self.program.ui(), self.program.windows());
        let frames = windows
            .iter()
            .filter_map(|window| ui.next_frame_due(window.target));
        let tasks = ui.next_wake().filter(|_| !windows.is_empty());
        frames.chain(tasks).min()
    }
}

impl<P: Program> Drop for Tested<P> {
    fn drop(&mut self) {
        report::at_the_end(&self.program);
    }
}

/// The text that `key` gives as it is pressed alone, as [`KeyEvent::text`] says.
fn text_of(key: &Key) -> Option<String> {
    match key {
        Key::Character(character) => Some(character.clone()),
        Key::Named(NamedKey::Enter) => Some("\r".to_owned()),
        Key::Named(NamedKey::Tab) => Some("\t".to_owned()),
        Key::Named(NamedKey::Backspace) => Some("\u{8}".to_owned()),
        Key::Named(NamedKey::Escape) => Some("\u{1b}".to_owned()),
        Key::Named(NamedKey::Space) => Some(" ".to_owned()),
        _ => None,
    }
}

/// Ends the test at its own line, in the form of every error of uwui: what is wrong, then what to do.
#[track_caller]
fn fail(message: String, fix: &str) -> ! {
    panic!("{message}\n  fix: {fix}")
}
