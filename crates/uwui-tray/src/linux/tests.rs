//! The bars of a desktop that the tests play, on a bus of their own.

#[path = "../../../uwui-system-preferences/src/linux/tests/desktop.rs"]
#[allow(
    dead_code,
    reason = "shared with the tests of the system's preferences, which use all of it"
)]
mod desktop;
#[path = "../../../uwui-system/src/linux/tests/program.rs"]
#[allow(
    dead_code,
    reason = "shared with the tests of the crates beside this one"
)]
mod program;

use std::collections::VecDeque;
use std::pin::pin;
use std::task::Waker;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use uwui_system::{Identity, LeadsBack};

use super::*;
use crate::{Entry, Tray};
use desktop::Bus as Daemon;
use program::Program;

/// Far above what the bus and the crate take: a test that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long nothing must happen for the bus to be said at rest.
const REST: Duration = Duration::from_millis(150);

type Properties = HashMap<String, Variant>;
type Line = (i32, Properties, Vec<Variant>);

/// A bar that a test plays, which keeps the list of the icons too where it holds the name for it.
struct Bar {
    program: Program,
    /// The calls that it got and that the test did not take yet.
    calls: VecDeque<Message>,
    heard: Vec<Message>,
}

/// The program, and its desktop's bar.
struct Stage {
    bar: Bar,
    system: System,
    tray: Tray,
    bus: Daemon,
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

fn settle(system: &System) {
    while turn(system, REST) {}
}

fn until(system: &System, what: &str, mut done: impl FnMut() -> bool) {
    let limit = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < limit, "never {what}");
        turn(system, Duration::from_millis(5));
    }
}

fn image(side: u32) -> Image {
    let pixels = [1, 2, 3, 4].repeat((side * side) as usize);
    Image::new(side, side, pixels).expect("an image")
}

fn icon() -> Icon {
    Icon::new(image(1))
        .entry(Entry::new("open", "Open"))
        .separator()
        .entry(Entry::new("quit", "Quit"))
}

impl Bar {
    fn watching(bus: &Daemon) -> Bar {
        Bar::of(Program::holding(WATCHER, bus.connect()))
    }

    /// One that reads a list that another keeps.
    fn apart(bus: &Daemon) -> Bar {
        Bar::of(Program::nameless(bus.connect()))
    }

    fn of(program: Program) -> Bar {
        Bar {
            program,
            calls: VecDeque::new(),
            heard: Vec::new(),
        }
    }

    fn read(&mut self) {
        let came = self.program.connection.read().expect("a read");
        self.program.connection.flush().expect("a write");
        for message in came {
            if message.kind == Kind::MethodCall {
                self.calls.push_back(message);
            } else {
                self.heard.push(message);
            }
        }
    }

    /// The name of the icon that the program has it know, answered where it `takes` it.
    fn registers(&mut self, system: &System, takes: bool) -> String {
        until(system, "told of an icon", || {
            self.read();
            !self.calls.is_empty()
        });
        let call = self.calls.pop_front().expect("a call");
        assert_eq!(call.member.as_deref(), Some("RegisterStatusNotifierItem"));
        assert_ne!(
            call.destination.as_deref(),
            Some(WATCHER),
            "one that took its place would be told for it"
        );
        let (name,) = call.body::<(String,)>().expect("a name");
        let answer = if takes {
            Message::method_return(&call, Body::empty())
        } else {
            Message::error(&call, "org.example.Full", "too many")
        };
        self.program.send(&answer);
        name
    }

    fn call(
        &mut self,
        system: &System,
        to: &str,
        path: &str,
        interface: &str,
        member: &str,
        body: Body,
    ) -> Message {
        let call = Message::method_call(to, path, interface, member, body);
        let serial = self.program.connection.send(&call).expect("sent");
        self.program.connection.flush().expect("a write");
        let mut answer = None;
        until(system, "answered", || {
            self.read();
            let place = self
                .heard
                .iter()
                .position(|each| each.reply_serial == Some(serial));
            answer = place.map(|place| self.heard.remove(place));
            answer.is_some()
        });
        answer.expect("an answer")
    }

    fn properties(&mut self, system: &System, to: &str) -> Properties {
        let body = Body::new((ITEM,)).expect("a body");
        let answer = self.call(system, to, PATH, PROPERTIES, "GetAll", body);
        answer.body::<(Properties,)>().expect("its properties").0
    }

