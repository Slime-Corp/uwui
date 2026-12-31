//! Starts that meet on a bus of the tests' own, each on a thread, and what a hostile or strange program may do there.

#[path = "../../../uwui-system-preferences/src/linux/tests/desktop.rs"]
#[allow(
    dead_code,
    reason = "shared with the tests of the system's preferences, which use all of it"
)]
mod desktop;
#[path = "../../../uwui-system/src/linux/tests/program.rs"]
mod program;

use std::os::unix::net::UnixListener;
use std::pin::pin;
use std::thread::{self, JoinHandle};

use uwui_dbus::Address;

use super::*;
use desktop::Bus as Daemon;
use program::Program;

const NAME: &str = "org.example.My-Notes";
const OBJECT: &str = "/org/example/My_Notes";

/// Far above what the bus takes: a test that waits this long has failed.
const LONG: Patience = Patience {
    system: Duration::from_secs(20),
    first: Duration::from_secs(20),
};

/// For a first that does not answer: its last second is for the answer alone.
const SHORT: Patience = Patience {
    system: Duration::from_millis(300),
    first: Duration::from_millis(1300),
};

type Data = HashMap<String, Variant>;

fn system(address: &Address) -> System {
    System::on(Identity::new(NAME).expect("an identity"), address.clone())
}

fn start(arguments: &[&str]) -> Start {
    Start {
        arguments: arguments.iter().map(OsString::from).collect(),
        folder: Some("/home/a".into()),
        token: ActivationToken::new("a-token"),
    }
}

/// The first start, which holds the name.
fn first(bus: &Daemon) -> (System, crate::Starts) {
    let system = system(&bus.address);
    match claim(&system, start(&[]), LONG) {
        Claim::First(starts) => (system, starts),
        other => panic!("nobody else runs: {other:?}"),
    }
}

