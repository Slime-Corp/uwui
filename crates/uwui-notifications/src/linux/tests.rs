//! The server of notifications of a desktop that the tests play, on a bus of their own.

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
use std::task::Wake;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use uwui_system::Answer;

use super::*;
use crate::{Image, Notification, Notifications};
use desktop::Bus as Daemon;
use program::Program;

/// Far above what the bus and the crate take: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long nothing must happen for the bus to be said at rest.
const REST: Duration = Duration::from_millis(150);

/// Why the calls go to the server's own name.
const NEXT: &str = "one that took its place would get what is not for it";

const ABLE: [&str; 3] = ["actions", "body", "body-markup"];

type Hints = HashMap<String, Variant>;

/// A server that a test plays, and the program that asks it.
struct Stage {
    server: Program,
    /// The calls that it got and that the test did not take yet.
    calls: VecDeque<Message>,
    system: System,
    notifications: Notifications,
    bus: Daemon,
}

/// A notification that the server was asked to show.
#[derive(Debug)]
struct Notified {
    call: Message,
    program: String,
    replaces: u32,
    title: String,
    text: String,
    actions: Vec<String>,
    hints: Hints,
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

/// A turn of the program's loop, as uwui's host makes it, within `wait`: whether anything came.
fn turn(system: &System, wait: Duration) -> bool {
    system.speak();
    let wait = system.due().map_or(wait, |due| due.min(wait));
    let wait = Timespec::try_from(wait).expect("a short wait");
    let ready = match system.watched() {
        Some((socket, writes)) => {
            let mut flags = PollFlags::IN;
            flags.set(PollFlags::OUT, writes);
            poll(&mut [PollFd::new(&*socket, flags)], Some(&wait)).expect("a poll") > 0
        }
        None => false,
    };
    if ready || system.due() == Some(Duration::ZERO) {
        system.read();
    }
    ready
}

fn note(title: &str) -> Notification {
    Notification::new(title)
}

impl Stage {
    fn new(name: &str) -> Stage {
        // Tests that run at once may give one name.
        static STAGES: AtomicUsize = AtomicUsize::new(0);
        let stage = STAGES.fetch_add(1, Ordering::Relaxed);
        let bus = Daemon::start(&format!("{name}-{stage}"));
        let system = system(&bus);
        Stage {
            server: Program::holding(SERVER, bus.connect()),
            calls: VecDeque::new(),
            notifications: Notifications::new(&system, "Notes"),
            system,
            bus,
        }
    }

    /// One whose server was told of a first notification, and shows it as number 7 under `name`.
    fn showing(name: &str, notification: Notification) -> Stage {
        let mut stage = Stage::new(&format!("notify-{name}"));
        let answer = stage.notifications.show(name, notification);
        stage.can(&ABLE);
        let notified = stage.notified();
        stage.number(&notified, 7);
        assert!(stage.wait(answer).is_ok());
        stage
    }

    /// The next call that the server gets.
    fn call(&mut self) -> Message {
        let limit = Instant::now() + PATIENCE;
        loop {
            turn(&self.system, Duration::from_millis(5));
            self.calls.extend(self.server.calls());
            if let Some(call) = self.calls.pop_front() {
                return call;
            }
            assert!(Instant::now() < limit, "the server is asked nothing");
        }
    }

    /// Answers what it can do, which it is asked first.
    fn can(&mut self, abilities: &[&str]) {
        let call = self.call();
        assert_eq!(call.member.as_deref(), Some("GetCapabilities"));
        let abilities: Vec<String> = abilities.iter().map(|&each| each.to_owned()).collect();
        let body = Body::new((abilities,)).expect("a body");
        self.server.send(&Message::method_return(&call, body));
    }

