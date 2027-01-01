//! An application on uwui alone, in a window of its own: a bar of buttons and a field, a list that
//! scrolls, and a dialog, in the small look of uwui's tests; and other windows that it opens on
//! command. It rests between inputs, its windows drawing nothing. What its windows show is in
//! `application/view.rs`, views that run once and follow signals; what it asks of its host is here.
//!
//! ```sh
//! cargo run -p uwui-desktop --example application
//! cargo run -p uwui-desktop --example application -- --commands  # takes commands on its input
//! cargo run -p uwui-desktop --example application --features agents  # agents may ask to drive it
//! ```
//!
//! *Add* puts the field's name, or a numbered one, at the end of the list, which its wheel
//! scrolls; *Remove* takes its last row away; *About* opens a modal dialog, which its button or
//! Escape closes. *File* opens a menu, whose *Open…* has the system show its own window that chooses a file, over the
//! first window: it writes `choosing a file`, then `chose <path>`, the file's name put at the end of the list, `chose nothing`, or `cannot
//! choose a file: <why>`, which a notification says too. Closing a window, or a termination signal, asks the application, which lets it
//! close: the run ends with its last window. `F11` asks the system to fill the display with the window, or to leave it; `F8` asks
//! for the front and `F9` for attention, each five seconds later, so that another program can be
//! brought forward first; the system chooses what it gives (`Window::bring_to_front`,
//! `Window::request_attention`). It writes `started` once it starts, `added <the row's name>` at each row that *Add*
//! makes, `closing asked` when asked to close its first window or the whole program, `closing
//! window <n> asked` when asked to close the window of the target numbered `n`, `window <n> closed`
//! as a window closes while another stays, `stopped` as it ends and `dropped` as its value goes,
//! which `crates/uwui-desktop/tests/rest.rs` reads; and `resumed after <seconds> s` when the system
//! resumes from a suspend. Below the list, a line says the person's preferences, as the system gives them, and follows them.
//!
//! Built with the feature `agents`, its bar holds one button more, *Agents*, which has the program
//! listen for the agents that the person allows (`Windows::listen_for_agents`): it writes
//! `listening for agents`, and pressed again, `no longer listening for agents`. An agent that
//! attaches then opens the prompt that asks the person; once allowed, a mark names it, and it
//! drives the example.
//!
//! The keys write `asking for the front` or `asking for attention` as the window asks, and, once
//! `F11` was pressed, `window <w>x<h> filling the display` or `window <w>x<h> windowed` each time
//! the window's size, in logical pixels, or whether it fills the display changes: a person who
//! checks by hand reads there the size that the window comes back to. Before `F11`, a window that
//! is resized writes nothing, so that the lines above stay the only ones that the tests read.
//!
//! With `--commands`, it reads lines on its standard input, the tests' door to the host's losses,
//! crashes and ends; it writes a line as it takes each:
//!
//! - `lose device` loses the GPU device on purpose, `lose surface` gives the first window's surface
//!   up (`Window::lose_device`, `Window::lose_surface`): `losing the device`, `losing the surface`.
//!   `lose device <n>` has the first `n` attempts to replace it fail too.
//! - `window` opens another window, its title and its button *Close* on a target of its own
//!   (`Windows::open`): `opened window <n>`, `n` its target's number.
//! - `close <n>` closes the window of the target numbered `n`, the first's 0 (`Window::close`):
//!   `closing window <n>`.
//! - `panic` panics in its step: `panicking`. The host ends the run without `stop`, and writes a
//!   crash report in the user's state directory.
//! - `keep` keeps its window open when asked to close from now on: `keeping its window`. A second
//!   termination signal, half a second after the first, still ends it.
//! - `spin` shows a bar of progress without a share in the bar, and in each other window, which
//!   moves at each frame: `spinning`. Frames then run until each window holds them.
//! - `title <text>` gives the first window another title (`Window::set_title`): `naming the window`.
//!   `notify <text>` shows a notification: `notifying`.
//! - `tell <name> <title>` shows a notification of the system's under a name (`uwui-notifications`), with an image and two
//!   buttons, `keep` and `remove`, or replaces the one of that name: `telling of <name>`, then `told of <name>`, or `cannot tell of
//!   <name>: <why>`. Pressed, it writes `pressed <button> of <name>`, or `pressed <name>`, and brings a window to the front.
//!   `untell <name>` withdraws it: `telling of <name> no more`.
//! - `wait <n>` changes the text of the bar's field after `n` milliseconds, as a task does, then as another
//!   thread sends it a word: `waiting`, then `waited`, then `heard`.
//! - `slow` makes each step last [`SLOW`] at least from then on, longer than a refresh at 20 Hz
//!   and above, as a turn on a slow processor's GPU does: `slowing`.
//! - `where <path>` finds the element at a path of the interface, the prompt's buttons and the
//!   mark's among them: `at <x> <y> enabled`, or `disabled`, its middle in pixels of its window's
//!   image, or `nowhere`, as before the first frame that shows it.
//! - `fill` asks the system to fill the display with the first window, `unfill` to leave it
//!   (`Window::set_fullscreen`): `filling`, `unfilling`. `maximize` and `restore` ask it maximized,
//!   or back (`Window::set_maximized`): `maximizing`, `restoring`. `minimize` asks it minimized
//!   (`Window::minimize`): `minimizing`. `front` brings it to the front: `asking for the front`;
//!   `front with <token>`, with a token that another program gave (`Window::bring_to_front_with`).
//! - `copy <text>` puts a text on the clipboard as a program does without a field
//!   (`Ui::write_clipboard`): `copying`; `copy lines <count>` puts that many numbered lines.
//!   `quit with <text>` copies it and closes every window in the same step: `copying and closing`.
//!   `closing with <text>` copies it once asked to close: `copying once asked to close`.
//! - `paste` reads the clipboard as a program does (`Ui::read_clipboard`): `pasted <bytes>
//!   <text>`, the text's first [`SHOWN`] characters, its line breaks written `\n`; `pasted nothing`
//!   where it holds no text. `paste after <text>` copies the text in the same step, before.
//! - `fields` shows two fields more below the bar, `secret` and `notes`, one of a secret and one of
//!   several lines, and one in each other window: `showing the fields`. `focus <path>` gives the
//!   focus to the element at a path as a program does: `focusing`, or `nowhere`. `holds <path>`
//!   writes the text that the field there holds, with what an input method composes: `holds
//!   <text>`, its line breaks written `\n`. `write <text>` gives the bar's field another text as a
//!   program does: `writing`. `set <path> <text>` gives the element at a path a value, as a screen
//!   reader does (`Ui::set_value`): `setting`, or `nowhere`.
//! - `preferences` writes the line that says the person's preferences: `dark, more contrast, text at
//!   125 %, less motion, transparency unsaid`.
//! - `icon <text>` shows the program's icon in the tray (`uwui-tray`), which says the text, or has it say another: `showing the
//!   icon`; `icon` alone hides it: `hiding the icon`. Pressed, it writes `pressed <entry> of the icon`, or `pressed nothing of the
//!   icon` for the icon itself: that and *Open* bring a window to the front, another one where none is open; *Quiet* turns its mark
//!   on or off; *Quit* closes every window and has the program stay no longer.
//! - `stay` has the program stay open without a window from now on, on macOS, and elsewhere while its icon shows
//!   (`App::stays_open`): `staying open`. Opened again from the Dock, or once nothing shows its icon any longer, it writes
//!   `reopened` and opens another window, as `window` does.
//! - On Windows, `cloak` hides its window as Windows hides one on another virtual desktop, and
//!   `uncloak` shows it again (`DWMWA_CLOAK`): `cloaking`, `uncloaking`.
//!
//! `--panic-in start` panics in its start, before it writes `started`; `--panic-in stop`, in its
//! stop, before it writes `stopped`. `--full-screen` opens its window over the whole display.
//!
//! `--once`, first, has the program run once (`uwui-one-instance`): another start with it writes `given to the one that runs` and ends
//! before it opens anything, and the one that runs writes `started again with <the arguments>`, puts at the end of the list
//! those that do not begin with `--`, and brings its window to the front. Where nothing tells whether another runs, it writes `running
//! alone: <why>`.
//!
//! In a debug build, it writes what its host tells of itself, by `tracing`, on its standard error:
//! what Vulkan's validation layer or Direct3D's debug layer says among it, which the tests refuse. A
//! release build, which the measures run, writes none of it.

