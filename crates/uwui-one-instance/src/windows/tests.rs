//! Starts that meet, each on a thread, which holds the program's place as a process does; a process of its own where it dies; and
//! what a hostile or strange program may send.

use std::pin::pin;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::task::Wake;
use std::thread::JoinHandle;
use std::time::Instant;

use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, PostThreadMessageW, WM_QUIT};

use super::*;

/// Far above what it takes: a test that waits this long has failed.
const LONG: Patience = Patience {
    system: Duration::from_secs(20),
    first: Duration::from_secs(20),
};

/// For a first that does not answer: its last second is for the answer alone.
const SHORT: Patience = Patience {
    system: Duration::from_millis(300),
    first: Duration::from_millis(1300),
};

/// The name of the program that the test `name` plays, which no other run of the tests has.
fn named(name: &str) -> Identity {
    Identity::new(format!("org.example.{name}{}", std::process::id())).expect("an identity")
}

fn start(arguments: &[&str]) -> Start {
    Start {
        arguments: arguments.iter().map(OsString::from).collect(),
        folder: Some(r"C:\a".into()),
        token: ActivationToken::none(),
    }
}

/// The first start, which holds the name.
fn the_first(name: &Identity) -> (System, crate::Starts) {
    let system = System::new(name.clone());
    match claim(&system, start(&[]), LONG) {
        Claim::First(starts) => (system, starts),
        other => panic!("nobody else runs: {other:?}"),
    }
}

