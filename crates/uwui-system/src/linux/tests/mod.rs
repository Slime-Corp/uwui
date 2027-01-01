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
use std::path::Path;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use uwui_dbus::{BUS_INTERFACE, BUS_NAME, BUS_PATH, Body, Kind};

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
    /// By the error of this name.
    Refused(String),
    /// It was dropped without an answer.
    Lost,
}

/// What the bus answers where nobody holds a name, nor can be started to.
const SERVICE_UNKNOWN: &str = "org.freedesktop.DBus.Error.ServiceUnknown";

type Fates = Rc<RefCell<Vec<Fate>>>;

/// A conversation that asks the portals one thing, and keeps their answer.
struct Question {
    text: &'static str,
    call: u32,
    answer: Fate,
    fates: Fates,
    given_up: Rc<Cell<bool>>,
    /// What it does as it is dropped.
    then: Option<Box<dyn FnOnce()>>,
}

impl Conversation for Question {
    fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
        bus.meet_the_portals()?;
        let body = Body::new((self.text,))?;
        self.call = bus.send(&Message::method_call(
            PORTAL,
            PATH,
            "org.example.Echo",
            "Ask",
            body,
        ))?;
        Ok(())
    }

    fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
        let answers = bus.answers(PORTAL, self.call, message);
        if answers {
            self.answer = match message.kind {
                Kind::Error => Fate::Refused(message.error_name.clone().expect("a name")),
                _ => Fate::Answered(message.body::<(String,)>().expect("a text").0),
            };
        }
        answers
    }

    fn left(&mut self, service: &str, _: &mut Bus) -> bool {
        service == PORTAL
    }

    fn is_given_up(&mut self, _: Option<&mut Bus>) -> bool {
        self.given_up.get()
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
    system.converse(Question {
        text,
        call: 0,
        answer: Fate::Lost,
        fates: Rc::clone(fates),
        given_up: Rc::default(),
        then,
    });
}

/// Turns the tie until a question ends: what became of it.
fn ended(system: &System, fates: &Fates) -> Fate {
    until(system, || fates.borrow_mut().pop())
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

/// Any program may send this one what only the bus says: that a name changed hands, or that a call reached nobody.
#[test]
fn what_only_the_bus_may_say_is_heard_from_it_alone() {
    let bus = Daemon::start("tie-forged");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let mut impostor = Program::nameless(bus.connect());
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    let (_, call) = called(&system, &mut portal, "Ask");
    let holder = portal.connection.unique_name().expect("a name").to_owned();
    let gone = Body::new((PORTAL, holder, "")).expect("a body");
    let mut forged = Message::signal(BUS_PATH, BUS_INTERFACE, "NameOwnerChanged", gone);
    forged.destination = call.sender.clone();
    impostor.send(&forged);
    impostor.send(&Message::error(&call, SERVICE_UNKNOWN, "no"));
    settle(&system);
    assert_eq!(*fates.borrow(), []);
    answer(&mut portal, &call, "yes");
    assert_eq!(ended(&system, &fates), Fate::Answered("yes".to_owned()));
}

/// The first question of a session most often finds portals that the bus starts for it: they were not there, and nothing left.
#[test]
fn portals_that_the_bus_starts_for_a_question_answer_it() {
    // It ends at once, well: the test takes the name in its place.
    let bus = Daemon::starting("tie-starts", PORTAL, "true");
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    settle(&system);
    assert_eq!(*fates.borrow(), [], "the bus holds the question");
    let mut portal = Program::holding(PORTAL, bus.connect());
    let (before, call) = called(&system, &mut portal, "Ask");
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].member.as_deref(), Some("Register"));
    answer(&mut portal, &call, "yes");
    assert_eq!(ended(&system, &fates), Fate::Answered("yes".to_owned()));
}

