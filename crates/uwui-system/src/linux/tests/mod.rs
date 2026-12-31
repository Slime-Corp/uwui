//! The tie against a bus of the tests' own, and with none.

#[path = "../../../../uwui-system-preferences/src/linux/tests/desktop.rs"]
#[allow(
    dead_code,
    reason = "shared with the tests of the system's preferences, which use all of it"
)]
mod desktop;
mod program;

use std::cell::{Cell, RefCell};
use std::os::unix::net::UnixListener;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use uwui_dbus::Body;

use super::*;
use desktop::{Bus as Daemon, PATH};
use program::Program;

/// Far above what the bus and the tie take: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long nothing must happen for the bus to be said at rest.
const REST: Duration = Duration::from_millis(150);

/// What became of a question.
#[derive(Clone, Debug, PartialEq)]
enum Fate {
    Answered(String),
    /// It was dropped without an answer.
    Lost,
}

type Fates = Rc<RefCell<Vec<Fate>>>;

/// A conversation that asks the portals one thing, and keeps their answer.
struct Question {
    call: u32,
    answer: Fate,
    fates: Fates,
    /// What it does as it is dropped.
    then: Option<Box<dyn FnOnce()>>,
}

impl Conversation for Question {
    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
        let answers = bus.answers(PORTAL, self.call, message);
        if answers {
            let (text,) = message.body().expect("a text");
            self.answer = Fate::Answered(text);
        }
        answers
    }

    fn left(&mut self, service: &str, _: &mut Bus) -> bool {
        service == PORTAL
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        self.fates.borrow_mut().push(self.answer.clone());
        if let Some(then) = self.then.take() {
            then();
        }
    }
}

fn identity() -> Identity {
    Identity::new("org.example.Notes").expect("an identity")
}

/// Asks the portals `text`.
fn ask(system: &System, text: &'static str, fates: &Fates, then: Option<Box<dyn FnOnce()>>) {
    let fates = Rc::clone(fates);
    system.converse(move |bus| {
        bus.meet_the_portals()?;
        let body = Body::new((text,))?;
        let call = bus.send(&Message::method_call(
            PORTAL,
            PATH,
            "org.example.Echo",
            "Ask",
            body,
        ))?;
        Ok(Question {
            call,
            answer: Fate::Lost,
            fates,
            then,
        })
    });
}

/// Whether the tie's socket is ready within `wait`.
fn ready(system: &System, wait: Duration) -> bool {
    let Some((socket, writes)) = system.watched() else {
        return false;
    };
    let mut flags = PollFlags::IN;
    flags.set(PollFlags::OUT, writes);
    let wait = Timespec::try_from(wait).expect("a short wait");
    poll(&mut [PollFd::new(&*socket, flags)], Some(&wait)).expect("a poll") > 0
}

/// Turns the tie until `done` gives something.
fn until<T>(system: &System, mut done: impl FnMut() -> Option<T>) -> T {
    let limit = Instant::now() + PATIENCE;
    loop {
        if let Some(done) = done() {
            return done;
        }
        if ready(system, Duration::from_millis(5)) {
            system.read();
        }
        assert!(Instant::now() < limit, "it never came");
    }
}

/// Turns the tie until nothing more comes.
fn settle(system: &System) {
    while ready(system, REST) {
        system.read();
    }
}

/// The next call of `member` that `portal` gets, with those that came before it.
fn called(system: &System, portal: &mut Program, member: &str) -> (Vec<Message>, Message) {
    let mut before = Vec::new();
    until(system, || {
        for call in portal.calls() {
            if call.member.as_deref() == Some(member) {
                return Some((std::mem::take(&mut before), call));
            }
            before.push(call);
        }
        None
    })
}

fn answer(portal: &mut Program, call: &Message, text: &str) {
    portal.send(&Message::method_return(
        call,
        Body::new((text,)).expect("a body"),
    ));
}

#[test]
fn a_tie_that_is_asked_nothing_joins_nothing() {
    let bus = Daemon::start("tie-idle");
    let system = System::on(identity(), bus.address.clone());
    system.read();
    assert!(system.watched().is_none());
    assert_eq!(system.due(), None);
}

#[test]
fn a_question_is_answered_and_then_the_bus_is_quiet() {
    let bus = Daemon::start("tie-asks");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    let (before, call) = called(&system, &mut portal, "Ask");
    let [register] = &before[..] else {
        panic!("the portals are told who asks, and nothing else: {before:?}");
    };
    assert_eq!(register.member.as_deref(), Some("Register"));
    let (name, _) = register
        .body::<(
            String,
            std::collections::HashMap<String, uwui_dbus::Variant>,
        )>()
        .expect("a name and options");
    assert_eq!(name, "org.example.Notes");
    assert!(
        !register.expects_reply(),
        "its answer would wake the program"
    );
    assert_eq!(*fates.borrow(), []);

    answer(&mut portal, &call, "yes");
    until(&system, || (!fates.borrow().is_empty()).then_some(()));
    assert_eq!(*fates.borrow(), [Fate::Answered("yes".to_owned())]);
    settle(&system);
    assert_eq!(system.due(), None);

    // The same connection serves the next one, and the portals know the program already.
    ask(&system, "two", &fates, None);
    let (before, _) = called(&system, &mut portal, "Ask");
    assert!(before.is_empty(), "{before:?}");
}