    fn menu(&mut self, system: &System, to: &str, member: &str, body: Body) -> Message {
        self.call(system, to, menu::PATH, menu::MENU, member, body)
    }

    /// The menu's number, and its lines.
    fn layout(&mut self, system: &System, to: &str) -> (u32, Vec<Line>) {
        let body = Body::new((0_i32, -1_i32, Vec::<String>::new())).expect("a body");
        let answer = self.menu(system, to, "GetLayout", body);
        let (revision, (root, said, lines)) = answer.body::<(u32, Line)>().expect("a menu");
        assert_eq!(root, 0);
        let display: Option<String> = said.get("children-display").and_then(Variant::get);
        assert_eq!(display.as_deref(), Some("submenu"));
        let lines = lines
            .into_iter()
            .map(|line| line.into_inner::<Line>().expect("a line"));
        (revision, lines.collect())
    }

    /// Tells the program that `event` happened to the line `number`.
    fn event(&mut self, system: &System, to: &str, number: i32, event: &str) -> Message {
        let body = Body::new((number, event, Variant::new(""), 0_u32)).expect("a body");
        self.menu(system, to, "Event", body)
    }

    fn listens(&mut self, to: &str) {
        let rule = format!("type='signal',sender='{to}'");
        let body = Body::new((rule,)).expect("a body");
        self.program.send(&to_bus("AddMatch", body));
    }

    /// The signals of the program's that came, by their names.
    fn signals(&mut self) -> Vec<String> {
        self.read();
        self.heard
            .extract_if(.., |each| {
                each.kind == Kind::Signal
                    && each
                        .interface
                        .as_deref()
                        .is_some_and(|name| name == ITEM || name == menu::MENU)
            })
            .filter_map(|each| each.member)
            .collect()
    }
}

impl Stage {
    fn new(name: &str) -> Stage {
        // Tests that run at once may give one name.
        static STAGES: AtomicU32 = AtomicU32::new(0);
        let stage = STAGES.fetch_add(1, Ordering::Relaxed);
        let bus = Daemon::start(&format!("tray-{name}-{stage}"));
        let system = system(&bus);
        Stage {
            bar: Bar::watching(&bus),
            tray: Tray::new(&system, "Notes & <more>"),
            system,
            bus,
        }
    }

    /// One whose bar shows `icon`: the icon's name on the bus too.
    fn showing(name: &str, icon: Icon) -> (Stage, String) {
        let mut stage = Stage::new(name);
        stage.tray.show(icon).expect("a good icon");
        let name = stage.bar.registers(&stage.system, true);
        let _ = stage.bar.properties(&stage.system, &name);
        stage.until_shown(true);
        stage.settle();
        (stage, name)
    }

    fn settle(&self) {
        settle(&self.system);
    }

    fn until_shown(&self, shown: bool) {
        let what = if shown { "shown" } else { "gone" };
        until(&self.system, what, || self.tray.is_shown() == shown);
    }

    fn pressed(&self) -> Option<Press> {
        self.settle();
        let mut context = Context::from_waker(Waker::noop());
        match pin!(self.tray.pressed()).poll(&mut context) {
            Poll::Ready(press) => Some(press),
            Poll::Pending => None,
        }
    }

    /// Whether somebody holds `name` on the bus.
    fn is_held(&mut self, name: &str) -> bool {
        self.settle();
        let body = Body::new((name,)).expect("a body");
        let member = "NameHasOwner";
        let bar = &mut self.bar;
        let answer = bar.call(
            &self.system,
            BUS_NAME,
            BUS_PATH,
            BUS_INTERFACE,
            member,
            body,
        );
        answer.body::<(bool,)>().expect("an answer").0
    }
}

fn text(properties: &Properties, name: &str) -> String {
    let value = properties.get(name).unwrap_or_else(|| panic!("no {name}"));
    value.get().unwrap_or_else(|| panic!("{name} is no text"))
}