#[test]
fn a_desktop_without_portals_says_so_and_those_that_come_later_are_told_who_asks() {
    let bus = Daemon::start("tie-none");
    let system = System::on(identity(), bus.address.clone());
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    assert_eq!(
        ended(&system, &fates),
        Fate::Refused(SERVICE_UNKNOWN.to_owned())
    );
    let mut portal = Program::holding(PORTAL, bus.connect());
    settle(&system);
    ask(&system, "two", &fates, None);
    let (before, _) = called(&system, &mut portal, "Ask");
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].member.as_deref(), Some("Register"));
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

    fates.borrow_mut().clear();
    ask(&system, "three", &fates, None);
    assert_eq!(*fates.borrow(), [Fate::Lost], "at once");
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

/// A bus whose queue of connections is full, its listener in `folder`, and the tie whose question it did not take.
fn busy(folder: &Path) -> Busy {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir(folder).expect("a folder");
    let address = Address::unix(folder.join("bus"));
    let listener = UnixListener::bind(folder.join("bus")).expect("a socket");
    // A queue of one, which `listen` may shorten once bound.
    rustix::net::listen(&listener, 0).expect("a shorter queue");
    let mut held = Vec::new();
    loop {
        let connected = Connection::connect(&address, Descriptors::Refused);
        if let Err(ConnectionError::Busy) = connected {
            break;
        }
        held.push(connected.expect("a connection"));
        assert!(held.len() < 100, "the queue never fills");
    }
    let system = System::on(identity(), address);
    let fates = Fates::default();
    ask(&system, "one", &fates, None);
    assert!(system.due().is_some(), "it is to be tried again");
    assert!(system.watched().is_none());
    Busy {
        listener,
        held,
        system,
        fates,
    }
}

struct Busy {
    listener: UnixListener,
    held: Vec<Connection>,
    system: System,
    fates: Fates,
}