use std::error::Error;
use std::io::BufRead;
use std::sync::mpsc;
use std::time::Duration;

use uwui::action::{ActionKind, Intent};
use uwui::declaration::{Actions, Declaration};
use uwui::host::TargetId;
use uwui::shortcuts::Shortcuts;
use uwui::style::FlexDirection;
use uwui::tasks::{channel, sleep, spawn};
use uwui::tree::{Notification, NotificationKind, RootSettings, Ui};
use uwui_desktop::{App, Asked, Close, Window, WindowSettings, Windows};
use uwui_one_instance::Starts;
use uwui_system::ActivationToken;

#[path = "application/file.rs"]
mod file;
#[path = "application/look.rs"]
pub mod look;
#[path = "application/notices.rs"]
mod notices;
#[path = "application/once.rs"]
mod once;
#[path = "application/preferences.rs"]
mod preferences;
#[path = "application/told.rs"]
mod told;
#[path = "application/tray.rs"]
mod tray;
#[path = "application/view.rs"]
pub mod view;

use view::Shown;

/// The program's name for the system.
const NAME: &str = "dev.uwui.Application";

/// How long after its key the window asks for the front or for attention: time to bring another
/// program to the front first, as the system refuses a window that the person did not last use.
const ASK_AFTER: Duration = Duration::from_secs(5);

