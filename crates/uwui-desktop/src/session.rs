//! An application's run, without a platform: its interface, its windows and the calls that the
//! host makes of it, in their order. Part of the host's core, tested without a window; a platform's
//! layer drives it.

use std::error::Error;
use std::ops::{Deref, DerefMut};
use std::task::Waker;
use std::time::Duration;

use uwui::host::TargetId;
use uwui::theme::{Look, LookError};
use uwui::time::{FrameShown, FrameSource, Instant};
use uwui::tree::Ui;
use uwui_system::LeadsBack;

use crate::app::{App, Asked, Close, Windows};
use crate::preferences::Followed;

/// Why an application did not start.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StartError {
    /// Its look is refused.
    #[error(transparent)]
    Look(LookError),
    /// Its [`App::start`] failed.
    #[error(transparent)]
    App(Box<dyn Error>),
}

impl StartError {
    /// What did not go, which the cause that its `Display` gives follows.
    pub(crate) fn what(&self) -> &'static str {
        match self {
            Self::Look(LookError::Documents(_)) => "the application's look does not read",
            Self::Look(_) => "the application's look is refused",
            Self::App(_) => "the application cannot start",
        }
    }
}

/// A value that a panic's unwinding forgets rather than drops: an application's state after a
/// panic, whose `Drop` is its code too, which may write the state that panicked
/// (`docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md`).
/// Dropped as any value otherwise.
pub(crate) struct Unwound<T>(Option<T>);

impl<T> Unwound<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Some(value))
    }

    /// The value, which leaves the guard.
    pub(crate) fn into_inner(mut self) -> T {
        self.0
            .take()
            .expect("an unwound value is held until it leaves")
    }
}

impl<T> Deref for Unwound<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
            .as_ref()
            .expect("an unwound value is held until it leaves")
    }
}

impl<T> DerefMut for Unwound<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0
            .as_mut()
            .expect("an unwound value is held until it leaves")
    }
}

impl<T> Drop for Unwound<T> {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Some(value) = self.0.take()
        {
            std::mem::forget(value);
        }
    }
}

/// An application's run: its interface, its windows and the application, until it ends.
pub(crate) struct Session<A> {
    pub(crate) ui: Ui,
    pub(crate) windows: Windows,
    app: A,
    /// The run ends: the application allowed the whole program to close, or its last window
    /// closes and it does not stay open.
    ending: bool,
    /// Whether the platform always leads the person back to a program without a window, which an
    /// application may then stay as ([`App::stays_open`]): macOS alone, by its Dock and its menu bar.
    /// Elsewhere the program's icon in the tray does, while it shows.
    may_stay: bool,
    /// The application stays open without a window.
    windowless: bool,
}

impl<A: App> Session<A> {
    /// Makes the interface in `look`, given `waker` and the host's time `now`, for `app` in
    /// `windows`, which [`start`](Self::start) then starts: the host holds the session before the
    /// application's first call, and a panic as the interface is made forgets the application,
    /// so that a panic never drops it.
    pub(crate) fn new(
        look: Look,
        windows: Windows,
        app: A,
        waker: Waker,
        now: Instant,
    ) -> Result<Self, StartError> {
        let app = Unwound::new(app);
        // The frame that uwui draws where the platform draws no bar reads its tokens from the look.
        let look = look.tokens(uwui::host::WINDOW_TOKENS);
        let mut ui = Ui::in_look(look).map_err(StartError::Look)?;
        // What leads the person back to the program may go at any time, which the run then counts from.
        if let Ok(system) = windows.system() {
            system.wake_by(&waker);
        }
        ui.set_waker(waker);
        // What the application adds as it starts, a notification, waits from the host's time,
        // not from the clock's zero.
        ui.set_frame_shown(TargetId::MAIN, FrameShown::new(now, FrameSource::Started));
        Ok(Self {
            ui,
            windows,
            app: app.into_inner(),
            ending: false,
            may_stay: cfg!(target_os = "macos"),
            windowless: false,
        })
    }