#[test]
fn a_bar_reads_the_icon_its_tooltip_and_its_menu() {
    let mut stage = Stage::new("reads");
    let pixels = [1, 2, 3, 4, 5, 6, 7, 8];
    let small = Image::new(2, 1, pixels).expect("an image");
    let icon = Icon::new(small)
        .image(image(1))
        .tooltip("3 <to> do")
        .entry(Entry::new("open", "Open my_notes"))
        .separator()
        .entry(Entry::new("quiet", "Quiet").checked(true))
        .entry(Entry::new("loud", "Loud").checked(false).disabled());
    stage.tray.show(icon).expect("a good icon");
    let name = stage.bar.registers(&stage.system, true);
    assert!(name.starts_with(&format!("{ITEM}-{}-", std::process::id())));

    let all = stage.bar.properties(&stage.system, &name);
    assert_eq!(text(&all, "Id"), "org.example.Notes");
    assert_eq!(text(&all, "Title"), "Notes & <more>");
    assert_eq!(text(&all, "Status"), "Active");
    assert_eq!(text(&all, "Category"), "ApplicationStatus");
    let images: Vec<Pixmap> = all[PIXMAP].get().expect("images");
    let first = (2, 1, vec![4, 1, 2, 3, 8, 5, 6, 7]);
    assert_eq!(images, [first, (1, 1, vec![4, 1, 2, 3])]);
    let (_, _, tooltip, _): (String, Vec<Pixmap>, String, String) =
        all["ToolTip"].get().expect("a tooltip");
    assert_eq!(tooltip, "3 <to> do");
    let path: ObjectPath = all["Menu"].get().expect("a path");
    assert_eq!(path.as_str(), menu::PATH);

    let (_, lines) = stage.bar.layout(&stage.system, &name);
    let [(first, open, _), (_, part, _), (_, quiet, _), (_, loud, _)] = &lines[..] else {
        panic!("{lines:?}");
    };
    // One of them alone would underline what follows.
    assert_eq!(text(open, "label"), "Open my__notes");
    assert_eq!(text(part, "type"), "separator");
    let state = |line: &Properties| {
        let marked: Option<i32> = line.get("toggle-state").and_then(Variant::get);
        let enabled: Option<bool> = line.get("enabled").and_then(Variant::get);
        (marked, enabled)
    };
    assert_eq!(state(open), (None, Some(true)));
    assert_eq!(state(quiet), (Some(1), Some(true)));
    assert_eq!(state(loud), (Some(0), Some(false)));

    // A part of it alone.
    let body = Body::new((*first, 0_i32, vec!["label".to_owned()])).expect("a body");
    let answer = stage.bar.menu(&stage.system, &name, "GetLayout", body);
    let (_, (number, said, under)) = answer.body::<(u32, Line)>().expect("a line");
    assert_eq!((number, said.len(), under.len()), (*first, 1, 0));
    let body = Body::new((vec![*first], Vec::<String>::new())).expect("a body");
    let answer = stage
        .bar
        .menu(&stage.system, &name, "GetGroupProperties", body);
    let (said,) = answer
        .body::<(Vec<(i32, Properties)>,)>()
        .expect("what they say");
    assert_eq!(said, [(*first, open.clone())]);
    let body = Body::new((*first, "label")).expect("a body");
    let answer = stage.bar.menu(&stage.system, &name, "GetProperty", body);
    let (label,) = answer.body::<(Variant,)>().expect("a label");
    assert_eq!(label.get::<String>().as_deref(), Some("Open my__notes"));
}

#[test]
fn the_icon_shows_once_somebody_who_is_still_there_read_its_image() {
    let mut stage = Stage::new("shown");
    assert_eq!(stage.system.leads_back(), LeadsBack::No);
    stage.tray.show(icon()).expect("a good icon");
    let name = stage.bar.registers(&stage.system, true);
    stage.settle();
    assert!(!stage.tray.is_shown(), "nobody read it");
    assert_eq!(stage.system.leads_back(), LeadsBack::No);

    // What keeps the list shows nothing here: another does, which reads the image alone.
    let mut bar = Bar::apart(&stage.bus);
    let body = Body::new((ITEM, "Title")).expect("a body");
    let _ = bar.call(&stage.system, &name, PATH, PROPERTIES, "Get", body);
    stage.settle();
    assert!(!stage.tray.is_shown(), "its title shows nothing");
    let body = Body::new((ITEM, PIXMAP)).expect("a body");
    let _ = bar.call(&stage.system, &name, PATH, PROPERTIES, "Get", body);
    stage.until_shown(true);
    assert_eq!(stage.system.leads_back(), LeadsBack::Yes);
    let mut other = Bar::apart(&stage.bus);
    let _ = other.properties(&stage.system, &name);

    stage.settle();
    drop(bar);
    stage.settle();
    assert!(stage.tray.is_shown(), "another shows it");
    drop(other);
    stage.until_shown(false);
    assert!(matches!(stage.system.leads_back(), LeadsBack::Lost(_)));
    let mut bar = Bar::apart(&stage.bus);
    let _ = bar.properties(&stage.system, &name);
    stage.until_shown(true);
}