/// How long each step lasts at least after `slow`: longer than a refresh at 20 Hz and above.
const SLOW: Duration = Duration::from_millis(50);

/// How many characters of a text pasted `paste` writes.
const SHOWN: usize = 60;

/// The keys that ask of the system, as a table of shortcuts names them. Function keys, which the
/// focused field does not take as text; not F6, F10 nor Escape, which uwui keeps.
const KEYS: &str = r#"
version 1
scope global {
    F11 fullscreen
    F8 front
    F9 attention
}
"#;

/// What the window asks of the system once a delay passed.
enum Ask {
    Front,
    Attention,
}

/// The asks that the delays' threads send, which the step that their wake runs takes.
struct Asks {
    send: mpsc::Sender<Ask>,
    receive: mpsc::Receiver<Ask>,
}

impl Default for Asks {
    fn default() -> Self {
        let (send, receive) = mpsc::channel();
        Self { send, receive }
    }
}

/// The application: what its windows show, and what it keeps for its commands.
#[derive(Default)]
pub struct Application {
    /// Made as it starts.
    shown: Option<Shown>,
    /// Whether it reads commands on its standard input, and their lines once it started.
    commands: Commands,
    /// Whether it keeps its window open when asked to close.
    keeps: bool,
    /// What it copies when asked to close, with `closing with`.
    copies_last: Option<String>,
    /// The call that panics, `start` or `stop`, with `--panic-in`.
    panic_in: Option<String>,
    /// Whether its window opens over the whole display, with `--full-screen`.
    opens_full_screen: bool,
    asks: Asks,
    /// The window's size and whether it fills the display, as the last step saw them.
    seen: Option<([u32; 2], bool)>,
    /// Whether `F11` was pressed: the window's changes are written from then on.
    filling_asked: bool,
    /// Whether it stays open without a window, with `stay`.
    stays: bool,
    /// Whether each step lasts [`SLOW`], with `slow`.
    slow: bool,
    /// The other starts of the program, with `--once`, until it starts.
    starts: Option<Starts>,
    /// The notifications of the system's that it shows, with `tell`.
    notices: notices::Notices,
    /// Its icon in the tray, with `icon`.
    tray: tray::InTheTray,
    /// How many other windows it opened.
    opened: usize,
}