    /// [`Self::new`], the interface given the system's clocks, which a test simulates instead.
    pub(crate) fn on_the_system(
        look: Look,
        windows: Windows,
        app: A,
        waker: Waker,
        now: Instant,
    ) -> Result<Self, StartError> {
        let mut session = Self::new(look, windows, app, waker, now)?;
        session.ui.set_clock(uwui_windowing::now);
        session.ui.set_time_of_day(uwui_windowing::time_of_day);
        Ok(session)
    }

    /// Starts the application: its first call, the interface in the person's `preferences` as they are known.
    pub(crate) fn start(&mut self, preferences: &mut Followed) -> Result<(), StartError> {
        #[cfg(windows)]
        preferences.set_waker(self.ui.waker().clone());
        preferences.read();
        preferences.tell(&mut self.ui, &mut self.windows);
        let started = self
            .app
            .start(&mut self.ui, &mut self.windows)
            .map_err(StartError::App);
        self.settle_ending();
        started
    }

    /// The system resumed after `suspended`: in the log, and in the application's queue of
    /// actions, which its next step reads.
    pub(crate) fn resumed(&mut self, suspended: Duration) {
        tracing::info!(?suspended, "the system resumed");
        self.ui.resumed(suspended);
    }

    /// The application's step, after the events that came and before the frames: it reads the person's `preferences` as
    /// they are now, and those that it says they chose reach the interface at once, then a step of its own. Before it, the
    /// handlers of the elements took their actions; after it, what follows the signals written ran again, so that a
    /// change that shows nothing asks no frame.
    pub(crate) fn step(&mut self, preferences: &mut Followed) {
        preferences.tell(&mut self.ui, &mut self.windows);
        self.ui.settle();
        self.app.step(&mut self.ui, &mut self.windows);
        self.ui.settle();
        self.tell_after_the_step(preferences);
        self.settle_ending();
    }

    /// Gives the interface the `preferences` that the application chose in its step or since, and asks for another step
    /// where they are others: the application reads them there, for its themes.
    fn tell_after_the_step(&mut self, preferences: &mut Followed) {
        if preferences.tell(&mut self.ui, &mut self.windows) {
            self.ui.waker().wake_by_ref();
        }
    }

    /// The person or the system asked `asked` to close: the application chooses. A window that
    /// closes already, or the whole program as the run ends, is not asked again.
    pub(crate) fn close_requested(&mut self, asked: Asked) {
        if self.ending {
            return;
        }
        if let Asked::Window(target) = asked
            && self
                .windows
                .get(target)
                .is_none_or(|window| window.closing())
        {
            return;
        }
        let answer = self
            .app
            .close_requested(&mut self.ui, &mut self.windows, asked);
        if answer == Close::Allow {
            match asked {
                Asked::Window(target) => {
                    if let Some(window) = self.windows.get_mut(target) {
                        window.close();
                    }
                }
                Asked::Application => self.ending = true,
            }
        }
        self.settle_ending();
    }

    /// The window of `target` could not open on the platform: it closes as the application's own
    /// close would.
    pub(crate) fn window_failed(&mut self, target: TargetId) {
        if let Some(window) = self.windows.get_mut(target) {
            window.close();
        }
        self.settle_ending();
    }

    /// The person opened the application again: it is told where no window stays open.
    pub(crate) fn reopened(&mut self) {
        if !self.windows.any_stays() {
            self.app.reopened(&mut self.ui, &mut self.windows);
        }
    }

    /// The run ends once no window stays open, those that open counted, unless the application
    /// stays open without one. Once it does, what led the person back to it may go:
    /// [`show_if_lost`](Self::show_if_lost) then shows it rather than end it here.
    fn settle_ending(&mut self) {
        let none = !self.windows.any_stays();
        self.windowless = none
            && self.app.stays_open()
            && (self.may_stay || self.windowless || self.leads_back() != LeadsBack::No);
        self.ending |= none && !self.windowless;
    }

    /// Whether the person sees something of the program but its windows, which leads them back to it.
    fn leads_back(&self) -> LeadsBack {
        (self.windows.system()).map_or(LeadsBack::No, |system| system.leads_back())
    }

