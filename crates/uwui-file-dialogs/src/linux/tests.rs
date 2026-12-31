//! The window of a portal that the tests play, on a bus of their own.

#[path = "../../../uwui-system-preferences/src/linux/tests/desktop.rs"]
#[allow(
    dead_code,
    reason = "shared with the tests of the system's preferences, which use all of it"
)]
mod desktop;
#[path = "../../../uwui-system/src/linux/tests/program.rs"]
mod program;

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use uwui_system::{Identity, ParentWindow};

use super::*;
use crate::{Answer, FileDialog};
use desktop::Bus as Daemon;
use program::Program;

/// Far above what the bus and the crate take: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long nothing must happen for the bus to be said at rest.
const REST: Duration = Duration::from_millis(150);

type Options = HashMap<String, Variant>;

/// A portal that a test plays, and the program that asks it.
struct Stage {
    portal: Program,
    system: System,
    bus: Daemon,
}

/// A window that the portal was asked to show.
struct Shown {
    call: Message,
    /// The program's window that it is to stand on.
    window: String,
    title: String,
    options: Options,
}

/// Counts the times that a task is woken.
#[derive(Default)]
struct Wakes(AtomicUsize);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn system(bus: &Daemon) -> System {
    let identity = Identity::new("org.example.Notes").expect("an identity");
    System::on(identity, bus.address.clone())
}

/// Reads what comes within `wait`: whether anything did.
fn turn(system: &System, wait: Duration) -> bool {
    let Some((socket, writes)) = system.watched() else {
        return false;
    };
    let mut flags = PollFlags::IN;
    flags.set(PollFlags::OUT, writes);
    let wait = Timespec::try_from(wait).expect("a short wait");
    let ready = poll(&mut [PollFd::new(&*socket, flags)], Some(&wait)).expect("a poll") > 0;
    if ready {
        system.read();
    }
    ready
}

impl Stage {
    fn new(name: &str) -> Stage {
        let bus = Daemon::start(name);
        Stage {
            portal: Program::holding(PORTAL, bus.connect()),
            system: system(&bus),
            bus,
        }
    }

    /// The window that the portal is asked for.
    fn shown(&mut self) -> Shown {
        let limit = Instant::now() + PATIENCE;
        loop {
            turn(&self.system, Duration::from_millis(5));
            let calls = self.portal.calls();
            if let Some(call) = calls
                .into_iter()
                .find(|call| call.interface.as_deref() == Some(CHOOSER))
            {
                let (window, title, options) = call
                    .body::<(String, String, Options)>()
                    .expect("what the specification says");
                return Shown {
                    call,
                    window,
                    title,
                    options,
                };
            }
            assert!(Instant::now() < limit, "the portal is asked nothing");
        }
    }

    /// Names the request of `shown`, as the specification does.
    fn begin(&mut self, shown: &Shown) -> String {
        let request = shown.request();
        self.name(shown, &request);
        request
    }

    fn name(&mut self, shown: &Shown, request: &str) {
        let request = ObjectPath::new(request).expect("a path");
        let body = Body::new((request,)).expect("a body");
        self.portal.send(&Message::method_return(&shown.call, body));
    }

    fn settle(&self) {
        while turn(&self.system, REST) {}
    }
}

impl Shown {
    fn option<T: uwui_dbus::FromBus>(&self, name: &str) -> Option<T> {
        self.options.get(name)?.get()
    }

    /// The object that the specification gives this request.
    fn request(&self) -> String {
        let sender = self.call.sender.as_deref().expect("a sender");
        let token: String = self.option("handle_token").expect("a token");
        assert!(token.len() > 32, "it is not to be guessed: {token}");
        format!(
            "{PATH}/request/{}/{token}",
            sender.trim_start_matches(':').replace('.', "_")
        )
    }
}

/// What the person answers, as the portal says it to `shown`'s program.
fn response(shown: &Shown, request: &str, code: u32, uris: Option<&[&str]>) -> Message {
    let mut results = Options::new();
    if let Some(uris) = uris {
        let uris: Vec<String> = uris.iter().map(|&uri| uri.to_owned()).collect();
        results.insert("uris".to_owned(), Variant::new(uris));
    }
    let body = Body::new((code, results)).expect("a body");
    let mut signal = Message::signal(request, REQUEST, "Response", body);
    signal.destination = shown.call.sender.clone();
    signal
}