/// The lines of its standard input, with `--commands`.
#[derive(Default)]
enum Commands {
    #[default]
    None,
    /// Asked, read once the application starts.
    Asked,
    Reading(mpsc::Receiver<String>),
}

impl App for Application {
    fn start(&mut self, ui: &mut Ui, windows: &mut Windows) -> Result<(), Box<dyn Error>> {
        if self.panic_in.as_deref() == Some("start") {
            panic!("the application was made to panic in its start");
        }
        if self.opens_full_screen
            && let Some(window) = windows.get_mut(TargetId::MAIN)
        {
            window.set_fullscreen(true);
        }
        let shown = Shown::new(ui);
        self.shown = Some(shown);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| {
            s.direction(FlexDirection::Column)
        });
        ui.view(root, |children| view::main(children, shown));
        // The person's alone, as an action is until it says that agents run it too.
        let declared = [
            Declaration::new("fullscreen", "Fill the screen, or not", "window"),
            Declaration::new("front", "Come to the front", "window"),
            Declaration::new("attention", "Ask for attention", "window"),
        ];
        ui.set_actions(Actions::new(declared)?);
        ui.set_shortcuts(&[Shortcuts::from_text("application.keys", KEYS)])?;
        shown.preferences.set(preferences::said(ui.preferences()));
        if matches!(self.commands, Commands::Asked) {
            let (send, lines) = mpsc::channel();
            let waker = ui.waker().clone();
            // Blocked in its read while nothing comes, which leaves the program at rest.
            let reader = std::thread::Builder::new().name("commands".to_owned());
            reader.spawn(move || {
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    if send.send(line).is_err() {
                        break;
                    }
                    waker.wake_by_ref();
                }
            })?;
            self.commands = Commands::Reading(lines);
        }
        if let Some(starts) = self.starts.take() {
            once::follow(ui, starts, shown);
        }
        println!("started");
        Ok(())
    }

    fn step(&mut self, ui: &mut Ui, windows: &mut Windows) {
        let shown = self.shown();
        if self.slow {
            std::thread::sleep(SLOW);
        }
        let lines: Vec<String> = match &self.commands {
            Commands::Reading(lines) => lines.try_iter().collect(),
            _ => Vec::new(),
        };
        for line in lines {
            match line.trim() {
                command if command.starts_with("lose device") => {
                    println!("losing the device");
                    let refusals = command["lose device".len()..].trim().parse().unwrap_or(0);
                    if let Some(window) = first(windows) {
                        window.lose_device(refusals);
                    }
                }
                "lose surface" => {
                    println!("losing the surface");
                    if let Some(window) = first(windows) {
                        window.lose_surface();
                    }
                }
                "window" => self.open_window(ui, windows),
                command if command.starts_with("close ") => {
                    let number = command["close ".len()..].trim().parse::<u32>();
                    match number
                        .ok()
                        .and_then(|number| windows.get_mut(TargetId(number)))
                    {
                        Some(window) => {
                            println!("closing window {}", window.target().0);
                            window.close();
                        }
                        None => eprintln!("no such window: {command:?}"),
                    }
                }
                command if command.starts_with("where ") => {
                    println!("{}", place(ui, command["where ".len()..].trim()));
                }
                command @ ("fill" | "unfill" | "maximize" | "restore" | "minimize" | "front") => {
                    if let Some(window) = first(windows) {
                        println!("{}", ask(window, command));
                    }
                }
                command if command.starts_with("front with ") => {
                    println!("asking for the front");
                    let token = ActivationToken::new(&command["front with ".len()..]);
                    if let Some(window) = first(windows) {
                        window.bring_to_front_with(&token);
                    }
                }
                // Its answer is an action, at a later step.
                "paste" => drop(ui.read_clipboard()),
                command if command.starts_with("paste after ") => {
                    ui.write_clipboard(&command["paste after ".len()..]);
                    let _ = ui.read_clipboard();
                }
                command if command.starts_with("copy ") => {
                    copy(ui, &command["copy ".len()..]);
                }
                command if command.starts_with("quit with ") => {
                    println!("copying and closing");
                    ui.write_clipboard(&command["quit with ".len()..]);
                    for window in windows.iter_mut() {
                        window.close();
                    }
                }
                command if command.starts_with("closing with ") => {
                    println!("copying once asked to close");
                    self.copies_last = Some(command["closing with ".len()..].to_owned());
                }
                "stay" => {
                    println!("staying open");
                    self.stays = true;
                }
                "panic" => {
                    println!("panicking");
                    panic!("the application was made to panic by its command");
                }
                "keep" => {
                    println!("keeping its window");
                    self.keeps = true;
                }
                "spin" => {
                    println!("spinning");
                    shown.spinning.set(true);
                }
                "fields" => {
                    println!("showing the fields");
                    shown.fields.set(true);
                }
                command if command.starts_with("focus ") => {
                    let element = ui.element_by_path(command["focus ".len()..].trim());
                    if element.is_some() {
                        ui.set_focus(element);
                    }
                    println!("{}", element.map_or("nowhere", |_| "focusing"));
                }
                command if command.starts_with("holds ") => {
                    let element = ui.element_by_path(command["holds ".len()..].trim());
                    let text = element.and_then(|element| ui.field_text(element));
                    println!("holds {}", text.unwrap_or_default().replace('\n', "\\n"));
                }
                command if command.starts_with("write ") => {
                    println!("writing");
                    // Told though the name is the same: the field may hold what was typed since.
                    let name = command["write ".len()..].to_owned();
                    shown.name.update(|shown| *shown = name);
                }
                command if command.starts_with("set ") => {
                    let (path, text) = command["set ".len()..].split_once(' ').unwrap_or_default();
                    let element = ui.element_by_path(path);
                    if let Some(element) = element {
                        ui.set_value(element, text);
                    }
                    println!("{}", element.map_or("nowhere", |_| "setting"));
                }
                command if command.starts_with("title ") => {
                    println!("naming the window");
                    if let Some(window) = first(windows) {
                        window.set_title(&command["title ".len()..]);
                    }
                }
                command if command.starts_with("notify ") => {
                    println!("notifying");
                    let text = &command["notify ".len()..];
                    ui.notify(Notification::new(NotificationKind::Information, text));
                }
                command if command.starts_with("wait ") => self.wait(ui, &command["wait ".len()..]),
                "preferences" => println!("{}", preferences::said(ui.preferences())),
                "slow" => {
                    println!("slowing");
                    self.slow = true;
                }
                #[cfg(windows)]
                command @ ("cloak" | "uncloak") => {
                    let cloaks = command == "cloak";
                    println!("{}", if cloaks { "cloaking" } else { "uncloaking" });
                    if !cloak(cloaks) {
                        eprintln!("the window's cloak was refused");
                    }
                }
                command if self.says(command, ui, windows, shown) => {}
                other => eprintln!("unknown command: {other:?}"),
            }
        }
        shown.preferences.set(preferences::said(ui.preferences()));
        // What no element's handler took. Taken without a window too: an agent's or a notification's would wait for the next one.
        let actions = ui.take_actions();
        self.answer(ui, windows, shown);
        let Some(window) = first(windows) else {
            return;
        };
        for ask in self.asks.receive.try_iter() {
            match ask {
                Ask::Front => {
                    println!("asking for the front");
                    window.bring_to_front();
                }
                Ask::Attention => {
                    println!("asking for attention");
                    window.request_attention();
                }
            }
        }
        for action in actions {
            match action.kind {
                ActionKind::Intent(Intent::Cancel) => shown.close_dialog(ui),
                ActionKind::Run(call) => match call.name() {
                    "fullscreen" => {
                        self.filling_asked = true;
                        window.set_fullscreen(!window.fullscreen());
                    }
                    "front" => self.ask_later(ui, Ask::Front),
                    "attention" => self.ask_later(ui, Ask::Attention),
                    _ => {}
                },
                ActionKind::Resumed { suspended } => {
                    println!("resumed after {} s", suspended.as_secs());
                }
                ActionKind::ClipboardText { text, .. } => println!("{}", pasted(text.as_deref())),
                _ => {}
            }
        }
        self.tell_window(window);
        #[cfg(feature = "agents")]
        if shown.agents_asked.get() {
            shown.agents_asked.set(false);
            toggle_agents(windows);
        }
        for target in shown.closing.get() {
            if let Some(window) = windows.get_mut(target) {
                println!("closing window {}", target.0);
                window.close();
            }
        }
        shown.closing.set(Vec::new());
    }

    fn close_requested(&mut self, ui: &mut Ui, _: &mut Windows, asked: Asked) -> Close {
        match asked {
            Asked::Window(target) if target != TargetId::MAIN => {
                println!("closing window {} asked", target.0);
            }
            _ => println!("closing asked"),
        }
        if let Some(text) = self.copies_last.take() {
            ui.write_clipboard(&text);
        }
        if self.keeps {
            Close::Keep
        } else {
            Close::Allow
        }
    }

    fn window_closed(&mut self, _: &mut Ui, _: &mut Windows, target: TargetId) {
        println!("window {} closed", target.0);
        // The dialog's root goes with the first window, as the main root does.
        if target == TargetId::MAIN {
            self.shown().dialog.set(None);
        }
    }

    fn stays_open(&self) -> bool {
        self.stays
    }

    fn reopened(&mut self, ui: &mut Ui, windows: &mut Windows) {
        println!("reopened");
        self.open_window(ui, windows);
    }

    fn stop(&mut self, _: &mut Ui) {
        if self.panic_in.as_deref() == Some("stop") {
            panic!("the application was made to panic in its stop");
        }
        println!("stopped");
    }
}