#[test]
fn a_bus_too_busy_is_tried_again_then_the_question_is_lost() {
    let folder = std::env::temp_dir().join(format!("uwui-tie-busy-{}", std::process::id()));
    let Busy {
        listener: _listener,
        held: _held,
        system,
        fates,
    } = busy(&folder);
    ask(&system, "two", &fates, None);
    let mut tries = 0;
    while let Some(wait) = system.due() {
        assert_eq!(*fates.borrow(), [], "they wait");
        std::thread::sleep(wait);
        system.read();
        tries += 1;
        assert!(tries < 50, "it goes on for ever");
    }
    assert!(tries >= 3, "{tries}");
    assert_eq!(*fates.borrow(), [Fate::Lost, Fate::Lost]);
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// What the program gives up does not wait for the bus, which is tried no more once nothing waits for it.
#[test]
fn a_question_given_up_while_the_bus_is_busy_ends_at_once() {
    let folder = std::env::temp_dir().join(format!("uwui-tie-given-up-{}", std::process::id()));
    let Busy {
        listener: _listener,
        held: _held,
        system,
        fates,
    } = busy(&folder);
    let given_up = Rc::new(Cell::new(false));
    let later = System::on(identity(), Address::unix(folder.join("bus")));
    later.converse(Question {
        text: "two",
        call: 0,
        answer: Fate::Lost,
        fates: Rc::clone(&fates),
        given_up: Rc::clone(&given_up),
        then: None,
    });
    later.read();
    assert_eq!(*fates.borrow(), [], "it waits");
    given_up.set(true);
    // Its next try is due, and would find the bus as busy.
    std::thread::sleep(later.due().expect("a try"));
    later.read();
    assert_eq!(*fates.borrow(), [Fate::Lost]);
    assert!(later.due().is_none(), "nothing is to be tried for");
    assert!(system.due().is_some(), "but for another's");
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// Once the bus takes the connection, what waited begins; what cannot is dropped with the tie free, and may ask again.
#[test]
fn a_question_that_a_busy_bus_held_begins_once_it_frees() {
    struct TooLong(Rc<Cell<bool>>, System);
    impl Conversation for TooLong {
        fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
            self.0.set(true);
            let body = Body::new(("a".repeat(uwui_dbus::MAX_MESSAGE + 1),))?;
            let call = Message::method_call(PORTAL, PATH, "org.example.Echo", "Ask", body);
            bus.send(&call).map(drop)
        }
        fn hear(&mut self, _: &Message, _: &mut Bus) -> bool {
            unreachable!("it never began")
        }
        fn left(&mut self, _: &str, _: &mut Bus) -> bool {
            unreachable!("it never began")
        }
    }
    impl Drop for TooLong {
        fn drop(&mut self) {
            ask(&self.1, "again", &Fates::default(), None);
        }
    }
    let folder = std::env::temp_dir().join(format!("uwui-tie-frees-{}", std::process::id()));
    let Busy {
        listener,
        held,
        system,
        fates,
    } = busy(&folder);
    let begun = Rc::new(Cell::new(false));
    system.converse(TooLong(Rc::clone(&begun), system.clone()));
    let taken: Vec<_> = held
        .iter()
        .map(|_| listener.accept().expect("a connection"))
        .collect();
    std::thread::sleep(system.due().expect("a try"));
    system.read();
    assert!(begun.get());
    assert!(system.watched().is_some() && system.due().is_none());
    assert_eq!(*fates.borrow(), [], "the first is under way");
    drop(taken);
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// Two crates may serve an object each on the program's one connection, as its starts and its icon in the tray.
#[test]
fn a_call_is_answered_by_the_one_that_serves_its_object() {
    /// Serves the object at its path, whose every method answers that path.
    struct Serving(&'static str);
    const CALLER: &str = "org.example.Caller";

    impl Conversation for Serving {
        fn begin(&mut self, bus: &mut Bus) -> Result<(), ConnectionError> {
            let here = Message::method_call(CALLER, "/", "org.example.Echo", "Here", Body::empty());
            bus.send(&here).map(drop)
        }

        fn hear(&mut self, message: &Message, bus: &mut Bus) -> bool {
            if message.kind == Kind::MethodCall {
                let body = Body::new((self.0,)).expect("a body");
                let answer = Message::method_return(message, body);
                bus.send(&answer).expect("sent");
            }
            false
        }

        fn left(&mut self, _: &str, _: &mut Bus) -> bool {
            false
        }

        fn serves(&self, path: &str) -> bool {
            path == self.0
        }
    }

    let bus = Daemon::start("serving");
    let mut caller = Program::holding(CALLER, bus.connect());
    let system = System::on(identity(), bus.address.clone());
    for path in ["/one", "/other"] {
        system.converse(Serving(path));
    }
    let mut heard = Vec::new();
    let mut hears = |count: usize, caller: &mut Program| -> Vec<Message> {
        until(&system, || {
            heard.extend(caller.connection.read().expect("a read"));
            heard.retain(|each: &Message| {
                matches!(
                    each.kind,
                    Kind::MethodCall | Kind::MethodReturn | Kind::Error
                ) && each.sender.as_deref() != Some(BUS_NAME)
            });
            (heard.len() >= count).then(|| std::mem::take(&mut heard))
        })
    };
    let program = hears(2, &mut caller)[0].sender.clone().expect("its name");
    for path in ["/one", "/other", "/none"] {
        let call = Message::method_call(&program, path, "org.example.Echo", "Ask", Body::empty());
        caller.send(&call);
    }
    let answers = hears(3, &mut caller);
    let given = answers.iter().map(|each| match each.kind {
        Kind::MethodReturn => each.body::<(String,)>().expect("a path").0,
        _ => "refused".to_owned(),
    });
    assert_eq!(given.collect::<Vec<_>>(), ["/one", "/other", "refused"]);
    settle(&system);
    assert!(
        caller.connection.read().expect("a read").is_empty(),
        "one is answered twice"
    );
}