#[test]
fn an_icon_comes_again_with_each_bar_that_starts() {
    let bus = Daemon::start("tray-again");
    let system = system(&bus);
    let tray = Tray::new(&system, "Notes");
    tray.show(icon()).expect("a good icon");
    settle(&system);
    assert!(!tray.is_shown(), "the desktop has no bar");
    let mut stage = Stage {
        bar: Bar::watching(&bus),
        system,
        tray,
        bus,
    };
    let name = stage.bar.registers(&stage.system, true);
    let _ = stage.bar.properties(&stage.system, &name);
    stage.until_shown(true);

    // One that ends, then starts.
    stage.bar = Bar::apart(&stage.bus);
    stage.until_shown(false);
    stage.bar = Bar::watching(&stage.bus);
    assert_eq!(stage.bar.registers(&stage.system, true), name);
    let _ = stage.bar.properties(&stage.system, &name);
    stage.until_shown(true);

    // One that takes the place of another at once.
    let mut second = Bar::watching(&stage.bus);
    assert_eq!(second.registers(&stage.system, true), name);
    drop(std::mem::replace(&mut stage.bar, second));
    stage.until_shown(false);
    let _ = stage.bar.properties(&stage.system, &name);
    stage.until_shown(true);
}

/// A bar takes its icons from the list: one that stays once the list went shows none, though it read the image.
#[test]
fn an_icon_shows_no_longer_once_the_list_of_the_icons_went() {
    let (mut stage, name) = Stage::showing("list", icon());
    let mut reader = Bar::apart(&stage.bus);
    let _ = reader.properties(&stage.system, &name);
    stage.settle();
    stage.bar = Bar::apart(&stage.bus);
    stage.until_shown(false);
    stage.bar = Bar::watching(&stage.bus);
    assert_eq!(stage.bar.registers(&stage.system, true), name);
    stage.until_shown(true);
}

/// As a bar killed while it reads: the bus told of its end before the program listened to it.
#[test]
fn one_who_left_before_its_call_was_heard_shows_nothing() {
    let mut stage = Stage::new("ghost");
    stage.tray.show(icon()).expect("a good icon");
    let name = stage.bar.registers(&stage.system, true);
    stage.settle();
    let mut gone = Bar::apart(&stage.bus);
    // Once the bus answers it, its call is written at once.
    let there = gone.call(
        &stage.system,
        BUS_NAME,
        BUS_PATH,
        BUS_INTERFACE,
        "GetId",
        Body::empty(),
    );
    assert_eq!(there.kind, Kind::MethodReturn);
    let body = Body::new((ITEM,)).expect("a body");
    let call = Message::method_call(&name, PATH, PROPERTIES, "GetAll", body);
    gone.program.send(&call);
    let left = gone.program.connection.unique_name().map(str::to_owned);
    drop(gone);
    // The program reads nothing meanwhile: another asks the bus until it is gone.
    let left = left.expect("its own name");
    let mut other = stage.bus.connect();
    let limit = Instant::now() + PATIENCE;
    loop {
        assert!(Instant::now() < limit, "the bus keeps one that left");
        let body = Body::new((left.as_str(),)).expect("a body");
        let asked = other.send(&to_bus("NameHasOwner", body)).expect("sent");
        other.flush().expect("a write");
        let answer = loop {
            let came = other.read().expect("a read");
            let answer = (came.into_iter()).find(|each| each.reply_serial == Some(asked));
            if let Some(answer) = answer {
                break answer;
            }
            assert!(Instant::now() < limit, "the bus does not answer");
            std::thread::sleep(Duration::from_millis(1));
        };
        if answer.body::<(bool,)>().expect("an answer") == (false,) {
            break;
        }
    }
    stage.settle();
    assert!(!stage.tray.is_shown(), "nobody is there to show it");
    assert!(stage.bar.calls.is_empty());
}