    /// Has an application without a window show itself once nothing leads the person back to it, as it does opened again: a
    /// bar that ended and did not come back leaves no icon. The run ends where it opens no window.
    fn show_if_lost(&mut self) {
        if !self.windowless || self.may_stay || self.leads_back() != LeadsBack::No {
            return;
        }
        tracing::info!("nothing leads back to the program, which has no window: it shows itself");
        self.reopened();
        self.windowless = false;
        self.settle_ending();
    }

    /// Shows the application for a reason that comes from outside: `reopened` by the person, or nothing that leads back to it any
    /// longer ([`show_if_lost`](Self::show_if_lost)). Whether the run ends, having no window to show.
    pub(crate) fn shows_itself(&mut self, reopened: bool) -> bool {
        if reopened {
            self.reopened();
        }
        self.show_if_lost();
        self.ending()
    }

    /// When the loop is to turn though nothing comes: for a task's timer, or [`show_if_lost`](Self::show_if_lost).
    pub(crate) fn next_wake(&self, now: Instant) -> Option<Instant> {
        let lost = self.lost_for().map(|left| now + left);
        [self.ui.next_wake(), lost].into_iter().flatten().min()
    }

    /// How long from now [`show_if_lost`](Self::show_if_lost) is to be called, while the application without a window waits for
    /// what led the person back to it: at once where a step took it away, or where the wait ended within a turn.
    fn lost_for(&self) -> Option<Duration> {
        match self.leads_back() {
            LeadsBack::Lost(left) if self.windowless && !self.may_stay => Some(left),
            LeadsBack::No if self.windowless && !self.may_stay => Some(Duration::ZERO),
            _ => None,
        }
    }

    /// Whether the run ends.
    pub(crate) fn ending(&self) -> bool {
        self.ending
    }

    /// Closes the windows that close after this step, while one stays or the application does
    /// without any: each taken from the windows, told to the application
    /// ([`App::window_closed`]), which may choose the person's `preferences` then, its outputs
    /// served by `serve`, then its target removed from the interface. The targets closed, which the
    /// host closes on the platform, in their order. Nothing goes as the run ends: the platform closes every window,
    /// and [`stop`](Self::stop) then finds the interface whole, every window's target and roots.
    pub(crate) fn close_windows(
        &mut self,
        preferences: &mut Followed,
        mut serve: impl FnMut(&mut Ui, TargetId),
    ) -> Vec<TargetId> {
        let mut closed = Vec::new();
        loop {
            self.settle_ending();
            if self.ending {
                return closed;
            }
            let Some(&target) = self.windows.closing().first() else {
                return closed;
            };
            self.windows.remove(target);
            self.app
                .window_closed(&mut self.ui, &mut self.windows, target);
            self.tell_after_the_step(preferences);
            serve(&mut self.ui, target);
            self.ui.remove_target(target);
            // What a field there still held reaches its handler now: no step may come after.
            self.ui.settle();
            closed.push(target);
        }
    }