impl Drop for Application {
    fn drop(&mut self) {
        println!("dropped");
    }
}

/// The first window still open: the one that the commands, the keys and the asks act on.
fn first(windows: &mut Windows) -> Option<&mut Window> {
    windows.iter_mut().next()
}

/// Puts `text` on the clipboard, or as many lines as it asks.
fn copy(ui: &mut Ui, text: &str) {
    println!("copying");
    match text.strip_prefix("lines ").map(str::parse::<usize>) {
        Some(Ok(count)) => {
            let lines: String = (0..count).map(|at| format!("{at}\n")).collect();
            ui.write_clipboard(&lines);
        }
        _ => ui.write_clipboard(text),
    }
}

/// The line that tells what the clipboard gave.
fn pasted(text: Option<&str>) -> String {
    let Some(text) = text else {
        return "pasted nothing".to_owned();
    };
    let shown: String = text.chars().take(SHOWN).collect();
    format!("pasted {} {}", text.len(), shown.replace('\n', "\\n"))
}

/// Has the program listen for agents, or no longer.
#[cfg(feature = "agents")]
fn toggle_agents(windows: &mut Windows) {
    let listen = !windows.listens_for_agents();
    windows.listen_for_agents(listen);
    let told = if listen {
        "listening for agents"
    } else {
        "no longer listening for agents"
    };
    println!("{told}");
}