/// Any program of the session may send this one a reply, and guess the number of its call.
#[test]
fn an_answer_of_a_program_that_is_not_the_portal_is_not_heard() {
    let bus = Daemon::start("tie-impostor");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let mut impostor = Program::nameless(bus.connect());
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    let (_, call) = called(&system, &mut portal, "Ask");
    answer(&mut impostor, &call, "no");
    settle(&system);
    assert_eq!(*fates.borrow(), []);
    answer(&mut portal, &call, "yes");
    until(&system, || (!fates.borrow().is_empty()).then_some(()));
    assert_eq!(*fates.borrow(), [Fate::Answered("yes".to_owned())]);
}

/// The portals that take the place of those that left know nothing of the program.
#[test]
fn portals_that_leave_end_what_they_were_asked_and_the_next_ones_are_told_who_asks() {
    let bus = Daemon::start("tie-restart");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    called(&system, &mut portal, "Ask");
    let mut next = Program::holding(PORTAL, bus.connect());
    until(&system, || (!fates.borrow().is_empty()).then_some(()));
    assert_eq!(*fates.borrow(), [Fate::Lost]);
    ask(&system, "two", &fates, None);
    let (before, _) = called(&system, &mut next, "Ask");
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].member.as_deref(), Some("Register"));
}

#[test]
fn a_desktop_without_portals_says_so() {
    struct Refused(u32, Rc<Cell<bool>>);
    impl Conversation for Refused {
        fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
            let answers = bus.answers(PORTAL, self.0, message);
            if answers {
                assert_eq!(
                    message.error_name.as_deref(),
                    Some("org.freedesktop.DBus.Error.ServiceUnknown")
                );
                self.1.set(true);
            }
            answers
        }
        fn left(&mut self, _: &str, _: &mut Bus) -> bool {
            unreachable!("nobody held the name")
        }
    }
    let bus = Daemon::start("tie-none");
    let system = System::on(identity(), bus.address.clone());
    let refused = Rc::new(Cell::new(false));
    let seen = Rc::clone(&refused);
    system.converse(move |bus| {
        bus.meet_the_portals()?;
        let call = Message::method_call(PORTAL, PATH, "org.example.Echo", "Ask", Body::empty());
        Ok(Refused(bus.send(&call)?, seen))
    });
    until(&system, || refused.get().then_some(()));
}

#[test]
fn a_bus_that_goes_ends_every_question_and_one_that_is_not_there_takes_none() {
    let mut bus = Daemon::start("tie-gone");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    ask(&system, "two", &fates, None);
    called(&system, &mut portal, "Ask");
    bus.stop();
    until(&system, || (!fates.borrow().is_empty()).then_some(()));
    assert_eq!(*fates.borrow(), [Fate::Lost, Fate::Lost]);
    assert!(system.watched().is_none(), "nothing to watch");

    let asked = Rc::new(Cell::new(false));
    let begun = Rc::clone(&asked);
    system.converse(move |_| -> Result<Question, _> {
        begun.set(true);
        Err(ConnectionError::Closed)
    });
    assert!(!asked.get());
    assert_eq!(Rc::strong_count(&asked), 1, "it is dropped");
    assert_eq!(system.due(), None);
}

/// A program told that its question is lost may ask another at once, from where it learns so.
#[test]
fn what_ends_may_ask_again() {
    let bus = Daemon::start("tie-again");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    let again = {
        let (system, fates) = (system.clone(), Rc::clone(&fates));
        Box::new(move || ask(&system, "again", &fates, None))
    };
    ask(&system, "one", &fates, Some(again));
    let (_, call) = called(&system, &mut portal, "Ask");
    answer(&mut portal, &call, "yes");
    let (_, call) = called(&system, &mut portal, "Ask");
    assert_eq!(call.body::<(String,)>().expect("a text").0, "again");
}

#[test]
fn a_bus_too_busy_is_tried_again_then_the_question_is_lost() {
    let folder = std::env::temp_dir().join(format!("uwui-tie-busy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).expect("a folder");
    let address = Address::unix(folder.join("bus"));
    let listener = UnixListener::bind(folder.join("bus")).expect("a socket");
    // A queue of one, which `listen` may shorten once bound.
    rustix::net::listen(&listener, 0).expect("a shorter queue");
    let mut held = Vec::new();
    let (system, fates) = loop {
        let system = System::on(identity(), address.clone());
        let fates = Fates::default();
        ask(&system, "one", &fates, None);
        if system.due().is_some() {
            break (system, fates);
        }
        held.push(system);
        assert!(held.len() < 100, "the queue never fills");
    };
    let lost = Rc::new(());
    let waiting = Rc::clone(&lost);
    system.converse(move |_| -> Result<Question, _> {
        drop(waiting);
        Err(ConnectionError::Closed)
    });
    let mut tries = 0;
    while let Some(wait) = system.due() {
        assert_eq!(Rc::strong_count(&lost), 2, "it waits");
        assert!(system.watched().is_none());
        std::thread::sleep(wait);
        system.read();
        tries += 1;
        assert!(tries < 50, "it goes on for ever");
    }
    assert!(tries >= 3, "{tries}");
    assert_eq!(Rc::strong_count(&lost), 1, "it is lost");
    assert_eq!(*fates.borrow(), [], "it never began");
    std::fs::remove_dir_all(&folder).expect("removed");
}