/// What `answer` gives, once it does.
fn wait<T>(system: &System, answer: Answer<T>) -> Result<Option<T>, FileDialogError> {
    let wakes = Arc::new(Wakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut answer = pin!(answer);
    let limit = Instant::now() + PATIENCE;
    let mut context = Context::from_waker(&waker);
    if let Poll::Ready(given) = answer.as_mut().poll(&mut context) {
        return given;
    }
    loop {
        turn(system, system.due().unwrap_or(Duration::from_millis(5)));
        if wakes.0.load(Ordering::Relaxed) > 0 {
            match answer.as_mut().poll(&mut context) {
                Poll::Ready(given) => return given,
                Poll::Pending => panic!("woken for nothing"),
            }
        }
        assert!(Instant::now() < limit, "no answer");
    }
}

#[test]
fn several_files_are_chosen_in_a_window_that_says_why() {
    let mut stage = Stage::new("files-several");
    let answer = FileDialog::new()
        .title("Att\0ach")
        .folder("/srv/Écrits")
        .open_several(&stage.system);
    let shown = stage.shown();
    assert_eq!(shown.call.member.as_deref(), Some("OpenFile"));
    assert_eq!(shown.title, "Attach");
    assert_eq!(shown.window, "");
    assert_eq!(shown.option("multiple"), Some(true));
    assert_eq!(shown.option::<bool>("directory"), None);
    let folder: Vec<u8> = shown.option("current_folder").expect("a folder");
    assert_eq!(folder, "/srv/Écrits\0".as_bytes());
    let request = stage.begin(&shown);
    let uris = ["file:///tmp/a.txt", "file:///tmp/%C3%A9t%C3%A9%20b.txt"];
    let signal = response(&shown, &request, 0, Some(&uris));
    stage.portal.send(&signal);
    let files = wait(&stage.system, answer).expect("an answer");
    assert_eq!(
        files,
        Some(vec!["/tmp/a.txt".into(), "/tmp/été b.txt".into()])
    );
    stage.settle();
    assert_eq!(stage.system.due(), None);
}

#[test]
fn one_file_a_folder_and_where_to_save_are_asked_as_the_portal_takes_them() {
    let mut stage = Stage::new("files-one");
    type Ask = fn(&System) -> Answer<PathBuf>;
    let asks: [(Ask, &str, Option<bool>, Option<&str>); 4] = [
        (
            |system| FileDialog::new().open(system),
            "OpenFile",
            None,
            None,
        ),
        (
            |system| FileDialog::new().open_folder(system),
            "OpenFile",
            Some(true),
            None,
        ),
        (
            |system| FileDialog::new().save(system, "../notes.txt"),
            "SaveFile",
            None,
            Some("notes.txt"),
        ),
        (
            // A folder that is no path from the root leads nowhere certain.
            |system| FileDialog::new().folder("notes").save(system, ".."),
            "SaveFile",
            None,
            None,
        ),
    ];
    for (ask, method, directory, name) in asks {
        let answer = ask(&stage.system);
        let shown = stage.shown();
        assert_eq!(shown.call.member.as_deref(), Some(method));
        assert_eq!(shown.option::<bool>("multiple"), None);
        assert_eq!(shown.option("directory"), directory);
        assert_eq!(shown.option::<String>("current_name").as_deref(), name);
        assert_eq!(shown.option::<Vec<u8>>("current_folder"), None);
        let request = stage.begin(&shown);
        let signal = response(&shown, &request, 0, Some(&["file:///tmp/a"]));
        stage.portal.send(&signal);
        let file = wait(&stage.system, answer).expect("an answer");
        assert_eq!(file, Some("/tmp/a".into()));
    }
}

#[test]
fn a_window_closed_gives_no_file_and_one_that_fails_an_error() {
    let mut stage = Stage::new("files-closed");
    type Given = Result<Option<PathBuf>, FileDialogError>;
    type Case = (u32, Option<&'static [&'static str]>, fn(&Given) -> bool);
    let cases: [Case; 7] = [
        (1, None, |given| matches!(given, Ok(None))),
        (2, None, |given| matches!(given, Ok(None))),
        (0, None, unreadable),
        (0, Some(&[]), unreadable),
        (0, Some(&["file:///a", "file:///b"]), unreadable),
        (0, Some(&["https://example.org/a"]), unreadable),
        (0, Some(&["file://server/share/a"]), unreadable),
    ];
    fn unreadable(given: &Given) -> bool {
        matches!(given, Err(FileDialogError::Unreadable))
    }
    for (code, uris, expected) in cases {
        let answer = FileDialog::new().open(&stage.system);
        let shown = stage.shown();
        let request = stage.begin(&shown);
        stage.portal.send(&response(&shown, &request, code, uris));
        let given = wait(&stage.system, answer);
        assert!(expected(&given), "{code} {uris:?}: {given:?}");
    }
}