/// Asks of `window` what `command` names: the line that tells it.
fn ask(window: &mut Window, command: &str) -> &'static str {
    match command {
        "fill" => {
            window.set_fullscreen(true);
            "filling"
        }
        "unfill" => {
            window.set_fullscreen(false);
            "unfilling"
        }
        "maximize" => {
            window.set_maximized(true);
            "maximizing"
        }
        "restore" => {
            window.set_maximized(false);
            "restoring"
        }
        "minimize" => {
            window.minimize();
            "minimizing"
        }
        _ => {
            window.bring_to_front();
            "asking for the front"
        }
    }
}

impl Application {
    /// Does what `command` asks, where it is of what the system shows for the program, a notification or its icon: whether it is.
    fn says(&mut self, command: &str, ui: &Ui, windows: &Windows, shown: Shown) -> bool {
        self.notices.takes(command, ui, windows, shown)
            || self.tray.takes(command, ui, windows, shown)
    }

    /// Does what the system answered or what the person asked of it since the last step.
    fn answer(&mut self, ui: &mut Ui, windows: &mut Windows, shown: Shown) {
        // Called while it has none, by its icon or another start.
        if shown.called.get().is_some() && windows.is_empty() {
            self.open_window(ui, windows);
        }
        if shown.quits.get() {
            self.stays = false;
            windows.iter_mut().for_each(Window::close);
        }
        file::step(ui, windows, shown);
        once::step(windows, shown);
    }

