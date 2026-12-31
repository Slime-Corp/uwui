//! A program that runs once and ends as another start of it comes: that start is not lost with it.

use std::cell::Cell;
use std::error::Error;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Wake, Waker};
use std::time::{Duration, Instant};

use uwui::host::TargetId;
use uwui::text::Fonts;
use uwui::tree::Ui;
use uwui_dbus::Address;
use uwui_one_instance::{Claim, Starts};
use uwui_system::{Identity, System};

use super::Session;
use crate::app::{App, Asked, Look, WindowSettings, Windows};
use crate::preferences::Followed;

#[path = "../../../uwui-system-preferences/src/linux/tests/desktop.rs"]
#[allow(
    dead_code,
    reason = "shared with the tests of the system's preferences, which use all of it"
)]
mod desktop;

/// A program that takes the other starts, and quits by itself where it is told to.
struct Once {
    starts: Option<Starts>,
    took: Rc<Cell<usize>>,
    quits: Rc<Cell<bool>>,
}

impl App for Once {
    fn start(&mut self, ui: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
        let mut starts = self.starts.take().expect("started once");
        let took = Rc::clone(&self.took);
        ui.in_scope(|| {
            uwui::tasks::spawn(async move {
                while starts.next().await.is_some() {
                    took.set(took.get() + 1);
                }
            });
        });
        Ok(())
    }

    fn window_closed(&mut self, _: &mut Ui, windows: &mut Windows, _: TargetId) {
        (windows.iter_mut()).for_each(crate::app::Window::close);
    }

    fn step(&mut self, _: &mut Ui, windows: &mut Windows) {
        if self.quits.get() {
            (windows.iter_mut()).for_each(crate::app::Window::close);
        }
    }
}

/// Whether the interface asked for a turn.
#[derive(Default)]
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn system(address: &Address) -> System {
    let identity = Identity::new("org.example.Test").expect("an identity");
    System::on(identity, address.clone())
}

/// What ends the program.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Its own word, in its step.
    Quits,
    /// The person, who closes its one window.
    Closed,
    /// The person, who closes its main window: it closes the other as it is told.
    MainClosed,
}

/// What becomes of a start that reaches a program in the turn that ends it.
fn started_as_it_ends(name: &str, end: End) -> &'static str {
    let bus = desktop::Bus::start(name);
    let tie = system(&bus.address);
    let Claim::First(starts) = uwui_one_instance::claim(&tie) else {
        panic!("nobody else runs");
    };
    let (took, quit) = (Rc::default(), Rc::new(Cell::new(false)));
    let app = Once {
        starts: Some(starts),
        took: Rc::clone(&took),
        quits: Rc::clone(&quit),
    };
    let look = Look {
        fonts: Fonts::new(),
        kinds: Vec::new(),
        sheets: Vec::new(),
        themes: Vec::new(),
    };
    let windows = Windows::new(WindowSettings::new("Test", "org.example.Test"));
    let woken = Arc::new(Woken::default());
    let (waker, now) = (Waker::from(Arc::clone(&woken)), uwui_windowing::now());
    let mut session = Session::on_the_system(look, windows, app, waker, now).expect("a look");
    let mut preferences = Followed::default();
    session.start(&mut preferences).expect("a start");
    if end == End::MainClosed {
        (session.windows).open(WindowSettings::new("Other", "org.example.Test"));
    }
    // Until it rests: what wakes it then is the other start.
    loop {
        session.step(&mut preferences);
        if !woken.0.swap(false, Ordering::Relaxed) {
            break;
        }
    }

    let address = bus.address.clone();
    let other = std::thread::spawn(move || match uwui_one_instance::claim(&system(&address)) {
        Claim::First(_) => "first",
        Claim::Given => "given",
        Claim::Alone(_) => "alone",
    });
    let limit = Instant::now() + Duration::from_secs(20);
    // As the host's turn begins.
    while !woken.0.load(Ordering::Relaxed) {
        tie.read();
        std::thread::sleep(Duration::from_millis(1));
        assert!(Instant::now() < limit, "the start never came");
    }
    // The interface polls a task once in 4 ms: past that, the turn that ends the program lets it take the start.
    std::thread::sleep(Duration::from_millis(20));
    session.ui.set_now(uwui_windowing::now());
    if end == End::Quits {
        quit.set(true);
    } else {
        session.close_requested(Asked::Window(TargetId::MAIN));
    }
    if end != End::Closed {
        assert!(!session.ending());
        session.step(&mut preferences);
    }
    if end == End::MainClosed {
        assert!(!session.ending());
        let closed = session.close_windows(&mut preferences, |_, _| {});
        assert_eq!(closed, [TargetId::MAIN]);
        // As the host does for what stood on it.
        tie.read();
    }
    assert!(session.ending());
    // As the host ends the run.
    session.stop();
    drop(session);
    tie.read();
    assert_eq!(took.get(), 1, "the program takes it as it ends");
    other.join().expect("a start")
}

#[test]
fn a_start_that_comes_as_the_program_ends_takes_its_place() {
    assert_eq!(started_as_it_ends("once-closed", End::Closed), "first");
    assert_eq!(started_as_it_ends("once-quits", End::Quits), "first");
    let main_closed = started_as_it_ends("once-main-closed", End::MainClosed);
    assert_eq!(main_closed, "first");
}