/// Another start, in a thread as in a process of its own: what became of it, and whether it is then the first.
fn another(name: &Identity, start: Start, patience: Patience) -> JoinHandle<Fate> {
    let name = name.clone();
    thread::spawn(move || Fate::of(&claim(&System::new(name), start, patience)))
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
fn next(starts: &mut crate::Starts) -> Start {
    let limit = Instant::now() + LONG.first;
    loop {
        if let Poll::Ready(start) = taken(starts) {
            return start.expect("the thread hears");
        }
        assert!(Instant::now() < limit, "no start came");
        thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until a start waits for the program.
fn until_one_waits(starts: &crate::Starts) {
    let limit = Instant::now() + LONG.first;
    while starts.0.shared.state().waiting.is_empty() {
        assert!(Instant::now() < limit, "no start came");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn another_start_ends_once_the_first_took_what_it_was_given_and_goes_on() {
    let name = named("Given");
    let (system, mut starts) = the_first(&name);
    assert!(taken(&mut starts).is_pending());
    // Not all of it is text.
    let mut given = start(&["--open", "notes.txt", ""]);
    given.arguments.push(OsString::from_wide(&[0xd800, 0x61]));
    let other = another(&name, given.clone(), LONG);
    // Not before the program takes it, though it came, nor in the turn that took it.
    until_one_waits(&starts);
    thread::sleep(Duration::from_millis(100));
    assert!(!other.is_finished());
    assert_eq!(system.due(), None);
    assert_eq!(next(&mut starts), given);
    thread::sleep(Duration::from_millis(100));
    assert!(!other.is_finished());
    assert_eq!(system.due(), Some(Duration::ZERO));
    system.speak();
    assert_eq!(system.due(), None);
    assert_eq!(other.join().expect("a start"), Fate::Given);
    assert!(taken(&mut starts).is_pending());
}

/// Whichever comes first, and though none has a loop yet: as many as a file manager starts for as many files.
#[test]
fn of_starts_at_once_one_runs_and_takes_all_the_others() {
    const ALL: usize = 40;
    let name = named("Together");
    let all: Vec<_> = (0..ALL)
        .map(|each| {
            let name = name.clone();
            thread::spawn(move || {
                let system = System::new(name);
                let claimed = claim(&system, start(&[&each.to_string()]), LONG);
                let fate = Fate::of(&claimed);
                let mut took = vec![each.to_string()];
                if let Claim::First(mut starts) = claimed {
                    // The time to make a window.
                    thread::sleep(Duration::from_millis(300));
                    while took.len() < ALL {
                        let start = next(&mut starts);
                        took.push(start.arguments[0].to_string_lossy().into_owned());
                        system.speak();
                    }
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
fn a_first_that_stops_taking_starts_leaves_its_place_to_one_whether_it_took_it_or_not() {
    for (name, takes) in [("Stops", false), ("StopsTaking", true)] {
        let name = named(name);
        let (system, mut starts) = the_first(&name);
        let other = another(&name, start(&["a"]), LONG);
        until_one_waits(&starts);
        if takes {
            assert!(matches!(taken(&mut starts), Poll::Ready(Some(_))));
        }
        drop(starts);
        // Too late: it is no longer the first.
        system.speak();
        assert_eq!(system.due(), None);
        assert_eq!(other.join().expect("a start"), Fate::First);
    }
}

/// Of several that wait, one takes the place, and the others are given to it.
#[test]
fn those_that_a_first_leaves_meet_again() {
    let name = named("Again");
    let (_, starts) = the_first(&name);
    let all: Vec<_> = (0..4)
        .map(|_| {
            let name = name.clone();
            thread::spawn(move || {
                let system = System::new(name);
                let claimed = claim(&system, start(&["a"]), LONG);
                let fate = Fate::of(&claimed);
                if let Claim::First(mut starts) = claimed {
                    for _ in 0..3 {
                        next(&mut starts);
                        system.speak();
                    }
                }
                fate
            })
        })
        .collect();
    let limit = Instant::now() + LONG.first;
    while starts.0.shared.state().waiting.len() < 4 {
        assert!(Instant::now() < limit, "they do not all come");
        thread::sleep(Duration::from_millis(5));
    }
    drop(starts);
    let fates: Vec<_> = (all.into_iter().map(|each| each.join().expect("a start"))).collect();
    let firsts = fates.iter().filter(|fate| **fate == Fate::First).count();
    let given = fates.iter().filter(|fate| **fate == Fate::Given).count();
    assert_eq!((firsts, given), (1, 3), "{fates:?}");
}

/// Names the program that [`a_first_of_its_own`] plays, and whether it takes the start that comes.
const PLAYS: &str = "UWUI_TEST_PLAYS_A_FIRST";

/// Not a test: the process that [`a_first_whose_process_ends_leaves_its_place`] ends.
#[test]
#[ignore = "played by another test, in a process of its own"]
fn a_first_of_its_own() {
    let Ok(plays) = std::env::var(PLAYS) else {
        return;
    };
    let (name, takes) = plays.split_once(' ').expect("two words");
    let (_system, mut starts) = the_first(&Identity::new(name).expect("an identity"));
    println!("first");
    until_one_waits(&starts);
    if takes == "takes" {
        next(&mut starts);
    }
    println!("came");
    thread::sleep(LONG.first);
}

/// The process of a test's own, ended if the test fails before it is.
struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_first_whose_process_ends_leaves_its_place() {
    use std::io::{BufRead, BufReader};

    for (name, takes) in [("Dies", "leaves"), ("DiesTaking", "takes")] {
        let name = named(name);
        let program = std::env::current_exe().expect("the tests' program");
        let mut process = Process(
            Command::new(program)
                .args(["--exact", "windows::tests::a_first_of_its_own"])
                .args(["--ignored", "--nocapture"])
                .env(PLAYS, format!("{} {takes}", name.as_str()))
                .stdout(Stdio::piped())
                .spawn()
                .expect("a process"),
        );
        let mut lines = BufReader::new(process.0.stdout.take().expect("its output")).lines();
        let mut until = |wanted: &str| {
            let mut lines = lines.by_ref().map_while(Result::ok);
            // The harness writes the test's name on the line that the first word ends.
            assert!(lines.any(|line| line.ends_with(wanted)), "no {wanted}");
        };
        until("first");
        let other = another(&name, start(&["a"]), LONG);
        until("came");
        assert!(!other.is_finished());
        drop(process);
        assert_eq!(other.join().expect("a start"), Fate::First, "{takes}");
    }
}

/// Opened by itself, it must not be opened again by the first once that one goes on.
#[test]
fn a_start_that_a_hung_first_did_not_take_runs_and_is_not_taken_later() {
    let name = named("Hung");
    let (system, mut starts) = the_first(&name);
    let other = another(&name, start(&["a"]), SHORT);
    until_one_waits(&starts);
    // From a second before it runs by itself, so that none is taken that hears of it too late.
    thread::sleep(SHORT.first.saturating_sub(MARGIN) + Duration::from_millis(100));
    assert!(!other.is_finished());
    assert!(taken(&mut starts).is_pending());
    let fate = other.join().expect("a start");
    assert_eq!(fate, Fate::Alone(Alone::Unanswered));
    assert!(taken(&mut starts).is_pending());
    // It goes on as before.
    let other = another(&name, start(&["b"]), LONG);
    assert_eq!(next(&mut starts), start(&["b"]));
    system.speak();
    assert_eq!(other.join().expect("a start"), Fate::Given);
}

/// It holds the name, and nothing hears for it.
#[test]
fn a_start_before_a_program_that_only_holds_the_name_runs_in_the_end() {
    let name = named("Deaf");
    let mut place = Place::of(&name).expect("a mutex");
    assert!(place.take(Duration::ZERO));
    let other = another(&name, start(&["a"]), SHORT);
    let fate = other.join().expect("a start");
    assert_eq!(fate, Fate::Alone(Alone::Unanswered));
}

/// Whether the program was woken, which looks at what waits as it is.
struct Woken(Arc<Shared>, AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        assert_eq!(self.0.state().waiting.len(), 1);
        self.1.store(true, Ordering::Relaxed);
    }
}

#[test]
fn who_waits_for_a_start_is_woken_as_it_comes() {
    let name = named("Waker");
    let (system, mut starts) = the_first(&name);
    let woken = Arc::new(Woken(Arc::clone(&starts.0.shared), AtomicBool::new(false)));
    let waker = Waker::from(Arc::clone(&woken));
    let pending = pin!(starts.next()).poll(&mut Context::from_waker(&waker));
    assert!(pending.is_pending());
    let other = another(&name, start(&["a"]), LONG);
    let limit = Instant::now() + LONG.first;
    while !woken.1.load(Ordering::Relaxed) {
        assert!(Instant::now() < limit, "nobody was woken");
        thread::sleep(Duration::from_millis(5));
    }
    next(&mut starts);
    system.speak();
    assert_eq!(other.join().expect("a start"), Fate::Given);
}

#[test]
fn a_program_without_a_system_is_alone_and_one_given_too_much_too() {
    let name = named("Alone");
    let absent = System::absent(name.clone());
    let fate = Fate::of(&claim(&absent, start(&[]), LONG));
    assert_eq!(fate, Fate::Alone(Alone::Unavailable));
    let (_system, _starts) = the_first(&name);
    let long = start(&["a".repeat(LONGEST).as_str()]);
    let other = another(&name, long, LONG);
    assert_eq!(other.join().expect("a start"), Fate::Alone(Alone::TooLong));
}

/// What the window of `starts` answers to `bytes`, marked with `mark`.
fn sent(starts: &crate::Starts, mark: usize, bytes: &[u8]) -> usize {
    let data = COPYDATASTRUCT {
        dwData: mark,
        cbData: u32::try_from(bytes.len()).expect("a length"),
        lpData: bytes.as_ptr().cast_mut().cast(),
    };
    let mut answer = 0;
    #[expect(unsafe_code, reason = "a call of Win32")]
    // SAFETY: as in `send`.
    let went = unsafe {
        SendMessageTimeoutW(
            starts.0.window,
            WM_COPYDATA,
            0,
            (&raw const data) as LPARAM,
            SMTO_ERRORONEXIT,
            10_000,
            &raw mut answer,
        )
    };
    assert_ne!(went, 0, "{}", io::Error::last_os_error());
    answer
}

#[test]
fn what_is_no_start_is_refused_and_ends_nothing() {
    let name = named("Hostile");
    let (system, mut starts) = the_first(&name);
    let (question, _taken, _gone) = ask(&name).expect("its events");
    let given = |argument: &[u16], question: u32| {
        let given = Given {
            until: u64::MAX,
            process: std::process::id(),
            question,
            folder: Vec::new(),
            arguments: vec![argument.to_vec()],
        };
        given.write()
    };
    let good = given(&[0x61], question);
    // Another version, what does not read, what is too long, a question that nobody asks, nothing.
    assert_eq!(sent(&starts, GIVEN + 1, &good), REFUSED);
    assert_eq!(sent(&starts, GIVEN, &good[..good.len() - 1]), REFUSED);
    let long = given(&[0x61; LONGEST + 1], question);
    assert_eq!(sent(&starts, GIVEN, &long), REFUSED);
    assert_eq!(sent(&starts, GIVEN, &given(&[0x61], u32::MAX)), REFUSED);
    assert_eq!(sent(&starts, GIVEN, &[]), REFUSED);
    assert!(taken(&mut starts).is_pending());
    // Each for its own fault: the same without one is held.
    assert_eq!(sent(&starts, GIVEN, &good), HELD);
    assert_eq!(next(&mut starts).arguments(), ["a"]);
    system.speak();
    #[expect(unsafe_code, reason = "calls of Win32")]
    // SAFETY: a live window, then a structure that is not there, which the window looks for; then messages without content, to the
    // window and to its thread, which any program of the session may send.
    unsafe {
        let window = starts.0.window;
        let mut answer = 0;
        let none = SMTO_ERRORONEXIT;
        SendMessageTimeoutW(window, WM_COPYDATA, 0, 0, none, 10_000, &raw mut answer);
        assert_ne!(answer, HELD);
        PostMessageW(window, WM_CLOSE, 0, 0);
        let thread = GetWindowThreadProcessId(window, null_mut());
        PostThreadMessageW(thread, WM_QUIT, 0, 0);
    }
    assert!(taken(&mut starts).is_pending());
    // It hears still, and a folder that leads nowhere certain is none.
    let mut relative = start(&["a"]);
    relative.folder = Some("..".into());
    let other = another(&name, relative, LONG);
    assert_eq!(next(&mut starts).folder(), None);
    system.speak();
    assert_eq!(other.join().expect("a start"), Fate::Given);
}

#[test]
fn what_waits_for_a_program_that_takes_nothing_is_bounded_and_the_late_leave_room() {
    let name = named("Many");
    let (_system, mut starts) = the_first(&name);
    // As the starts that ask do: the events by which each would be answered.
    let mut events = Vec::new();
    let mut give = |until: u64| {
        let (question, taken, gone) = ask(&name).expect("its events");
        events.push((taken, gone));
        let given = Given {
            until,
            process: std::process::id(),
            question,
            folder: Vec::new(),
            arguments: vec![vec![0x61; LONGEST - 1]],
        };
        sent(&starts, GIVEN, &given.write())
    };
    // As many as there is room for, which wait no more in a moment.
    let soon = moment() + 5000;
    for _ in 0..7 {
        assert_eq!(give(soon), HELD);
    }
    assert_eq!(give(u64::MAX), REFUSED);
    while moment() < soon {
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(give(u64::MAX), HELD);
    assert!(matches!(taken(&mut starts), Poll::Ready(Some(_))));
    assert!(taken(&mut starts).is_pending());
}

/// A first may hold those of an earlier process, whose number Windows gave to this one.
#[test]
fn a_question_is_never_asked_by_the_events_of_another() {
    let name = named("Asked");
    let (question, _taken, _gone) = ask(&name).expect("its events");
    let mut others = Vec::new();
    for other in question + 1..question + 20 {
        // One of the two is enough.
        let held = [Answer::Taken, Answer::Gone][usize::from(other % 2 == 0)];
        let name = event_name(&name, std::process::id(), other, held);
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: as in `ask`.
        let event = owned(unsafe { CreateEventW(null(), 1, 0, name.as_ptr()) });
        others.push(event.expect("an event"));
    }
    let (next, ..) = ask(&name).expect("its events");
    assert!(next >= question + 20, "{next} after {question}");
}

/// Windows looks for a window whatever the case of its title.
#[test]
fn names_that_differ_by_their_case_are_of_two_programs() {
    let name = named("case");
    let (_system, _starts) = the_first(&name);
    let other = Identity::new(name.as_str().replace("case", "CASE")).expect("an identity");
    assert!(holder(&other).expect("nobody holds it").is_none());
    assert!(holder(&name).expect("it runs").is_some());
}

#[test]
fn the_window_goes_with_the_starts() {
    let name = named("Goes");
    let (_system, starts) = the_first(&name);
    let window = starts.0.window;
    let lives = || {
        #[expect(unsafe_code, reason = "a call of Win32")]
        // SAFETY: it takes any handle, and tells of one that names no window.
        let lives = unsafe { IsWindow(window) };
        lives != 0
    };
    assert!(lives());
    drop(starts);
    let limit = Instant::now() + LONG.first;
    while lives() {
        assert!(Instant::now() < limit, "the window stays");
        thread::sleep(Duration::from_millis(5));
    }
}