    /// Opens another window, its title and its button *Close* on a target of its own.
    fn open_window(&mut self, ui: &mut Ui, windows: &mut Windows) {
        self.opened += 1;
        let number = self.opened;
        let target = windows.open(
            WindowSettings::new(format!("uwui application {number}"), "dev.uwui.Application")
                .size(360, 200),
        );
        let root = ui.add_root("other", RootSettings::on(target), |s| {
            s.direction(FlexDirection::Column)
        });
        let shown = self.shown();
        ui.view(root, |children| view::other(children, target, shown));
        println!("opened window {}", target.0);
    }

    /// Has `ask` sent after `ASK_AFTER`, for the step that follows to take.
    fn ask_later(&self, ui: &Ui, ask: Ask) {
        let send = self.asks.send.clone();
        ui.in_scope(|| {
            spawn(async move {
                sleep(ASK_AFTER).await;
                // It fails once the application is gone, and nothing is left to ask of.
                let _ = send.send(ask);
            });
        });
    }

    /// Changes what the bar's field shows once `time`, in milliseconds, has passed, then once another thread
    /// says so.
    fn wait(&self, ui: &Ui, time: &str) {
        println!("waiting");
        let (name, time) = (self.shown().name, time.trim().parse().unwrap_or(0));
        ui.in_scope(|| {
            spawn(async move {
                sleep(Duration::from_millis(time)).await;
                name.set("waited".to_owned());
                println!("waited");
                let (sender, heard) = channel(1);
                std::thread::spawn(move || {
                    // Once the program rests again, which the message then wakes.
                    std::thread::sleep(Duration::from_millis(200));
                    sender.send_blocking("heard")
                });
                while let Some(text) = heard.recv().await {
                    name.set(text.to_owned());
                    println!("{text}");
                }
            });
        });
    }

    /// Writes the window's size and state where they changed, once `F11` was pressed.
    fn tell_window(&mut self, window: &Window) {
        let now = (window.size(), window.fullscreen());
        if self.seen.replace(now) != Some(now) && self.filling_asked {
            let ([width, height], filling) = now;
            let state = if filling {
                "filling the display"
            } else {
                "windowed"
            };
            println!("window {width}x{height} {state}");
        }
    }

    /// What the windows show.
    fn shown(&self) -> Shown {
        self.shown.expect("the host starts it before all else")
    }
}