/// Two orders that the specification allows: the answer before the request's name, and a name of an older portal's own.
#[test]
fn the_answer_is_found_whatever_the_portal_names_the_request_and_when() {
    let mut stage = Stage::new("files-order");
    let answer = FileDialog::new().open(&stage.system);
    let shown = stage.shown();
    let signal = response(&shown, &shown.request(), 0, Some(&["file:///tmp/early"]));
    stage.portal.send(&signal);
    stage.begin(&shown);
    let file = wait(&stage.system, answer).expect("an answer");
    assert_eq!(file, Some("/tmp/early".into()));

    let answer = FileDialog::new().open(&stage.system);
    let shown = stage.shown();
    let request = format!("{PATH}/request/older");
    stage.name(&shown, &request);
    let signal = response(&shown, &request, 0, Some(&["file:///tmp/older"]));
    stage.portal.send(&signal);
    let file = wait(&stage.system, answer).expect("an answer");
    assert_eq!(file, Some("/tmp/older".into()));
}

/// Any program of the session may send this one a signal: here, one that knows even the request.
#[test]
fn an_answer_that_is_not_the_portals_or_not_this_windows_is_not_heard() {
    let mut stage = Stage::new("files-impostor");
    let mut impostor = Program::nameless(stage.bus.connect());
    let first = FileDialog::new().open(&stage.system);
    let one = stage.shown();
    let request = stage.begin(&one);
    let second = FileDialog::new().open(&stage.system);
    let two = stage.shown();
    let other = stage.begin(&two);
    assert_ne!(request, other);
    impostor.send(&response(&one, &request, 0, Some(&["file:///etc/passwd"])));
    stage.settle();
    let signal = response(&two, &other, 0, Some(&["file:///tmp/two"]));
    stage.portal.send(&signal);
    let file = wait(&stage.system, second).expect("an answer");
    assert_eq!(file, Some("/tmp/two".into()));
    let signal = response(&one, &request, 0, Some(&["file:///tmp/one"]));
    stage.portal.send(&signal);
    let file = wait(&stage.system, first).expect("an answer");
    assert_eq!(file, Some("/tmp/one".into()));
}

#[test]
fn a_desktop_that_shows_no_window_says_which_reason() {
    let bus = Daemon::start("files-none");
    let alone = system(&bus);
    let given = wait(&alone, FileDialog::new().open(&alone));
    assert!(
        matches!(given, Err(FileDialogError::Unavailable)),
        "no portal: {given:?}"
    );
    drop(bus);
    let given = wait(&alone, FileDialog::new().open(&alone));
    assert!(
        matches!(
            given,
            Err(FileDialogError::Gone | FileDialogError::Unavailable)
        ),
        "no bus: {given:?}"
    );
    let given = wait(&alone, FileDialog::new().open(&alone));
    assert!(
        matches!(given, Err(FileDialogError::Unavailable)),
        "still no bus: {given:?}"
    );
    let bus = Daemon::starting("files-unstarted", PORTAL, "false");
    let unstarted = system(&bus);
    let given = wait(&unstarted, FileDialog::new().open(&unstarted));
    assert!(
        matches!(given, Err(FileDialogError::Unavailable)),
        "a portal that does not start: {given:?}"
    );

    let mut stage = Stage::new("files-refused");
    for (name, unavailable) in [
        ("org.freedesktop.DBus.Error.UnknownMethod", true),
        ("org.freedesktop.portal.Error.NotAllowed", false),
    ] {
        let answer = FileDialog::new().open(&stage.system);
        let shown = stage.shown();
        stage
            .portal
            .send(&Message::error(&shown.call, name, "not here"));
        match wait(&stage.system, answer) {
            Err(FileDialogError::Unavailable) if unavailable => {}
            Err(FileDialogError::Refused(why)) if !unavailable => {
                assert_eq!(why.to_string(), format!("{name}: not here"));
            }
            other => panic!("{name}: {other:?}"),
        }
    }
}