/// The bus keeps a rule for each, which a program that made many connections would pile up.
#[test]
fn few_of_those_who_read_the_icon_are_followed() {
    let mut stage = Stage::new("many");
    stage.tray.show(icon()).expect("a good icon");
    let name = stage.bar.registers(&stage.system, true);
    let mut readers: Vec<_> = (0..=READERS).map(|_| Bar::apart(&stage.bus)).collect();
    for reader in &mut readers {
        let _ = reader.properties(&stage.system, &name);
    }
    stage.until_shown(true);
    stage.settle();
    drop(readers.drain(..READERS));
    stage.until_shown(false);
}

#[test]
fn a_bar_that_refuses_the_icon_shows_none() {
    let mut stage = Stage::new("refuses");
    stage.tray.show(icon()).expect("a good icon");
    let name = stage.bar.registers(&stage.system, false);
    let _ = stage.bar.properties(&stage.system, &name);
    stage.settle();
    assert!(!stage.tray.is_shown());
}

#[test]
fn a_press_names_its_entry_and_bears_its_token() {
    let (mut stage, name) = Stage::showing("press", icon());
    let bar = &mut stage.bar;
    let (_, lines) = bar.layout(&stage.system, &name);
    let token = |bar: &mut Bar, system: &System, token: &str| {
        let body = Body::new((token,)).expect("a body");
        let member = "ProvideXdgActivationToken";
        let answer = bar.call(system, &name, PATH, ITEM, member, body);
        assert_eq!(answer.kind, Kind::MethodReturn);
    };
    token(bar, &stage.system, "first");
    let at = || Body::new((0_i32, 0_i32)).expect("a body");
    let _ = bar.call(&stage.system, &name, PATH, ITEM, "Activate", at());
    let press = stage.pressed().expect("a press");
    assert_eq!((press.entry(), press.token().text()), (None, Some("first")));

    let bar = &mut stage.bar;
    token(bar, &stage.system, "second");
    for event in ["opened", "hovered", "closed"] {
        let _ = bar.event(&stage.system, &name, lines[2].0, event);
    }
    let _ = bar.event(&stage.system, &name, lines[2].0, "clicked");
    let press = stage.pressed().expect("a press");
    assert_eq!(
        (press.entry(), press.token().text()),
        (Some("quit"), Some("second"))
    );

    // The token was for that press alone; and some bars tell of several events at once.
    let bar = &mut stage.bar;
    let event = |number: i32, event: &str| (number, event.to_owned(), Variant::new(0_i32), 0_u32);
    let events = vec![
        event(77, "clicked"),
        event(lines[0].0, "closed"),
        event(lines[0].0, "clicked"),
    ];
    let body = Body::new((events,)).expect("a body");
    let answer = bar.menu(&stage.system, &name, "EventGroup", body);
    assert_eq!(answer.body::<(Vec<i32>,)>().expect("an answer").0, [77]);
    let press = stage.pressed().expect("a press");
    assert_eq!((press.entry(), press.token().text()), (Some("open"), None));

    // The other button and the wheel, the separator, the menu whole.
    let bar = &mut stage.bar;
    for member in ["SecondaryActivate", "ContextMenu"] {
        let _ = bar.call(&stage.system, &name, PATH, ITEM, member, at());
    }
    for number in [lines[1].0, 0] {
        let _ = bar.event(&stage.system, &name, number, "clicked");
    }
    assert_eq!(stage.pressed(), None);
}

/// Wakes nothing, and says that it was asked to.
#[derive(Default)]
struct Woken(AtomicU32);