    fn notified(&mut self) -> Notified {
        let call = self.call();
        assert_eq!(call.member.as_deref(), Some("Notify"));
        assert_ne!(call.destination.as_deref(), Some(SERVER), "{NEXT}");
        let (program, replaces, icon, title, text, actions, hints, time) = call
            .body::<(String, u32, String, String, String, Vec<String>, Hints, i32)>()
            .expect("what the specification says");
        assert_eq!((&*icon, time), ("", -1));
        Notified {
            call,
            program,
            replaces,
            title,
            text,
            actions,
            hints,
        }
    }

    /// Answers `notified` by the number `number`.
    fn number(&mut self, notified: &Notified, number: u32) {
        let body = Body::new((number,)).expect("a body");
        self.server
            .send(&Message::method_return(&notified.call, body));
    }

    /// The number of the notification that the server is asked to close.
    fn closed(&mut self) -> u32 {
        let call = self.call();
        assert_eq!(call.member.as_deref(), Some("CloseNotification"));
        assert_ne!(call.destination.as_deref(), Some(SERVER), "{NEXT}");
        assert!(!call.expects_reply());
        call.body::<(u32,)>().expect("a number").0
    }

    fn signal(&mut self, member: &str, body: Body) {
        let signal = Message::signal(PATH, SERVER, member, body);
        self.server.send(&signal);
    }

    /// The person presses `key` on `number`.
    fn press(&mut self, number: u32, key: &str) {
        let body = Body::new((number, key)).expect("a body");
        self.signal("ActionInvoked", body);
    }

    fn end(&mut self, number: u32) {
        let body = Body::new((number, 2_u32)).expect("a body");
        self.signal("NotificationClosed", body);
    }

    /// A turn that waits for nothing.
    fn settle_now(&self) {
        turn(&self.system, Duration::ZERO);
    }

    fn settle(&self) {
        while turn(&self.system, REST) {}
    }

    /// Whether the server hears nothing more.
    fn is_quiet(&mut self) -> bool {
        self.settle();
        self.calls.extend(self.server.calls());
        self.calls.is_empty()
    }

    /// The press that the server told of.
    fn press_told(&self) -> Press {
        let limit = Instant::now() + PATIENCE;
        loop {
            if let Some(press) = self.press_now() {
                return press;
            }
            assert!(Instant::now() < limit, "no press");
            turn(&self.system, Duration::from_millis(5));
        }
    }

    /// The press that came, if any, once nothing more does.
    fn pressed(&self) -> Option<Press> {
        self.settle();
        self.press_now()
    }

    fn press_now(&self) -> Option<Press> {
        let mut context = Context::from_waker(Waker::noop());
        match pin!(self.notifications.pressed()).poll(&mut context) {
            Poll::Ready(press) => Some(press),
            Poll::Pending => None,
        }
    }