/// Another start, in a thread as in a process of its own: what became of it, and whether it is then the first.
fn another(bus: &Daemon, start: Start, patience: Patience) -> JoinHandle<Fate> {
    let address = bus.address.clone();
    thread::spawn(move || Fate::of(&claim(&system(&address), start, patience)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fate {
    First,
    Given,
    Alone(Alone),
}

impl Fate {
    fn of(claim: &Claim) -> Fate {
        match claim {
            Claim::First(_) => Fate::First,
            Claim::Given => Fate::Given,
            Claim::Alone(why) => Fate::Alone(*why),
        }
    }
}

/// What the program finds now: none where nothing waits.
fn taken(starts: &mut crate::Starts) -> Poll<Option<Start>> {
    pin!(starts.next()).poll(&mut Context::from_waker(Waker::noop()))
}

/// The next start, awaited.
fn next(system: &System, starts: &mut crate::Starts) -> Start {
    let limit = Instant::now() + LONG.first;
    loop {
        if let Poll::Ready(start) = taken(starts) {
            return start.expect("the bus is there");
        }
        assert!(Instant::now() < limit, "no start came");
        turn(system, Duration::from_millis(20));
    }
}

/// A turn of a program that goes on, from the end of its work to the next.
fn turn(system: &System, left: Duration) {
    system.speak();
    wait(system, left);
    system.read();
}

/// What became of `other`, once `system`'s program has turned until it ended.
fn ended(system: &System, other: JoinHandle<Fate>) -> Fate {
    while !other.is_finished() {
        turn(system, Duration::from_millis(5));
    }
    other.join().expect("a start")
}

/// Turns `system` until a start waits for the program.
fn until_one_waits(system: &System, starts: &crate::Starts) {
    let limit = Instant::now() + LONG.first;
    while starts.0.shared.waiting.borrow().is_empty() {
        turn(system, Duration::from_millis(20));
        assert!(Instant::now() < limit, "no start came");
    }
}

/// Calls the program as another one of the session: the answer.
fn call(system: &System, program: &mut Program, member: &str, body: Body) -> Message {
    program.send(&Message::method_call(
        NAME,
        OBJECT,
        APPLICATION,
        member,
        body,
    ));
    answer(system, program)
}

/// The answer to the last call of `program`.
fn answer(system: &System, program: &mut Program) -> Message {
    let limit = Instant::now() + LONG.first;
    loop {
        turn(system, Duration::from_millis(5));
        let came = program.connection.read().expect("a read");
        program.connection.flush().expect("a write");
        // The bus answers `Hello` and the names too.
        let from_program = |message: &Message| message.sender.as_deref() != Some(BUS_NAME);
        if let Some(answer) = came.into_iter().find(from_program) {
            return answer;
        }
        assert!(Instant::now() < limit, "no answer came");
    }
}

/// The call that a start makes of `holder`, which plays the first.
fn asked(holder: &mut Program) -> Message {
    let limit = Instant::now() + LONG.first;
    loop {
        if let Some(call) = holder.calls().pop() {
            return call;
        }
        assert!(Instant::now() < limit, "it is asked nothing");
        thread::sleep(Duration::from_millis(5));
    }
}

fn activation(given: impl uwui_dbus::ToBus) -> Body {
    let data = Data::from([(GIVEN.to_owned(), Variant::new(given))]);
    Body::new((data,)).expect("a body")
}

#[test]
fn another_start_ends_once_the_first_took_what_it_was_given() {
    let bus = Daemon::start("once-given");
    let (system, mut starts) = first(&bus);
    assert!(taken(&mut starts).is_pending());
    // Not all of it is text.
    let mut given = start(&["--open", "notes.txt", ""]);
    given.arguments.push(OsString::from_vec(vec![0xff, b'a']));
    let other = another(&bus, given.clone(), LONG);
    // Not before the program takes it, though it came, nor before it had the time to answer it.
    until_one_waits(&system, &starts);
    thread::sleep(Duration::from_millis(100));
    assert!(!other.is_finished());
    assert_eq!(next(&system, &mut starts), given);
    thread::sleep(Duration::from_millis(100));
    assert!(!other.is_finished());
    assert_eq!(system.due(), Some(Duration::ZERO));
    // Read in the same turn, as one of its windows closes, which may end it.
    system.read();
    thread::sleep(Duration::from_millis(100));
    assert!(!other.is_finished());
    system.speak();
    assert_eq!(system.due(), None);
    assert_eq!(other.join().expect("a start"), Fate::Given);
    assert!(taken(&mut starts).is_pending());
}

/// Whichever comes first, and though none has a loop yet: as many as a file manager starts for as many files.
#[test]
fn of_starts_at_once_one_runs_and_takes_all_the_others() {
    const ALL: usize = 40;
    let bus = Daemon::start("once-together");
    let all: Vec<_> = (0..ALL)
        .map(|each| {
            let address = bus.address.clone();
            thread::spawn(move || {
                let system = system(&address);
                let claimed = claim(&system, start(&[&each.to_string()]), LONG);
                let fate = Fate::of(&claimed);
                let mut took = vec![each.to_string()];
                if let Claim::First(mut starts) = claimed {
                    // The time to make a window.
                    thread::sleep(Duration::from_millis(300));
                    while took.len() < ALL {
                        let start = next(&system, &mut starts);
                        took.push(start.arguments[0].to_string_lossy().into_owned());
                    }
                    turn(&system, Duration::ZERO);
                }
                (fate, took)
            })
        })
        .collect();
    let mut all: Vec<_> = (all.into_iter().map(|each| each.join().expect("a start"))).collect();
    let at = all.iter().position(|(fate, _)| *fate == Fate::First);
    let (_, mut took) = all.remove(at.expect("a first"));
    took.sort_by_key(|each| each.parse::<usize>().expect("a number"));
    let names: Vec<String> = (0..ALL).map(|each| each.to_string()).collect();
    assert_eq!(took, names);
    assert!(all.iter().all(|(fate, _)| *fate == Fate::Given), "{all:?}");
}

#[test]
fn a_first_that_ends_leaves_its_place_to_a_start_whether_it_took_it_or_not() {
    // As its process ends, the bus sees it go; as it only stops taking them, it says so.
    for (name, dies, takes) in [
        ("once-dies", true, false),
        ("once-dies-taking", true, true),
        ("once-stops", false, false),
        ("once-stops-taking", false, true),
    ] {
        let bus = Daemon::start(name);
        let (system, mut starts) = first(&bus);
        let other = another(&bus, start(&["a"]), LONG);
        until_one_waits(&system, &starts);
        if takes {
            assert!(matches!(taken(&mut starts), Poll::Ready(Some(_))));
        }
        drop(starts);
        assert_eq!(system.due(), Some(Duration::ZERO));
        // A process that dies reads no more.
        let fate = if dies {
            drop(system);
            other.join().expect("a start")
        } else {
            ended(&system, other)
        };
        assert_eq!(fate, Fate::First, "{name}");
    }
}

/// It asked who holds the name before the first stopped being it, and calls it after: it must not wait for nothing.
#[test]
fn a_start_that_calls_a_program_no_longer_the_first_is_answered() {
    let bus = Daemon::start("once-late-call");
    let (system, starts) = first(&bus);
    let mut late = Program::nameless(bus.connect());
    let empty = || Body::new((Data::new(),)).expect("a body");
    let refused = call(&system, &mut late, "Quit", empty());
    let holder = refused.sender.expect("the program's own name");
    drop(starts);
    turn(&system, Duration::ZERO);
    late.send(&Message::method_call(
        &holder,
        OBJECT,
        APPLICATION,
        "Activate",
        empty(),
    ));
    let told = answer(&system, &mut late);
    assert!(GONE.contains(&told.error_name.as_deref().expect("an error")));
}

/// Opened by itself, it must not be opened again by the first once that one goes on.
#[test]
fn a_start_that_a_hung_first_did_not_take_runs_and_is_not_taken_later() {
    let bus = Daemon::start("once-hung");
    let (system, mut starts) = first(&bus);
    let other = another(&bus, start(&["a"]), SHORT);
    assert_eq!(
        other.join().expect("a start"),
        Fate::Alone(Alone::Unanswered)
    );
    for _ in 0..5 {
        turn(&system, Duration::from_millis(20));
        assert!(taken(&mut starts).is_pending());
    }
    // It goes on as before.
    let other = another(&bus, start(&["b"]), LONG);
    assert_eq!(next(&system, &mut starts), start(&["b"]));
    assert_eq!(ended(&system, other), Fate::Given);
}

/// What the first is told leaves it the time to answer, and the start the time to hear it.
#[test]
fn a_start_says_that_it_stops_waiting_before_it_does() {
    let bus = Daemon::start("once-margin");
    let mut holder = Program::holding(NAME, bus.connect());
    let begun = moment();
    let other = another(&bus, start(&["a"]), SHORT);
    let (data,) = asked(&mut holder).body::<(Data,)>().expect("a map");
    let (_, given) = data[GIVEN].get::<(u32, Variant)>().expect("a version");
    let (_, _, until) = given.get::<Given>().expect("what it gives");
    assert_eq!(
        other.join().expect("a start"),
        Fate::Alone(Alone::Unanswered)
    );
    assert!(until > begun);
    assert!(moment() - until >= nanoseconds(MARGIN));
}

/// The bus gives the name to a start that waits for it no more.
#[test]
fn a_name_that_comes_too_late_is_given_back() {
    let bus = Daemon::start("once-late-name");
    let signal = |signal: &str| {
        let pid = bus.pid().to_string();
        let sent = std::process::Command::new("kill")
            .args([signal, &pid])
            .status();
        assert!(sent.expect("kill, which every system has").success());
    };
    signal("-STOP");
    let late = system(&bus.address);
    let fate = Fate::of(&claim(&late, start(&["a"]), SHORT));
    signal("-CONT");
    assert_eq!(fate, Fate::Alone(Alone::Unavailable));
    let limit = Instant::now() + LONG.first;
    while Fate::of(&claim(&system(&bus.address), start(&[]), SHORT)) != Fate::First {
        turn(&late, Duration::from_millis(20));
        assert!(
            Instant::now() < limit,
            "the name is held by one that waits no more"
        );
    }
}

thread_local!(static WAKES: RefCell<Option<System>> = const { RefCell::new(None) });

/// A program's waker that looks at the tie, as one that sets its loop's next wait.
struct Looks;

impl std::task::Wake for Looks {
    fn wake(self: std::sync::Arc<Self>) {
        WAKES.with_borrow(|system| system.as_ref().map(System::due));
        WAKES.take();
    }
}

#[test]
fn who_waits_for_a_start_is_woken_once_the_tie_is_free() {
    let bus = Daemon::start("once-waker");
    let (system, mut starts) = first(&bus);
    WAKES.set(Some(system.clone()));
    let waker = Waker::from(std::sync::Arc::new(Looks));
    let pending = pin!(starts.next()).poll(&mut Context::from_waker(&waker));
    assert!(pending.is_pending());
    let other = another(&bus, start(&["a"]), LONG);
    until_one_waits(&system, &starts);
    assert!(WAKES.take().is_none(), "nobody was woken");
    next(&system, &mut starts);
    assert_eq!(ended(&system, other), Fate::Given);
}

#[test]
fn without_a_bus_that_answers_a_start_is_alone() {
    let folder = std::env::temp_dir().join(format!("uwui-once-alone-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let missing = system(&Address::unix(folder.join("none")));
    let begun = Instant::now();
    let claimed = Fate::of(&claim(&missing, start(&[]), LONG));
    assert_eq!(claimed, Fate::Alone(Alone::Unavailable));
    assert!(begun.elapsed() < LONG.system / 2);

    let silent = UnixListener::bind(folder.join("silent")).expect("a socket");
    let deaf = system(&Address::unix(folder.join("silent")));
    let claimed = Fate::of(&claim(&deaf, start(&[]), SHORT));
    assert_eq!(claimed, Fate::Alone(Alone::Unavailable));
    drop(silent);

    let absent = System::absent(Identity::new(NAME).expect("an identity"));
    let claimed = Fate::of(&claim(&absent, start(&[]), LONG));
    assert_eq!(claimed, Fate::Alone(Alone::Unavailable));
    std::fs::remove_dir_all(&folder).expect("the folder goes");
}

#[test]
fn a_bus_that_goes_ends_the_starts() {
    let mut bus = Daemon::start("once-bus-goes");
    let (system, mut starts) = first(&bus);
    assert!(taken(&mut starts).is_pending());
    let other = another(&bus, start(&["a"]), LONG);
    until_one_waits(&system, &starts);
    bus.stop();
    // It lost the bus too, and runs by itself: the first must not open it again.
    let alone = Fate::Alone(Alone::Unavailable);
    assert_eq!(other.join().expect("a start"), alone);
    turn(&system, Duration::from_secs(5));
    assert_eq!(taken(&mut starts), Poll::Ready(None));
}

#[test]
fn a_first_that_reads_another_version_takes_nothing_and_the_start_runs() {
    let bus = Daemon::start("once-version");
    // One that a later version of this crate made.
    let (system, mut starts) = first(&bus);
    let mut later = Program::nameless(bus.connect());
    let told = call(
        &system,
        &mut later,
        "Activate",
        activation((VERSION + 1, Variant::new("anything"))),
    );
    assert_eq!(told.error_name.as_deref(), Some(NOT_SUPPORTED));
    assert!(taken(&mut starts).is_pending());
    drop(starts);
    drop(system);

    // And this one, before a first of that version, or a program that is no application at all.
    let mut holder = Program::holding(NAME, bus.connect());
    let other = another(&bus, start(&["a"]), LONG);
    let asked = asked(&mut holder);
    assert_eq!(asked.path.as_deref(), Some(OBJECT));
    holder.send(&Message::error(&asked, NOT_SUPPORTED, "another version"));
    assert_eq!(other.join().expect("a start"), Fate::Alone(Alone::Refused));
}

/// Another program guesses the call's number, and says that the first took it.
#[test]
fn an_answer_of_a_program_that_does_not_hold_the_name_is_not_heard() {
    let bus = Daemon::start("once-impostor");
    let mut holder = Program::holding(NAME, bus.connect());
    let mut impostor = Program::nameless(bus.connect());
    let other = another(&bus, start(&["a"]), LONG);
    let asked = asked(&mut holder);
    impostor.calls();
    impostor.send(&Message::method_return(&asked, Body::empty()));
    // Long enough for the bus to give it.
    thread::sleep(Duration::from_millis(200));
    assert!(!other.is_finished(), "it believed another program");
    holder.send(&Message::method_return(&asked, Body::empty()));
    assert_eq!(other.join().expect("a start"), Fate::Given);
}

/// As a desktop does whose file says `DBusActivatable`, without what a start of uwui's adds.
#[test]
fn a_launcher_opens_files_with_the_program_that_runs() {
    let bus = Daemon::start("once-launcher");
    let (system, mut starts) = first(&bus);
    let mut launcher = Program::nameless(bus.connect());
    let data = || Data::from([("desktop-startup-id".to_owned(), Variant::new("an-id"))]);
    let files = vec!["file:///home/a/b.txt".to_owned()];
    let body = Body::new((files, data())).expect("a body");
    launcher.send(&Message::method_call(
        NAME,
        OBJECT,
        APPLICATION,
        "Open",
        body,
    ));
    let opened = next(&system, &mut starts);
    assert_eq!(opened.arguments(), ["file:///home/a/b.txt"]);
    assert_eq!(opened.folder(), None);
    assert_eq!(opened.token().text(), Some("an-id"));
    assert_eq!(answer(&system, &mut launcher).kind, Kind::MethodReturn);

    let body = Body::new((data(),)).expect("a body");
    launcher.send(&Message::method_call(
        NAME,
        OBJECT,
        APPLICATION,
        "Activate",
        body,
    ));
    assert!(next(&system, &mut starts).arguments().is_empty());
}

#[test]
fn what_is_no_start_is_refused_and_takes_nothing() {
    let bus = Daemon::start("once-hostile");
    let (system, mut starts) = first(&bus);
    let mut program = Program::nameless(bus.connect());
    let given = |arguments: Vec<Vec<u8>>, folder: &[u8]| -> Given {
        (arguments, folder.to_vec(), u64::MAX)
    };
    let text = || Body::new(("a",)).expect("a body");
    for (member, body, error) in [
        ("Quit", Body::empty(), UNKNOWN_METHOD),
        ("ActivateAction", text(), UNKNOWN_METHOD),
        ("Activate", Body::empty(), INVALID),
        ("Open", text(), INVALID),
        ("Activate", activation("a"), INVALID),
        (
            "Activate",
            activation((VERSION, Variant::new(1_u32))),
            INVALID,
        ),
        (
            "Activate",
            activation((VERSION, Variant::new(given(vec![b"a\0b".to_vec()], b"")))),
            INVALID,
        ),
        (
            "Activate",
            activation((VERSION, Variant::new(given(vec![b"a".to_vec(); 5000], b"")))),
            TOO_MANY,
        ),
    ] {
        let told = call(&system, &mut program, member, body);
        assert_eq!(told.error_name.as_deref(), Some(error), "{member}");
        assert!(taken(&mut starts).is_pending(), "{member}");
    }
    // A folder that leads nowhere certain is none.
    let given = activation((VERSION, Variant::new(given(Vec::new(), b"../a"))));
    program.send(&Message::method_call(
        NAME,
        OBJECT,
        APPLICATION,
        "Activate",
        given,
    ));
    assert_eq!(next(&system, &mut starts).folder(), None);
    answer(&system, &mut program);

    // Nor is what another object is asked, though it reads; and who wants no answer has none.
    let body = Body::new((Data::new(),)).expect("a body");
    let mut other = Message::method_call(NAME, "/", APPLICATION, "Activate", body);
    other.flags |= NO_REPLY_EXPECTED;
    program.send(&other);
    other.flags = 0;
    let asked = program.connection.send(&other).expect("sent");
    let told = answer(&system, &mut program);
    assert_eq!(told.reply_serial, Some(asked));
    let unknown = "org.freedesktop.DBus.Error.UnknownObject";
    assert_eq!(told.error_name.as_deref(), Some(unknown));
    assert!(taken(&mut starts).is_pending());
}

#[test]
fn what_waits_for_a_program_that_takes_nothing_is_bounded_and_the_late_leave_room() {
    let bus = Daemon::start("once-many");
    let (system, mut starts) = first(&bus);
    let mut program = Program::nameless(bus.connect());
    let long = |until: u64| {
        let given: Given = (vec![vec![b'a'; (1 << 20) - 1]], Vec::new(), until);
        activation((VERSION, Variant::new(given)))
    };
    let give = |program: &mut Program, until: u64| {
        let call = Message::method_call(NAME, OBJECT, APPLICATION, "Activate", long(until));
        program.send(&call);
        let limit = Instant::now() + LONG.first;
        // More than a socket takes at once.
        while program.connection.wants_write() {
            turn(&system, Duration::from_millis(1));
            program.calls();
            assert!(Instant::now() < limit, "the bus takes nothing more");
        }
    };
    // As many as there is room for, which wait no more in a moment.
    let soon = moment() + nanoseconds(Duration::from_secs(3));
    for _ in 0..7 {
        give(&mut program, soon);
    }
    give(&mut program, u64::MAX);
    let refused = answer(&system, &mut program);
    assert_eq!(refused.error_name.as_deref(), Some(TOO_MANY));
    while moment() < soon {
        thread::sleep(Duration::from_millis(20));
    }
    give(&mut program, u64::MAX);
    assert_eq!(next(&system, &mut starts).arguments().len(), 1);
    assert!(taken(&mut starts).is_pending());
    assert_eq!(answer(&system, &mut program).kind, Kind::MethodReturn);
}

#[test]
fn a_start_that_was_given_too_much_runs_by_itself() {
    let bus = Daemon::start("once-long");
    let (_system, _starts) = first(&bus);
    let given = start(&["a".repeat(1 << 20).as_str()]);
    let other = another(&bus, given, LONG);
    assert_eq!(other.join().expect("a start"), Fate::Alone(Alone::TooLong));
}

/// The name is held by one that leaves each time it is called.
#[test]
fn a_program_that_always_leaves_does_not_hold_a_start_forever() {
    let bus = Daemon::start("once-leaves");
    let mut holder = Program::holding(NAME, bus.connect());
    let other = another(&bus, start(&["a"]), LONG);
    let limit = Instant::now() + LONG.first;
    while !other.is_finished() {
        for call in holder.calls() {
            holder.send(&Message::error(&call, NO_REPLY, "gone"));
        }
        assert!(Instant::now() < limit, "it asks again without end");
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(other.join().expect("a start"), Fate::Alone(Alone::Refused));
}

#[test]
fn at_rest_the_bus_tells_the_first_nothing() {
    let bus = Daemon::start("once-rest");
    let (system, mut starts) = first(&bus);
    while ready(&system) {
        system.read();
    }
    let other = another(&bus, start(&["a"]), LONG);
    next(&system, &mut starts);
    assert_eq!(ended(&system, other), Fate::Given);
    assert!(
        !ready(&system),
        "another start leaves nothing to read behind it"
    );
    assert_eq!(system.due(), None);
}

fn ready(system: &System) -> bool {
    let (socket, writes) = system.watched().expect("a bus");
    let mut flags = PollFlags::IN;
    flags.set(PollFlags::OUT, writes);
    let rest = Timespec::try_from(Duration::from_millis(150)).expect("a short wait");
    poll(&mut [PollFd::new(&*socket, flags)], Some(&rest)).expect("a poll") > 0
}