impl std::task::Wake for Woken {
    fn wake(self: std::sync::Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn a_press_wakes_who_waits_for_it() {
    let (mut stage, name) = Stage::showing("wakes", icon());
    let woken = std::sync::Arc::new(Woken::default());
    let waker = Waker::from(std::sync::Arc::clone(&woken));
    let pressed = pin!(stage.tray.pressed()).poll(&mut Context::from_waker(&waker));
    assert!(pressed.is_pending());
    let body = Body::new((1_i32, 2_i32)).expect("a body");
    let bar = &mut stage.bar;
    let _ = bar.call(&stage.system, &name, PATH, ITEM, "Activate", body);
    stage.settle();
    assert_eq!(woken.0.load(Ordering::Relaxed), 1);
    assert!(stage.pressed().is_some());
}

#[test]
fn a_press_on_a_menu_that_changed_counts_where_the_line_still_reads_the_same() {
    let (mut stage, name) = Stage::showing("stale", icon());
    let (first, lines) = stage.bar.layout(&stage.system, &name);
    stage.bar.listens(&name);
    // The program changes it as the person has it open.
    let changed = Icon::new(image(2))
        .entry(Entry::new("open", "Open all"))
        .entry(Entry::new("quit", "Quit"));
    stage.tray.show(changed).expect("a good icon");
    let refused = stage.bar.event(&stage.system, &name, lines[0].0, "clicked");
    assert_eq!(refused.kind, Kind::Error);
    assert_eq!(stage.pressed(), None);
    let _ = stage.bar.event(&stage.system, &name, lines[2].0, "clicked");
    let press = stage.pressed().expect("a press");
    assert_eq!(press.entry(), Some("quit"));

    // The bars are told, and read what is new.
    let signals = stage.bar.signals();
    assert_eq!(signals, ["NewIcon", "NewToolTip", "LayoutUpdated"]);
    let (second, lines) = stage.bar.layout(&stage.system, &name);
    assert_ne!(first, second);
    assert_eq!(text(&lines[0].1, "label"), "Open all");
    let all = stage.bar.properties(&stage.system, &name);
    let images: Vec<Pixmap> = all[PIXMAP].get().expect("images");
    assert_eq!(images[0].0, 2);
}

#[test]
fn an_icon_that_the_program_hides_leaves_the_bus_and_may_come_again() {
    let (mut stage, name) = Stage::showing("hidden", icon());
    stage.tray.hide();
    assert!(!stage.tray.is_shown());
    assert_eq!(stage.system.leads_back(), LeadsBack::No);
    assert!(!stage.is_held(&name));
    let unique = stage
        .bar
        .program
        .connection
        .unique_name()
        .map(str::to_owned);
    assert!(unique.is_some());

    stage.tray.show(icon()).expect("a good icon");
    assert_eq!(stage.bar.registers(&stage.system, true), name);
    stage.settle();
    assert!(!stage.tray.is_shown(), "it read the former alone");
    let _ = stage.bar.properties(&stage.system, &name);
    stage.until_shown(true);

    // Hidden and shown in one turn, nothing of it is seen but the change.
    stage.tray.hide();
    stage.tray.show(icon()).expect("a good icon");
    stage.until_shown(true);
    assert!(stage.is_held(&name));
    assert!(stage.bar.calls.is_empty());

    // The program lets go of it.
    stage.tray = Tray::new(&stage.system, "Other");
    assert!(!stage.is_held(&name));
    assert_eq!(stage.system.leads_back(), LeadsBack::No);
}

#[test]
fn hidden_before_the_bus_gave_its_name_the_icon_leaves_nothing() {
    let mut stage = Stage::new("early");
    stage.tray.show(icon()).expect("a good icon");
    stage.tray.hide();
    stage.settle();
    stage.bar.read();
    assert!(stage.bar.calls.is_empty(), "the bar is told of none");
    stage.tray.show(icon()).expect("a good icon");
    let name = stage.bar.registers(&stage.system, true);
    assert!(stage.is_held(&name));
}

#[test]
fn nothing_wakes_the_program_while_its_icon_rests() {
    let (stage, _name) = Stage::showing("rest", icon());
    stage.settle();
    // Other programs come and go, and tell the whole session of it.
    for _ in 0..3 {
        let mut other = Program::holding("org.example.Other", stage.bus.connect());
        let signal = Message::signal(PATH, ITEM, "NewIcon", Body::empty());
        other.send(&signal);
    }
    assert!(!turn(&stage.system, REST));
    assert_eq!(stage.system.due(), None);
}

#[test]
fn what_another_program_sends_in_the_place_of_the_list_s_keeper_is_left_out() {
    let mut stage = Stage::new("lies");
    stage.tray.show(icon()).expect("a good icon");
    let mut call = None;
    until(&stage.system, "told of an icon", || {
        stage.bar.read();
        call = stage.bar.calls.pop_front();
        call.is_some()
    });
    let call = call.expect("a call");
    let (name,) = call.body::<(String,)>().expect("a name");
    let mut liar = Bar::apart(&stage.bus);
    let _ = liar.properties(&stage.system, &name);
    liar.program
        .send(&Message::method_return(&call, Body::empty()));
    stage.settle();
    assert!(!stage.tray.is_shown());
    // Nor does it make believe that a bar left.
    stage
        .bar
        .program
        .send(&Message::method_return(&call, Body::empty()));
    stage.until_shown(true);
    let reader = liar.program.connection.unique_name().expect("a name");
    let gone = Body::new((reader, reader, "")).expect("a body");
    let mut signal = Message::signal(BUS_PATH, BUS_INTERFACE, "NameOwnerChanged", gone);
    signal.destination = Some(name);
    stage.bar.program.send(&signal);
    stage.settle();
    stage.until_shown(true);
}

#[test]
fn a_call_that_makes_no_sense_is_refused_and_changes_nothing() {
    let (mut stage, name) = Stage::showing("senseless", icon());
    let bar = &mut stage.bar;
    let text = || Body::new(("a",)).expect("a body");
    let calls = [
        (PATH, ITEM, "Explode", text()),
        (PATH, "org.example.Other", "Activate", Body::empty()),
        (PATH, menu::MENU, "GetLayout", Body::empty()),
        (PATH, ITEM, "ProvideXdgActivationToken", Body::empty()),
        (PATH, PROPERTIES, "Get", text()),
        (PATH, PROPERTIES, "GetAll", Body::empty()),
        (
            PATH,
            PROPERTIES,
            "Get",
            Body::new((ITEM, "Nothing")).expect("a body"),
        ),
        (
            PATH,
            PROPERTIES,
            "Set",
            Body::new((ITEM, "Title", Variant::new("a"))).expect("a body"),
        ),
        (menu::PATH, ITEM, "Activate", Body::empty()),
        (menu::PATH, menu::MENU, "Explode", Body::empty()),
        (menu::PATH, menu::MENU, "GetLayout", text()),
        (menu::PATH, menu::MENU, "GetGroupProperties", text()),
        (menu::PATH, menu::MENU, "GetProperty", text()),
        (menu::PATH, menu::MENU, "Event", text()),
        (menu::PATH, menu::MENU, "EventGroup", text()),
        (menu::PATH, menu::MENU, "AboutToShow", text()),
        (menu::PATH, menu::MENU, "AboutToShowGroup", text()),
        (
            menu::PATH,
            menu::MENU,
            "GetLayout",
            Body::new((99_i32, -1_i32, Vec::<String>::new())).expect("a body"),
        ),
        (
            menu::PATH,
            menu::MENU,
            "AboutToShow",
            Body::new((-1_i32,)).expect("a body"),
        ),
        ("/StatusNotifierItem/Other", ITEM, "Activate", Body::empty()),
    ];
    for (path, interface, member, body) in calls {
        let answer = bar.call(&stage.system, &name, path, interface, member, body);
        assert_eq!(answer.kind, Kind::Error, "{path} {interface}.{member}");
    }
    // What the system never asks of an icon is answered as it is.
    let body = Body::new((menu::MENU,)).expect("a body");
    let answer = bar.call(&stage.system, &name, PATH, PROPERTIES, "GetAll", body);
    let (none,) = answer.body::<(Properties,)>().expect("none");
    assert!(none.is_empty());
    assert_eq!(stage.pressed(), None);
    stage.until_shown(true);
}

#[test]
fn a_bar_learns_that_the_icon_may_be_pressed() {
    let (mut stage, name) = Stage::showing("described", icon());
    for (path, method) in [(PATH, "Activate"), (menu::PATH, "GetLayout")] {
        let bar = &mut stage.bar;
        let answer = bar.call(
            &stage.system,
            &name,
            path,
            INTROSPECTABLE,
            "Introspect",
            Body::empty(),
        );
        let (described,) = answer.body::<(String,)>().expect("a description");
        assert!(described.contains(&format!("<method name=\"{method}\">")));
    }
}

#[test]
fn a_program_without_a_bus_has_no_icon_and_one_that_loses_it_says_so() {
    let identity = Identity::new("org.example.Notes").expect("an identity");
    let nowhere = uwui_dbus::Address::unix("/nowhere/bus");
    for system in [
        System::absent(identity.clone()),
        System::on(identity, nowhere),
    ] {
        let tray = Tray::new(&system, "Notes");
        for _ in 0..2 {
            tray.show(icon()).expect("a good icon");
            assert!(!tray.is_shown());
            assert_eq!(system.due(), None);
        }
    }
    let (mut stage, _name) = Stage::showing("bus", icon());
    stage.bus.stop();
    stage.until_shown(false);
    assert!(matches!(stage.system.leads_back(), LeadsBack::Lost(_)));
    assert_eq!(stage.system.due(), None);
}