/// Where the middle of the element at `path` lies in its window's image, in pixels, and whether it
/// takes the person's input, as the last frame laid it out; `nowhere` where no such element shows.
fn place(ui: &Ui, path: &str) -> String {
    let found = ui
        .element_by_path(path)
        .and_then(|element| Some((ui.rect(element)?, ui.meaning_of(element)?)))
        // Added since the last frame, it lies nowhere yet.
        .filter(|(rect, _)| rect.width > 0.0 && rect.height > 0.0);
    let Some((rect, meaning)) = found else {
        return "nowhere".to_owned();
    };
    let taken = if meaning.state.shows_disabled() {
        "disabled"
    } else {
        "enabled"
    };
    format!(
        "at {:.0} {:.0} {taken}",
        rect.x + rect.width / 2.0,
        rect.y + rect.height / 2.0
    )
}

/// Cloaks the window of this thread, or shows it again, as Windows does to a window on another
/// virtual desktop: whether Windows took it.
#[cfg(windows)]
#[expect(unsafe_code, reason = "Win32's calls, through windows-sys")]
fn cloak(cloaks: bool) -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_OWNER, GetWindow, IsWindowVisible,
    };
    use windows_sys::core::BOOL;

    /// Keeps the first window shown that no other window owns, and stops: the host's, not the
    /// hidden windows of the input method that Windows gives the same thread, which it owns.
    unsafe extern "system" fn host_window(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: a window that Windows names, live during the enumeration.
        let owned = unsafe { !GetWindow(window, GW_OWNER).is_null() };
        // SAFETY: as above.
        if owned || unsafe { IsWindowVisible(window) } == 0 {
            return 1;
        }
        // SAFETY: the value that `cloak` gives, live during the enumeration.
        unsafe { *(found as *mut HWND) = window };
        0
    }

    let mut window: HWND = std::ptr::null_mut();
    // SAFETY: a callback that writes the value given, which lives during the call.
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(host_window),
            std::ptr::addr_of_mut!(window) as LPARAM,
        );
    }
    if window.is_null() {
        return false;
    }
    let value = BOOL::from(cloaks);
    // SAFETY: the program's own window, and a value of the attribute's size.
    let set = unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_CLOAK as u32,
            std::ptr::addr_of!(value).cast(),
            size_of::<BOOL>() as u32,
        )
    };
    set == 0
}

/// The settings of its first window.
pub fn window() -> WindowSettings {
    WindowSettings::new("uwui application", NAME)
        .version(env!("CARGO_PKG_VERSION"))
        .size(720, 480)
        .min_size(480, 320)
}

fn main() {
    if cfg!(debug_assertions) {
        // The first of the process: none can have been set before.
        let messages = std::env::var_os("APPLICATION_MESSAGES").is_some();
        let _ = tracing::subscriber::set_global_default(told::Told { messages });
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // Before the look, which reads the system's fonts: another start opens nothing.
    let once = arguments.first().is_some_and(|first| first == "--once");
    let claimed = once.then(|| once::claim(NAME));
    let mut application = Application::default();
    let mut given = arguments.iter().map(String::as_str);
    while let Some(argument) = given.next() {
        match (
            argument,
            argument.eq("--panic-in").then(|| given.next()).flatten(),
        ) {
            ("--commands", _) => application.commands = Commands::Asked,
            ("--full-screen", _) => application.opens_full_screen = true,
            (_, Some(call @ ("start" | "stop"))) => application.panic_in = Some(call.to_owned()),
            ("--once", _) => {}
            (name, _) if once && !name.starts_with("--") => {}
            _ => {
                eprintln!(
                    "usage: application [--once] [--commands] [--full-screen] [--panic-in start|stop] [names, with --once]"
                );
                std::process::exit(2);
            }
        }
    }
    let look = look::look();
    match claimed {
        Some((system, starts)) => {
            application.starts = starts;
            uwui_desktop::run_on(system, look, window(), application)
        }
        None => uwui_desktop::run(look, window(), application),
    }
}