    /// What `answer` gives, once it does.
    fn wait(&self, answer: Answer<Shown>) -> Shown {
        wait(&self.system, answer)
    }
}

fn wait(system: &System, answer: Answer<Shown>) -> Shown {
    let wakes = Arc::new(Wakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut context = Context::from_waker(&waker);
    let mut answer = pin!(answer);
    let limit = Instant::now() + PATIENCE;
    if let Poll::Ready(given) = answer.as_mut().poll(&mut context) {
        return given;
    }
    loop {
        turn(system, Duration::from_millis(5));
        if wakes.0.load(Ordering::Relaxed) > 0 {
            match answer.as_mut().poll(&mut context) {
                Poll::Ready(given) => return given,
                Poll::Pending => panic!("woken for nothing"),
            }
        }
        assert!(Instant::now() < limit, "no answer");
    }
}

fn is_press(press: &Press, name: &str, button: Option<&str>) -> bool {
    press.notification() == name && press.button() == button
}

#[test]
fn a_notification_says_what_the_program_gave_it() {
    let mut stage = Stage::new("notify-says");
    let image = Image::new(1, 2, [1, 2, 3, 4, 5, 6, 7, 8]).expect("an image");
    let answer = stage.notifications.show(
        "list",
        note("Delete <the list>?")
            .text("Milk & <b>bread</b>")
            .image(image)
            .button("keep", "Keep")
            .button("delete", "Delete…"),
    );
    stage.can(&ABLE);
    let notified = stage.notified();
    assert_eq!(notified.program, "Notes");
    assert_eq!(notified.replaces, 0);
    assert_eq!(notified.title, "Delete <the list>?");
    assert_eq!(notified.text, "Milk &amp; &lt;b&gt;bread&lt;/b&gt;");
    assert_eq!(
        notified.actions,
        ["default", "", "0", "Keep", "1", "Delete…"]
    );
    let hint = |name: &str| notified.hints.get(name);
    let entry: Option<String> = hint("desktop-entry").and_then(Variant::get);
    assert_eq!(entry.as_deref(), Some("org.example.Notes"));
    let image =
        hint("image-data").and_then(Variant::get::<(i32, i32, i32, bool, i32, i32, Vec<u8>)>);
    let pixels = vec![1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(image, Some((1, 2, 4, true, 8, 4, pixels)));
    stage.number(&notified, 7);
    assert!(stage.wait(answer).is_ok());

    // What the server can do is asked once.
    let answer = stage.notifications.show("other", note("Other"));
    let notified = stage.notified();
    assert_eq!((notified.replaces, &*notified.title), (0, "Other"));
    stage.number(&notified, 8);
    assert!(stage.wait(answer).is_ok());
}

#[test]
fn a_server_that_reads_no_markup_and_shows_no_button_gets_neither() {
    let mut stage = Stage::new("notify-plain");
    let _answer = stage
        .notifications
        .show("a", note("A").text("Milk & <b>").button("b", "B"));
    stage.can(&["body"]);
    let notified = stage.notified();
    assert_eq!(notified.text, "Milk & <b>");
    assert!(notified.actions.is_empty());
}

#[test]
fn a_press_names_its_notification_and_its_button_and_bears_its_token() {
    let mut stage = Stage::showing("press", note("A").button("keep", "Keep").button("go", "Go"));
    let token = Body::new((7_u32, "a-token")).expect("a body");
    stage.signal("ActivationToken", token);
    stage.press(7, "1");
    let press = stage.press_told();
    assert_eq!(press.notification(), "press");
    assert_eq!(press.button(), Some("go"));
    assert_eq!(press.token().text(), Some("a-token"));
    assert_eq!(stage.closed(), 7);

    // Pressed, it is over: a second press, of a double click or of a program that repeats it, says nothing.
    stage.press(7, "0");
    assert_eq!(stage.pressed(), None);
    // Its name is free for another.
    let answer = stage.notifications.show("press", note("B"));
    let notified = stage.notified();
    assert_eq!(notified.replaces, 0);
    stage.number(&notified, 8);
    assert!(stage.wait(answer).is_ok());
    stage.press(8, "default");
    let press = stage.press_told();
    assert!(is_press(&press, "press", None), "{press:?}");
    assert_eq!(press.token().text(), None);
}

#[test]
fn a_press_wakes_who_awaits_it_once() {
    let mut stage = Stage::showing("wake", note("A"));
    let wakes = Arc::new(Wakes::default());
    let waker = Waker::from(Arc::clone(&wakes));
    let mut context = Context::from_waker(&waker);
    {
        let mut pressed = pin!(stage.notifications.pressed());
        assert!(pressed.as_mut().poll(&mut context).is_pending());
    }
    stage.press(7, "default");
    stage.settle();
    assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
}

#[test]
fn what_nobody_could_press_is_left_out() {
    let mut stage = Stage::showing("false", note("A").button("b", "B"));
    // Keys that it does not have, another program's number, words that do not read.
    for key in ["1", "-1", "", "b", "00000000000000000000001"] {
        stage.press(7, key);
    }
    stage.press(8, "0");
    stage.signal("ActionInvoked", Body::new(("7", 0_u32)).expect("a body"));
    stage.signal("ActionInvoked", Body::empty());
    // Another program that passes itself off as the server.
    let mut other = Program::nameless(stage.bus.connect());
    let body = Body::new((7_u32, "0")).expect("a body");
    let mut forged = Message::signal(PATH, SERVER, "ActionInvoked", body);
    // To the program alone, which its own name would reach.
    let unique = {
        let answer = stage
            .notifications
            .show("false", note("A").button("b", "B"));
        let notified = stage.notified();
        assert_eq!(notified.replaces, 7);
        stage.number(&notified, 7);
        assert!(stage.wait(answer).is_ok());
        notified.call.sender.clone()
    };
    other.send(&forged);
    forged.destination = unique;
    other.send(&forged);
    assert_eq!(stage.pressed(), None);
    // The one that shows is still there.
    stage.press(7, "0");
    assert!(is_press(&stage.press_told(), "false", Some("b")));
}

#[test]
fn one_replaced_keeps_its_place_and_no_press_of_the_former_counts() {
    let mut stage = Stage::showing("replaced", note("Run ls?").button("yes", "Yes"));
    // Pressed, then replaced before the program heard it.
    stage.press(7, "0");
    stage.settle();
    assert_eq!(stage.closed(), 7);
    let first = stage
        .notifications
        .show("replaced", note("Run rm?").button("yes", "Yes"));
    assert_eq!(stage.pressed(), None);
    let notified = stage.notified();
    assert_eq!(notified.replaces, 0);
    stage.number(&notified, 8);
    assert!(stage.wait(first).is_ok());

    // Pressed while the server is asked to replace it.
    let second = stage
        .notifications
        .show("replaced", note("Run mv?").button("yes", "Yes"));
    let notified = stage.notified();
    assert_eq!((notified.replaces, &*notified.title), (8, "Run mv?"));
    stage.press(8, "0");
    // Two more meanwhile: the last alone goes on.
    let third = stage.notifications.show("replaced", note("Run cp?"));
    let last = stage.notifications.show("replaced", note("Run cat?"));
    stage.settle();
    stage.number(&notified, 8);
    assert!(stage.wait(second).is_ok());
    assert!(stage.wait(third).is_ok());
    let notified = stage.notified();
    assert_eq!((notified.replaces, &*notified.title), (8, "Run cat?"));
    // A server may give another number to what it closed meanwhile.
    stage.end(8);
    stage.number(&notified, 9);
    assert!(stage.wait(last).is_ok());
    assert_eq!(stage.pressed(), None);
    stage.press(8, "default");
    assert_eq!(stage.pressed(), None);
    stage.press(9, "default");
    assert!(is_press(&stage.press_told(), "replaced", None));
}

#[test]
fn a_token_given_for_the_former_does_not_serve_the_one_that_replaced_it() {
    let mut stage = Stage::showing("token", note("A"));
    let token = Body::new((7_u32, "of-the-former")).expect("a body");
    stage.signal("ActivationToken", token);
    stage.settle();
    let answer = stage.notifications.show("token", note("B"));
    let notified = stage.notified();
    stage.number(&notified, 7);
    assert!(stage.wait(answer).is_ok());
    stage.press(7, "default");
    assert_eq!(stage.press_told().token().text(), None);
}

#[test]
fn a_refused_replacement_leaves_nothing_of_the_former() {
    let mut stage = Stage::showing("refused", note("A"));
    let answer = stage.notifications.show("refused", note("B"));
    let notified = stage.notified();
    let refusal = Message::error(&notified.call, "org.example.Error.Full", "no room");
    stage.server.send(&refusal);
    let refused = stage.wait(answer);
    assert!(
        matches!(refused, Err(NotificationError::Refused(_))),
        "{refused:?}"
    );
    // Its press would answer what the program asks no more.
    assert_eq!(stage.closed(), 7);
    stage.press(7, "default");
    assert_eq!(stage.pressed(), None);
}

#[test]
fn a_press_that_comes_as_the_program_asks_something_else_is_left_out() {
    let mut stage = Stage::showing("late", note("Run ls?").button("yes", "Yes"));
    let _answer = stage
        .notifications
        .show("late", note("Run rm?").button("yes", "Yes"));
    stage.press(7, "0");
    // A window that closes has the tie read before the turn ends.
    let limit = Instant::now() + Duration::from_millis(300);
    while Instant::now() < limit {
        stage.system.read();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(stage.notified().replaces, 7);
    assert_eq!(stage.pressed(), None);
}

#[test]
fn one_withdrawn_goes_whenever_it_is() {
    let mut stage = Stage::showing("withdrawn", note("A"));
    stage.notifications.withdraw("another");
    assert!(stage.is_quiet());
    stage.notifications.withdraw("withdrawn");
    assert_eq!(stage.closed(), 7);
    stage.press(7, "default");
    assert_eq!(stage.pressed(), None);
    stage.notifications.withdraw("withdrawn");
    assert!(stage.is_quiet());

    // While the server is asked to show it: once it says what it calls it.
    let answer = stage.notifications.show("withdrawn", note("B"));
    let notified = stage.notified();
    stage.notifications.withdraw("withdrawn");
    assert!(stage.is_quiet());
    stage.number(&notified, 8);
    assert!(stage.wait(answer).is_ok());
    assert_eq!(stage.closed(), 8);

    // Pressed, before the program heard it.
    let answer = stage.notifications.show("withdrawn", note("C"));
    let notified = stage.notified();
    stage.number(&notified, 9);
    assert!(stage.wait(answer).is_ok());
    stage.press(9, "default");
    stage.settle();
    stage.notifications.withdraw("withdrawn");
    assert_eq!(stage.pressed(), None);
}

#[test]
fn what_shows_is_withdrawn_as_the_program_ends() {
    let mut stage = Stage::showing("ends", note("A"));
    let _answer = stage.notifications.show("under way", note("B"));
    let notified = stage.notified();
    let another = Notifications::new(&stage.system, "");
    let other = another.clone();
    stage.notifications = another;
    // As uwui's host does once the application is dropped.
    stage.system.read();
    assert_eq!(stage.closed(), 7);
    assert!(stage.is_quiet());
    assert_eq!(stage.system.due(), None, "it turns without rest");
    stage.number(&notified, 8);
    assert_eq!(stage.closed(), 8);
    drop(other);
    assert!(stage.is_quiet());
    assert_eq!(stage.system.due(), None);
}

#[test]
fn what_other_programs_show_wakes_nothing_once_none_of_the_programs_does() {
    let mut stage = Stage::showing("rest", note("A"));
    assert_eq!(stage.system.due(), None);
    // While one shows, the server tells it of each: read, and left.
    stage.end(3);
    assert!(turn(&stage.system, PATIENCE));
    assert!(!turn(&stage.system, REST));
    // The person closed it.
    stage.end(7);
    stage.settle();
    for number in 1..50 {
        stage.press(number, "default");
        stage.end(number);
    }
    assert!(!turn(&stage.system, REST), "it is woken");
    // Another is heard again.
    let answer = stage.notifications.show("rest", note("B"));
    let notified = stage.notified();
    assert_eq!(notified.replaces, 0);
    stage.number(&notified, 8);
    assert!(stage.wait(answer).is_ok());
    stage.press(8, "default");
    assert!(is_press(&stage.press_told(), "rest", None));
}

#[test]
fn the_oldest_gives_way_to_what_a_person_would_not_read() {
    let mut stage = Stage::showing("0", note("0"));
    for each in 1..=u32::try_from(MOST).expect("a few") {
        let answer = stage.notifications.show(each.to_string(), note("more"));
        if each == u32::try_from(MOST).expect("a few") {
            assert_eq!(stage.closed(), 7);
        }
        let notified = stage.notified();
        stage.number(&notified, 7 + each);
        assert!(stage.wait(answer).is_ok());
    }
    assert!(stage.is_quiet());
}

#[test]
fn a_desktop_without_notifications_says_so() {
    let bus = Daemon::start("notify-none");
    let system = system(&bus);
    let notifications = Notifications::new(&system, "Notes");
    for _ in 0..2 {
        let answer = notifications.show("a", note("A"));
        let given = wait(&system, answer);
        assert!(
            matches!(given, Err(NotificationError::Unavailable)),
            "{given:?}"
        );
    }
    // One that comes later is asked.
    let mut stage = Stage {
        server: Program::holding(SERVER, bus.connect()),
        calls: VecDeque::new(),
        system,
        notifications,
        bus,
    };
    stage.settle();
    let _answer = stage.notifications.show("a", note("A"));
    stage.can(&ABLE);
    assert_eq!(stage.notified().replaces, 0);
}

#[test]
fn a_program_without_a_system_nor_a_bus_is_told_at_once() {
    let identity = Identity::new("org.example.Notes").expect("an identity");
    let nowhere = uwui_dbus::Address::unix("/nowhere/bus");
    for system in [
        System::absent(identity.clone()),
        System::on(identity, nowhere),
    ] {
        let notifications = Notifications::new(&system, "Notes");
        for _ in 0..2 {
            let answer = notifications.show("a", note("A"));
            notifications.withdraw("a");
            let mut context = Context::from_waker(Waker::noop());
            let given = pin!(answer).poll(&mut context);
            assert!(
                matches!(given, Poll::Ready(Err(NotificationError::Unavailable))),
                "{given:?}"
            );
            assert_eq!(system.due(), None);
        }
    }
}

#[test]
fn an_answer_that_comes_as_the_bus_goes_is_given() {
    let mut stage = Stage::showing("last", note("A"));
    let answer = stage.notifications.show("last", note("B"));
    let notified = stage.notified();
    stage.settle();
    stage.number(&notified, 7);
    // Come, and not read before the bus ends.
    let (socket, _) = stage.system.watched().expect("the bus's socket");
    let limit = Timespec::try_from(PATIENCE).expect("a wait");
    let came = poll(&mut [PollFd::new(&*socket, PollFlags::IN)], Some(&limit)).expect("a poll");
    assert_eq!(came, 1, "the server's answer does not come");
    stage.bus.stop();
    assert!(stage.wait(answer).is_ok());
}

#[test]
fn two_of_a_program_s_listen_each_for_its_own() {
    let mut stage = Stage::showing("first", note("A"));
    let first = std::mem::replace(
        &mut stage.notifications,
        Notifications::new(&stage.system, "Notes"),
    );
    let answer = stage.notifications.show("second", note("B"));
    stage.can(&ABLE);
    let notified = stage.notified();
    stage.number(&notified, 8);
    assert!(stage.wait(answer).is_ok());
    drop(first);
    assert_eq!(stage.closed(), 7);
    stage.settle();
    stage.press(8, "default");
    assert!(is_press(&stage.press_told(), "second", None));
}

#[test]
fn a_server_that_answers_no_more_is_not_asked_without_end() {
    let stage = Stage::showing("0", note("0"));
    let mut answers = Vec::new();
    for each in 1..=2 * MOST {
        answers.push(stage.notifications.show(each.to_string(), note("more")));
        stage.settle_now();
    }
    let answer = stage.notifications.show("one too many", note("more"));
    let given = stage.wait(answer);
    assert!(
        matches!(given, Err(NotificationError::Refused(_))),
        "{given:?}"
    );
}

#[test]
fn a_server_that_does_not_replace_is_asked_to_close_the_former() {
    let mut stage = Stage::showing("former", note("A"));
    let answer = stage.notifications.show("former", note("B"));
    let notified = stage.notified();
    // Its token comes once the program has replaced it: it is not the next one's.
    let token = Body::new((7_u32, "of-the-former")).expect("a body");
    stage.signal("ActivationToken", token);
    stage.number(&notified, 8);
    assert!(stage.wait(answer).is_ok());
    assert_eq!(stage.closed(), 7);
    stage.press(8, "default");
    assert_eq!(stage.press_told().token().text(), None);
}

#[test]
fn of_the_presses_that_nobody_takes_the_last_wait() {
    let mut stage = Stage::showing("0", note("0"));
    stage.press(7, "default");
    stage.settle();
    assert_eq!(stage.closed(), 7);
    for each in 1..=u32::try_from(MOST).expect("a few") {
        let answer = stage.notifications.show(each.to_string(), note("more"));
        let notified = stage.notified();
        stage.number(&notified, 7 + each);
        assert!(stage.wait(answer).is_ok());
        stage.press(7 + each, "default");
        stage.settle();
        assert_eq!(stage.closed(), 7 + each);
    }
    assert!(is_press(&stage.press_told(), "1", None));
}

#[test]
fn a_server_that_leaves_takes_with_it_what_it_showed() {
    let mut stage = Stage::showing("left", note("A"));
    let under_way = stage.notifications.show("under way", note("B"));
    let _notified = stage.notified();
    // Another takes its place, and numbers its own afresh.
    let mut second = Program::holding(SERVER, stage.bus.connect());
    let given = stage.wait(under_way);
    assert!(matches!(given, Err(NotificationError::Gone)), "{given:?}");
    let body = Body::new((7_u32, "default")).expect("a body");
    second.send(&Message::signal(PATH, SERVER, "ActionInvoked", body));
    assert_eq!(stage.pressed(), None);
    stage.server = second;
    let answer = stage.notifications.show("left", note("A"));
    stage.can(&ABLE);
    let notified = stage.notified();
    assert_eq!(notified.replaces, 0);
    stage.number(&notified, 1);
    assert!(stage.wait(answer).is_ok());

    // The bus goes with what is under way there.
    let answer = stage.notifications.show("under way", note("B"));
    let _notified = stage.notified();
    stage.bus.stop();
    let given = stage.wait(answer);
    assert!(matches!(given, Err(NotificationError::Gone)), "{given:?}");
}

#[test]
fn a_server_that_answers_badly_is_told_apart() {
    let mut stage = Stage::new("notify-badly");
    let answer = stage.notifications.show("a", note("A"));
    let call = stage.call();
    let body = Body::new((7_u32,)).expect("a body");
    stage.server.send(&Message::method_return(&call, body));
    let given = stage.wait(answer);
    assert!(
        matches!(given, Err(NotificationError::Unreadable)),
        "{given:?}"
    );

    let answer = stage.notifications.show("a", note("A"));
    stage.can(&ABLE);
    let notified = stage.notified();
    stage.number(&notified, 0);
    let given = stage.wait(answer);
    assert!(
        matches!(given, Err(NotificationError::Unreadable)),
        "{given:?}"
    );

    let answer = stage.notifications.show("a", note("A"));
    let notified = stage.notified();
    let refused = Message::error(&notified.call, "org.example.Full", "too many");
    stage.server.send(&refused);
    let given = stage.wait(answer);
    assert!(
        matches!(&given, Err(NotificationError::Refused(why)) if why.to_string().contains("too many")),
        "{given:?}"
    );
    assert!(stage.is_quiet());

    // One number for two: the press is of the last that it was given.
    for name in ["a", "b"] {
        let answer = stage.notifications.show(name, note(name));
        let notified = stage.notified();
        stage.number(&notified, 5);
        assert!(stage.wait(answer).is_ok());
    }
    stage.press(5, "default");
    assert!(is_press(&stage.press_told(), "b", None));
}