    /// Ends the run: the application's last call, once the handlers took what came since its last step, what
    /// was typed in a field that keeps the focus included.
    pub(crate) fn stop(&mut self) {
        self.ui.commit_fields();
        self.ui.settle();
        self.app.stop(&mut self.ui);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod once;

#[cfg(test)]
mod tests {
    use uwui::action::{Action, ActionKind, FieldValue, Origin};
    use uwui::behaviour::KindSpec;
    use uwui::host::{Event, Input};
    use uwui::input::{ButtonState, Key, KeyCode, KeyEvent};
    use uwui::preferences::{ColorScheme, Preferences};
    use uwui::theme::StyleSheet;
    use uwui::time::{EventTime, Instant};
    use uwui::tree::{Element, RootSettings};

    use super::*;
    use crate::app::WindowSettings;

    /// An application that writes down each call made of it.
    #[derive(Default)]
    struct Told {
        calls: Vec<String>,
        fails: bool,
        keeps: bool,
        closes_in_step: bool,
        /// Opens a second window as it starts, a root on it.
        opens_second: bool,
        /// That root.
        second_root: Option<uwui::tree::ElementId>,
        /// Stays open without a window.
        stays: bool,
        /// Chooses the dark as a window closes, as a page of settings of its own does.
        chooses_dark: bool,
    }

    impl App for &mut Told {
        fn start(&mut self, ui: &mut Ui, windows: &mut Windows) -> Result<(), Box<dyn Error>> {
            self.calls.push("start".to_owned());
            if let Some(window) = windows.get_mut(TargetId::MAIN) {
                window.set_title("started");
            }
            if self.opens_second {
                let second = windows.open(WindowSettings::new("second", "org.example.Test"));
                self.second_root = Some(ui.add_root("second", RootSettings::on(second), |s| s));
            }
            if self.fails {
                return Err("no data".into());
            }
            Ok(())
        }

        fn step(&mut self, _: &mut Ui, windows: &mut Windows) {
            self.calls.push("step".to_owned());
            if self.closes_in_step
                && let Some(window) = windows.get_mut(TargetId::MAIN)
            {
                window.close();
            }
        }

        fn close_requested(&mut self, _: &mut Ui, _: &mut Windows, asked: Asked) -> Close {
            self.calls.push(format!("close_requested {asked:?}"));
            if self.keeps {
                Close::Keep
            } else {
                Close::Allow
            }
        }

        fn window_closed(&mut self, ui: &mut Ui, windows: &mut Windows, target: TargetId) {
            if self.chooses_dark {
                windows.set_preferences(Preferences::default().color_scheme(ColorScheme::Dark));
            }
            let whole = self
                .second_root
                .and_then(|root| ui.root_settings(root))
                .is_some_and(|root| root.target == target);
            self.calls.push(format!(
                "window_closed {} among {}, {}",
                target.0,
                windows.len(),
                if whole { "its target whole" } else { "" }
            ));
        }

        fn stays_open(&self) -> bool {
            self.stays
        }

        fn reopened(&mut self, _: &mut Ui, windows: &mut Windows) {
            self.calls.push(format!("reopened among {}", windows.len()));
            windows.open(WindowSettings::new("again", "org.example.Test"));
        }

        fn stop(&mut self, _: &mut Ui) {
            self.calls.push("stop".to_owned());
        }
    }

    fn look() -> Look {
        Look::new()
    }

    fn windows() -> Windows {
        Windows::new(WindowSettings::new("a window", "org.example.Test"))
    }

    fn start(app: &mut Told) -> Result<Session<&mut Told>, StartError> {
        let mut session = Session::new(
            look(),
            windows(),
            app,
            Waker::noop().clone(),
            Instant::from_nanos(7),
        )?;
        session.start(&mut Followed::default())?;
        Ok(session)
    }

    /// Writes down whether it was dropped.
    struct Dropped<'a>(&'a std::cell::Cell<bool>);

    impl Drop for Dropped<'_> {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    #[test]
    fn a_panics_unwinding_forgets_what_it_guards() {
        let dropped = std::cell::Cell::new(false);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guarded = Unwound::new(Dropped(&dropped));
            panic!("unwinds");
        }));
        assert!(unwound.is_err());
        assert!(!dropped.get(), "a panic's unwinding dropped the value");
        drop(Unwound::new(Dropped(&dropped)));
        assert!(dropped.get(), "a value was not dropped without a panic");
    }

    #[test]
    fn a_start_that_fails_is_reported_and_never_stopped() {
        let mut app = Told {
            fails: true,
            ..Told::default()
        };
        let error = start(&mut app).err().expect("the start fails");
        assert!(matches!(error, StartError::App(_)));
        assert_eq!(error.to_string(), "no data");
        assert_eq!(app.calls, ["start"]);
    }

    #[test]
    fn a_look_that_does_not_read_fails_the_start_before_the_application() {
        let mut app = Told::default();
        let look = look().sheet(StyleSheet::from_text("broken.style.kdl", "button {"));
        let error = Session::new(
            look,
            windows(),
            &mut app,
            Waker::noop().clone(),
            Instant::from_nanos(7),
        )
        .err()
        .expect("the look does not read");
        assert!(matches!(error, StartError::Look(LookError::Documents(_))));
        assert!(app.calls.is_empty());
    }

    #[test]
    fn two_kinds_of_one_name_fail_the_start_before_the_application() {
        static KNOB: KindSpec = KindSpec::new("mixer.knob");
        static ANOTHER: KindSpec = KindSpec::new("mixer.knob");
        let mut app = Told::default();
        let look = look().kinds(&[&KNOB, &ANOTHER]);
        let now = Instant::from_nanos(7);
        let error = Session::new(look, windows(), &mut app, Waker::noop().clone(), now)
            .err()
            .expect("two knobs");
        assert!(matches!(error, StartError::Look(LookError::Kinds(_))));
        let told = format!("{}: {error}", error.what());
        assert!(
            told.starts_with("the application's look is refused: ")
                && told.contains("the kind `mixer.knob` is declared already"),
            "{told}"
        );
        assert!(app.calls.is_empty());
    }

    #[test]
    fn a_close_asked_is_the_applications_choice() {
        let mut app = Told {
            keeps: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.close_requested(Asked::Window(TargetId::MAIN));
        session.close_requested(Asked::Application);
        assert!(!session.ending());
        session.step(&mut Followed::default());
        session.stop();
        assert_eq!(
            app.calls,
            [
                "start",
                "close_requested Window(TargetId(0))",
                "close_requested Application",
                "step",
                "stop"
            ]
        );

        let mut app = Told::default();
        let mut session = start(&mut app).expect("it starts");
        session.close_requested(Asked::Window(TargetId::MAIN));
        assert!(session.ending(), "its last window closes");
        // Asked again as it ends, the application is not asked twice.
        session.close_requested(Asked::Application);
        assert!(
            session
                .close_windows(&mut Followed::default(), |_, _| {})
                .is_empty()
        );
        session.stop();
        assert_eq!(
            app.calls,
            ["start", "close_requested Window(TargetId(0))", "stop"]
        );
    }

    #[test]
    fn an_application_that_closes_its_window_ends_without_being_asked() {
        let mut app = Told {
            closes_in_step: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.step(&mut Followed::default());
        assert!(session.ending());
        session.close_requested(Asked::Application);
        session.stop();
        assert_eq!(app.calls, ["start", "step", "stop"]);
    }

    /// A window closed while another stays is told, its target whole, then removed; the last ends
    /// the run whole, the termination asked once for every window
    /// (`docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md`).
    #[test]
    fn a_window_closed_while_another_stays_goes_and_the_last_ends_the_run() {
        let mut app = Told {
            opens_second: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        let second = TargetId(1);
        assert_eq!(session.windows.take_opening(), [second]);
        assert_eq!(session.windows.len(), 2);
        session.close_requested(Asked::Window(second));
        assert!(!session.ending(), "the first window stays");
        let mut served = Vec::new();
        let closed =
            session.close_windows(&mut Followed::default(), |_, target| served.push(target));
        assert_eq!(closed, [second]);
        assert_eq!(served, [second]);
        assert!(session.windows.get(second).is_none());
        let (list, _) = session.ui.frame(second);
        assert!(list.is_empty(), "its target went");
        // A close asked of a window gone asks nothing.
        session.close_requested(Asked::Window(second));
        // The whole program: asked once, then every window closes whole.
        session.close_requested(Asked::Application);
        assert!(session.ending());
        assert!(
            session
                .close_windows(&mut Followed::default(), |_, _| {})
                .is_empty()
        );
        session.stop();
        assert_eq!(
            app.calls,
            [
                "start",
                "close_requested Window(TargetId(1))",
                "window_closed 1 among 1, its target whole",
                "close_requested Application",
                "stop"
            ]
        );
    }

    #[test]
    fn a_handler_takes_what_came_before_its_window_closed_and_before_the_run_ends() {
        let mut app = Told {
            opens_second: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        let pressed = std::rc::Rc::new(std::cell::Cell::new(0));
        let typed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let main = session
            .ui
            .add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let roots = [session.app.second_root.expect("opened"), main];
        for root in roots {
            let pressed = std::rc::Rc::clone(&pressed);
            let typed = std::rc::Rc::clone(&typed);
            session.ui.view(root, move |children| {
                let button = Element::button("Save").on_press(move |_| {
                    pressed.set(pressed.get() + 1);
                });
                children.add("save", button, |_| {});
                let field = Element::text_field("").on_action(move |_, action| {
                    if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                        typed.borrow_mut().push(text.clone());
                    }
                });
                children.add("name", field, |_| {});
            });
        }
        let write = |ui: &mut Ui, target, root| {
            ui.set_focus(Some(ui.children(root)[1]));
            let event = KeyEvent::new(
                KeyCode::KeyA,
                Key::Character("a".to_owned()),
                ButtonState::Pressed,
            )
            .text("a".to_owned());
            let time = EventTime::simulated(Instant::ZERO);
            let _ = ui.event(Event::new(target, time, Input::Key(&event)));
        };
        let press = |ui: &mut Ui, root| {
            let button = ui.children(root)[0];
            ui.act(Action::new(Some(button), ActionKind::Press, Origin::Person));
        };
        session.ui.frame(TargetId(1));
        write(&mut session.ui, TargetId(1), roots[0]);
        press(&mut session.ui, roots[0]);
        session.close_requested(Asked::Window(TargetId(1)));
        session.close_windows(&mut Followed::default(), |_, _| {});
        assert_eq!((pressed.get(), typed.borrow().len()), (1, 1));
        session.ui.frame(TargetId::MAIN);
        write(&mut session.ui, TargetId::MAIN, main);
        press(&mut session.ui, main);
        session.close_requested(Asked::Application);
        session.stop();
        assert_eq!(pressed.get(), 2);
        assert_eq!(*typed.borrow(), ["a", "a"]);
    }

    /// Where the platform leads back to a program without a window, one that stays open is told
    /// that its last window closed, runs on, and is told that it is opened again, only while it
    /// has no window; elsewhere its last window ends it as any other.
    #[test]
    fn an_application_that_stays_open_outlives_its_last_window_where_the_platform_leads_back() {
        for may_stay in [true, false] {
            let mut app = Told {
                stays: true,
                ..Told::default()
            };
            let mut session = start(&mut app).expect("it starts");
            session.may_stay = may_stay;
            session.close_requested(Asked::Window(TargetId::MAIN));
            assert_eq!(session.ending(), !may_stay);
            let closed = session.close_windows(&mut Followed::default(), |_, _| {});
            if !may_stay {
                assert!(closed.is_empty(), "the run ends whole");
                continue;
            }
            assert_eq!(closed, [TargetId::MAIN]);
            session.step(&mut Followed::default());
            assert!(!session.ending(), "it runs without a window");
            session.reopened();
            assert_eq!(session.windows.take_opening(), [TargetId(1)]);
            session.reopened();
            session.close_requested(Asked::Application);
            assert!(session.ending(), "Quit ends it all the same");
            assert_eq!(
                app.calls,
                [
                    "start",
                    "close_requested Window(TargetId(0))",
                    "window_closed 0 among 0, ",
                    "step",
                    "reopened among 0",
                    "close_requested Application",
                ]
            );
        }
    }

    /// As the icon in the tray does, through the way back of the crate that shows one.
    #[test]
    fn what_shows_of_the_program_leads_back_to_it_and_it_shows_itself_once_that_is_gone() {
        for (stays, shows) in [(true, true), (true, false), (false, true)] {
            let mut app = Told {
                stays,
                ..Told::default()
            };
            let mut session = start(&mut app).expect("it starts");
            session.may_stay = false;
            let way = session.windows.system().expect("a system").way_back();
            if shows {
                way.open();
            }
            session.close_requested(Asked::Window(TargetId::MAIN));
            assert_eq!(session.ending(), !(stays && shows), "{stays}, {shows}");
            if session.ending() {
                continue;
            }
            let closed = session.close_windows(&mut Followed::default(), |_, _| {});
            assert_eq!(closed, [TargetId::MAIN]);
            session.show_if_lost();
            assert!(session.windows.is_empty() && session.lost_for().is_none());

            // The system takes the icon, and may bring it again.
            way.lose();
            session.show_if_lost();
            session.step(&mut Followed::default());
            assert!(session.windows.is_empty() && !session.ending());
            assert!(session.lost_for().is_some_and(|left| !left.is_zero()));
            way.open();
            assert_eq!(session.lost_for(), None);

            // Gone for good: a step alone does not end it.
            way.close();
            session.step(&mut Followed::default());
            assert!(!session.ending());
            session.show_if_lost();
            assert!(!session.ending());
            assert_eq!(session.windows.take_opening(), [TargetId(1)]);
            session.show_if_lost();
            assert_eq!(
                session
                    .app
                    .calls
                    .iter()
                    .filter(|call| call.starts_with("reopened"))
                    .count(),
                1,
                "it is shown once"
            );
            // Nothing leads back to it now: its last window ends it.
            session.close_requested(Asked::Window(TargetId(1)));
            assert!(session.ending());
        }
    }

    /// Nothing but this would turn the loop again: the system tells of an icon that it took, not of one that the program took.
    #[test]
    fn an_icon_that_a_step_takes_away_turns_the_loop_again() {
        let mut app = Told {
            stays: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.may_stay = false;
        let way = session.windows.system().expect("a system").way_back();
        way.open();
        session.close_requested(Asked::Window(TargetId::MAIN));
        session.close_windows(&mut Followed::default(), |_, _| {});
        // As the host goes through a turn.
        let now = Instant::from_nanos(7);
        assert!(!session.shows_itself(false));
        session.step(&mut Followed::default());
        assert_eq!(session.next_wake(now), None, "it rests");
        way.close();
        session.step(&mut Followed::default());
        assert_eq!(session.next_wake(now), Some(now));
        assert!(!session.shows_itself(false));
        assert_eq!(session.windows.take_opening(), [TargetId(1)]);
        assert_eq!(session.next_wake(now), None, "once");
    }

    /// The bar may end while a window shows, long before the last one closes, or just before it.
    #[test]
    fn the_last_window_closed_while_the_icon_may_come_again_leaves_the_program_waiting_for_it() {
        let mut app = Told {
            stays: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.may_stay = false;
        let way = session.windows.system().expect("a system").way_back();
        way.open();
        way.lose();
        assert_eq!(session.lost_for(), None, "a window shows");
        session.close_requested(Asked::Window(TargetId::MAIN));
        assert!(!session.ending());
        assert!(session.lost_for().is_some());
    }

    #[test]
    fn a_program_that_nothing_leads_back_to_ends_where_it_opens_no_window() {
        /// Stays open, and never opens a window again.
        struct Mute;
        impl App for Mute {
            fn start(&mut self, _: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
                Ok(())
            }
            fn step(&mut self, _: &mut Ui, _: &mut Windows) {}
            fn stays_open(&self) -> bool {
                true
            }
        }
        let (waker, now) = (Waker::noop().clone(), Instant::from_nanos(7));
        let mut session = Session::new(look(), windows(), Mute, waker, now).expect("made");
        session.may_stay = false;
        let way = session.windows.system().expect("a system").way_back();
        way.open();
        session.close_requested(Asked::Window(TargetId::MAIN));
        assert!(!session.ending());
        drop(way);
        session.show_if_lost();
        assert!(session.ending(), "it would run unseen");
    }

    /// Staying open is asked again at each step without a window: an application may stay for as
    /// long as a work of its own lasts.
    #[test]
    fn an_application_without_a_window_ends_at_the_first_step_after_which_it_no_longer_stays() {
        let mut app = Told {
            stays: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.may_stay = true;
        session.close_requested(Asked::Window(TargetId::MAIN));
        assert_eq!(
            session.close_windows(&mut Followed::default(), |_, _| {}),
            [TargetId::MAIN]
        );
        session.step(&mut Followed::default());
        assert!(!session.ending(), "it stays open");
        session.app.stays = false;
        session.step(&mut Followed::default());
        assert!(session.ending(), "it stays open no longer");
    }

    #[test]
    fn preferences_chosen_as_a_window_closes_reach_the_interface_before_its_next_frame() {
        let mut app = Told {
            opens_second: true,
            chooses_dark: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        let mut preferences = Followed::default();
        session.close_requested(Asked::Window(TargetId(1)));
        let closed = session.close_windows(&mut preferences, |_, _| {});
        assert_eq!(closed, [TargetId(1)]);
        let given = session.ui.preferences().color_scheme;
        assert_eq!(given, Some(ColorScheme::Dark));
    }

    #[test]
    fn a_window_that_fails_to_open_closes_and_the_first_failing_alone_ends_the_run() {
        let mut app = Told {
            opens_second: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.window_failed(TargetId(1));
        assert_eq!(
            session.close_windows(&mut Followed::default(), |_, _| {}),
            [TargetId(1)]
        );
        assert!(!session.ending());
        session.window_failed(TargetId::MAIN);
        assert!(session.ending(), "no window stays");
    }

    #[test]
    fn the_requests_of_the_start_wait_for_the_host() {
        let mut app = Told::default();
        let mut session = start(&mut app).expect("it starts");
        let window = session
            .windows
            .get_mut(TargetId::MAIN)
            .expect("the first window");
        assert_eq!(window.title(), "started");
        let requests = window.take_requests();
        assert!(requests.title && !requests.min_size && requests.fullscreen.is_none());
        assert!(!window.take_requests().title);
    }

    #[test]
    fn the_windows_activation_is_asked_once_its_last_request_kept() {
        let mut windows = windows();
        let window = windows.get_mut(TargetId::MAIN).expect("the first window");
        assert_eq!(window.take_requests().activation, None);
        window.request_attention();
        window.bring_to_front();
        assert_eq!(
            window.take_requests().activation,
            Some(uwui_windowing::Activation::Front)
        );
        assert_eq!(window.take_requests().activation, None);
        window.request_attention();
        assert_eq!(
            window.take_requests().activation,
            Some(uwui_windowing::Activation::Attention)
        );
    }

    #[test]
    fn each_window_opened_takes_a_target_never_given_before() {
        let mut windows = windows();
        let second = windows.open(WindowSettings::new("second", "org.example.Test"));
        assert_eq!(second, TargetId(1));
        windows.remove(second);
        let third = windows.open(WindowSettings::new("third", "org.example.Test"));
        assert_eq!(third, TargetId(2));
        assert_eq!(
            windows.take_opening(),
            [third],
            "a window gone is opened no more"
        );
        assert_eq!(
            windows
                .iter()
                .map(crate::Window::target)
                .collect::<Vec<_>>(),
            [TargetId::MAIN, third]
        );
    }

    #[test]
    fn a_resume_reaches_the_applications_next_step() {
        /// Writes down the resumes that its steps read.
        #[derive(Default)]
        struct Reads(Vec<std::time::Duration>);
        impl App for &mut Reads {
            fn start(&mut self, _: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
                Ok(())
            }
            fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
                for action in ui.take_actions() {
                    if let uwui::action::ActionKind::Resumed { suspended } = action.kind {
                        self.0.push(suspended);
                    }
                }
            }
        }
        let mut app = Reads::default();
        let mut session = Session::new(
            look(),
            windows(),
            &mut app,
            Waker::noop().clone(),
            Instant::from_nanos(7),
        )
        .expect("made");
        session.start(&mut Followed::default()).expect("it starts");
        session.step(&mut Followed::default());
        session.resumed(std::time::Duration::from_secs(90));
        session.step(&mut Followed::default());
        session.step(&mut Followed::default());
        drop(session);
        assert_eq!(app.0, [std::time::Duration::from_secs(90)]);
    }

    #[test]
    fn the_interface_has_the_hosts_time_before_the_application_starts() {
        let mut app = Told::default();
        let mut session = start(&mut app).expect("it starts");
        let (_, stats) = session.ui.frame(TargetId::MAIN);
        assert_eq!(
            stats.shown,
            uwui::time::FrameShown::new(Instant::from_nanos(7), uwui::time::FrameSource::Started)
        );
    }
}