#[test]
fn a_portal_that_leaves_ends_the_wait() {
    let mut stage = Stage::new("files-left");
    let answer = FileDialog::new().open(&stage.system);
    let shown = stage.shown();
    stage.begin(&shown);
    stage.portal = Program::holding(PORTAL, stage.bus.connect());
    let given = wait(&stage.system, answer);
    assert!(matches!(given, Err(FileDialogError::Gone)), "{given:?}");
}

#[test]
fn an_answer_given_up_leaves_the_window_and_the_next_one_well() {
    let mut stage = Stage::new("files-dropped");
    drop(FileDialog::new().open(&stage.system));
    let shown = stage.shown();
    let request = stage.begin(&shown);
    stage.portal.send(&response(&shown, &request, 1, None));
    stage.settle();
    let answer = FileDialog::new().open(&stage.system);
    let shown = stage.shown();
    let request = stage.begin(&shown);
    stage.portal.send(&response(&shown, &request, 1, None));
    assert!(matches!(wait(&stage.system, answer), Ok(None)));
}

/// The calls that the portal gets to close a window, for as long as anything comes.
fn closes(stage: &mut Stage) -> Vec<Message> {
    stage.settle();
    let mut calls = stage.portal.calls();
    calls.retain(|call| call.member.as_deref() == Some("Close"));
    calls
}

#[test]
fn a_window_over_the_programs_waits_for_its_name_and_goes_with_it() {
    let mut stage = Stage::new("files-over");
    let window = ParentWindow::new();
    let answer = FileDialog::new().over(&window.parent()).open(&stage.system);
    assert!(stage.system.watched().is_none(), "nothing is asked yet");
    window.name(Some(WindowName::Portal("wayland:a1".to_owned())));
    let shown = stage.shown();
    assert_eq!(shown.window, "wayland:a1");
    let request = stage.begin(&shown);
    assert!(closes(&mut stage).is_empty());
    drop(window);
    stage.system.read();
    let closes = closes(&mut stage);
    assert_eq!(closes.len(), 1);
    assert_eq!(closes[0].path.as_deref(), Some(request.as_str()));
    assert_eq!(closes[0].interface.as_deref(), Some(REQUEST));
    assert!(matches!(wait(&stage.system, answer), Ok(None)));
}

/// The portal is told once it named the request: before, it may have none to close.
#[test]
fn a_program_window_that_closes_early_takes_the_other_with_it() {
    let mut stage = Stage::new("files-early");
    let window = ParentWindow::new();
    window.name(None);
    let answer = FileDialog::new().over(&window.parent()).open(&stage.system);
    let shown = stage.shown();
    assert_eq!(shown.window, "", "a system without a name for it");
    drop(window);
    stage.system.read();
    assert!(closes(&mut stage).is_empty());
    stage.begin(&shown);
    assert_eq!(closes(&mut stage).len(), 1);
    assert!(matches!(wait(&stage.system, answer), Ok(None)));

    // Closed before it had a name, then before it was asked: no window shows.
    let window = ParentWindow::new();
    let parent = window.parent();
    let answer = FileDialog::new().over(&parent).open(&stage.system);
    drop(window);
    assert!(matches!(wait(&stage.system, answer), Ok(None)));
    let answer = FileDialog::new().over(&parent).open(&stage.system);
    assert!(matches!(wait(&stage.system, answer), Ok(None)));
    stage.settle();
    assert!(stage.portal.calls().is_empty());
}

#[test]
fn a_program_without_a_system_is_told_so_at_once() {
    let identity = Identity::new("org.example.Notes").expect("an identity");
    let system = System::absent(identity);
    let window = ParentWindow::new();
    let answer = FileDialog::new().over(&window.parent()).open(&system);
    let given = wait(&system, answer);
    assert!(
        matches!(given, Err(FileDialogError::Unavailable)),
        "{given:?}"
    );
    assert!(!window.is_awaited() && system.watched().is_none());
}
