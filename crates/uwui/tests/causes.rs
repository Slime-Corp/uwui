//! Who caused what: the person, the program or an agent, carried by signals, memos, tasks, timers and
//! messages from an act to what it changes, so that nothing that an agent caused falls under the person's
//! next key (`docs/rules/agent-acts.md`).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::host::{Event, Input, Person as _, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, NamedKey};
use uwui::signals::{Memo, Signal, SignalList, cause, effect, untracked};
use uwui::style::{Dimension, StyleBuilder};
use uwui::tasks::{channel, latest, sleep, spawn};
use uwui::text::Fonts;
use uwui::time::{EventTime, FrameShown, Instant};
use uwui::tree::{Along, Children, Element, ElementId, Layer, Place, RootSettings, Side, Ui};

const PERSON: Origin = Origin::Person;
const PROGRAM: Origin = Origin::Program;
const AGENT: Origin = Origin::Agent(7);
const FRAME: Duration = Duration::from_millis(16);
const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);

/// What the dialog that an agent caused gives: no focus, and nothing under the person's next Enter.
const NOTHING: (bool, usize) = (false, 0);
/// What the person's, or the program's, gives.
const THEIRS: (bool, usize) = (true, 1);

fn sized(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(100.0))
        .height(Dimension::Pixels(40.0))
        .shrink(0.0)
}

fn button(label: &str) -> Element {
    Element::button(label).style(sized)
}

struct App {
    ui: Ui,
    at: Instant,
}

impl App {
    fn new(view: impl FnOnce(&mut Children<'_>)) -> Self {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([800, 600], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        ui.view(root, view);
        let at = Instant::ZERO + SECOND;
        let mut app = Self { ui, at };
        app.after(Duration::ZERO);
        app
    }

    /// A frame `later` than the last.
    fn after(&mut self, later: Duration) {
        self.at += later;
        self.ui
            .set_frame_shown(TargetId::MAIN, FrameShown::simulated(self.at));
        self.ui.frame(TargetId::MAIN);
    }

    fn id(&self, path: &str) -> ElementId {
        let found = self.ui.element_by_path(path);
        found.unwrap_or_else(|| panic!("no element at {path}"))
    }

    fn press(&mut self, by: Origin, path: &str) {
        let press = Action::new(Some(self.id(path)), ActionKind::Press, by);
        self.ui.act(press);
    }

    /// `write`, done by `by` outside any handler.
    fn caused_by<R>(&mut self, by: Origin, write: impl FnOnce() -> R) -> R {
        self.ui.as_origin(by, |_| write())
    }

    fn signal<T: 'static>(&self, value: T) -> Signal<T> {
        self.ui.in_scope(|| Signal::new(value))
    }

    /// Whether the dialog has the focus, and how many times the person's next Enter presses *Send*.
    fn next_key(&mut self) -> (bool, usize) {
        let send = self.id("dialog/send");
        let focused = self.ui.focus() == Some(send);
        self.ui.take_actions();
        self.ui.key(&key(Key::Named(NamedKey::Enter), None));
        let pressed = self.ui.take_actions().into_iter();
        let pressed = pressed
            .filter(|action| (action.element, &action.kind) == (Some(send), &ActionKind::Press));
        (focused, pressed.count())
    }
}

fn key(logical: Key, text: Option<&str>) -> KeyEvent {
    KeyEvent::new(KeyCode::Unidentified, logical, ButtonState::Pressed)
        .text(text.map(str::to_owned))
}

fn typed(ui: &mut Ui, text: &str) {
    ui.key(&key(Key::Character(text.to_owned()), Some(text)));
}

fn open_dialog(ui: &mut Ui) {
    let settings = RootSettings::on(TargetId::MAIN).modal();
    let dialog = ui.add_root("dialog", settings, |s| s);
    ui.view(dialog, |children| {
        children.add("send", button("Send"), |_| {});
    });
}

/// An effect that opens a modal dialog of one button, *Send*, once `open` is set.
#[track_caller]
fn dialog(open: Signal<bool>) {
    effect(move |ui| {
        if open.get() {
            open_dialog(ui);
        }
    });
}

/// An interface of a button *Share* that does `press`, and the dialog that the signal given it opens.
fn sharing(press: impl Fn(Signal<bool>) + 'static) -> App {
    App::new(|children| {
        let open = Signal::new(false);
        dialog(open);
        let share = button("Share").on_press(move |_| press(open));
        children.add("share", share, |_| {});
    })
}

/// An interface that opens the dialog once the signal given is set.
fn with_dialog() -> (App, Signal<bool>) {
    let app = App::new(|_| {});
    let open = app.signal(false);
    app.ui.in_scope(|| dialog(open));
    (app, open)
}

// Each change has a cause.

/// The interfaces where a press of *Share* opens the dialog, by what stands between the two.
fn ways() -> Vec<(&'static str, App)> {
    let memo = App::new(|children| {
        let asked = Signal::new(0);
        let doubled = Memo::new(move || asked.get() * 2);
        effect(move |ui| {
            if doubled.get() > 0 {
                open_dialog(ui);
            }
        });
        let share = button("Share").on_press(move |_| asked.set(1));
        children.add("share", share, |_| {});
    });
    let message = App::new(|children| {
        let open = Signal::new(false);
        dialog(open);
        let (sender, receiver) = channel::<()>(4);
        spawn(async move {
            while receiver.recv().await.is_some() {
                open.set(true);
            }
        });
        let share = button("Share").on_press(move |_| sender.try_send(()).expect("room"));
        children.add("share", share, |_| {});
    });
    let thread = App::new(|children| {
        let open = Signal::new(false);
        dialog(open);
        let (sender, receiver) = latest::<bool>();
        spawn(async move { receiver.each(|asked| open.set(asked)).await });
        let share = button("Share").on_press(move |_| {
            let sender = sender.clone();
            let sent = std::thread::spawn(move || sender.send(true).is_ok());
            assert!(sent.join().expect("no panic"));
        });
        children.add("share", share, |_| {});
    });
    let builder = App::new(|children| {
        let open = Signal::new(false);
        children.live("part", Element::container(), move |part| {
            if open.get() {
                let ready = part.once("ready", || Signal::new(true));
                part.once("dialog", || dialog(ready));
            }
        });
        let share = button("Share").on_press(move |_| open.set(true));
        children.add("share", share, |_| {});
    });
    vec![
        ("a signal", sharing(|open| open.set(true))),
        ("a memo", memo),
        (
            "a task",
            sharing(|open| spawn(async move { open.set(true) })),
        ),
        (
            "a timer",
            sharing(|open| {
                spawn(async move {
                    sleep(Duration::from_millis(50)).await;
                    open.set(true);
                });
            }),
        ),
        ("a message", message),
        ("a thread", thread),
        ("a builder", builder),
    ]
}

#[test]
fn a_dialog_that_an_agent_opened_takes_no_focus_whatever_woke_it() {
    for (way, mut app) in ways() {
        app.press(AGENT, "main/share");
        for _ in 0..4 {
            app.after(Duration::from_millis(300));
        }
        assert_eq!(app.next_key(), NOTHING, "by {way}");
        app.after(FRAME);
        assert_ne!(
            app.ui.focus(),
            Some(app.id("dialog/send")),
            "by {way}, after a key"
        );
    }
}

#[test]
fn a_dialog_that_the_person_opened_takes_the_focus_whatever_woke_it() {
    for (way, mut app) in ways() {
        app.ui.set_focus(Some(app.id("main/share")));
        app.ui.key(&key(Key::Named(NamedKey::Enter), None));
        for _ in 0..4 {
            app.after(Duration::from_millis(300));
        }
        assert_eq!(app.next_key(), THEIRS, "by {way}");
    }
}

/// What a log of the causes under which an effect ran.
type Seen = Rc<RefCell<Vec<Origin>>>;

/// An effect that reads each of `signals`, and logs under which cause.
fn watching<const N: usize>(app: &mut App, signals: [Signal<i32>; N]) -> Seen {
    let seen = Seen::default();
    let log = Rc::clone(&seen);
    app.ui.in_scope(|| {
        effect(move |_| {
            for signal in signals {
                signal.get();
            }
            log.borrow_mut().push(cause());
        });
    });
    app.after(Duration::ZERO);
    seen.take();
    seen
}

#[test]
fn what_several_woke_takes_the_least_trusted_cause() {
    for (first, second, least) in [
        (PERSON, AGENT, AGENT),
        (AGENT, PERSON, AGENT),
        (PROGRAM, AGENT, AGENT),
        (PERSON, PROGRAM, PROGRAM),
        (PERSON, PERSON, PERSON),
    ] {
        let mut app = App::new(|_| {});
        let signals = [app.signal(0), app.signal(0)];
        let seen = watching(&mut app, signals);
        for (signal, by) in signals.into_iter().zip([first, second]) {
            app.caused_by(by, || signal.set(1));
        }
        app.after(Duration::ZERO);
        app.caused_by(PERSON, || signals[0].set(2));
        app.after(Duration::ZERO);
        let expected = [least, PERSON];
        assert_eq!(*seen.borrow(), expected, "{first:?} then {second:?}");
    }
}

/// An effect that the person's change woke, and that then reads what an agent wrote meanwhile, followed no
/// change of the agent's.
#[test]
fn what_an_agent_took_away_wakes_its_readers_in_its_name() {
    for (by, expected) in [(AGENT, NOTHING), (PERSON, THEIRS)] {
        let mut app = App::new(|_| {});
        let part = (app.ui).add_root("part", RootSettings::on(TargetId::MAIN), |s| s);
        let there = Rc::new(Cell::new(None));
        let given = Rc::clone(&there);
        app.ui.view(part, move |_| given.set(Some(Signal::new(0))));
        app.after(FRAME);
        let there = there.get().expect("viewed");
        app.ui.in_scope(|| {
            effect(move |ui| {
                if there.try_get().is_none() {
                    open_dialog(ui);
                }
            });
        });
        app.after(FRAME);
        app.ui.as_origin(by, |ui| ui.remove(part));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "removed by {by:?}");
    }
}

#[test]
fn what_reads_an_agent_s_write_for_the_first_time_is_the_agent_s() {
    let mut app = App::new(|_| {});
    let (persons, agents) = (app.signal(0), app.signal(0));
    let seen = Rc::new(Cell::new(PERSON));
    let told = Rc::clone(&seen);
    app.ui.in_scope(|| {
        effect(move |_| {
            if persons.get() > 0 {
                agents.get();
            }
            told.set(cause());
        });
    });
    app.after(Duration::ZERO);
    app.caused_by(AGENT, || agents.set(1));
    app.caused_by(PERSON, || persons.set(1));
    app.after(Duration::ZERO);
    assert_eq!(seen.get(), AGENT);
}

#[test]
fn what_each_pressed_in_one_frame_stays_theirs() {
    let pressed = Rc::new(Cell::new(None));
    let given = Rc::clone(&pressed);
    let mut app = App::new(move |children| {
        let pressed = Signal::new(0);
        given.set(Some(pressed));
        let share = button("Share").on_press(move |_| pressed.update(|times| *times += 1));
        children.add("share", share, |_| {});
    });
    let seen = watching(&mut app, [pressed.get().expect("made")]);
    let presses = [PROGRAM, AGENT, PERSON, AGENT, PERSON];
    for by in presses {
        app.press(by, "main/share");
    }
    app.after(Duration::ZERO);
    assert_eq!(*seen.borrow(), presses);
}

/// As many as may wait, from several in turn, are no handler that goes on without an end.
#[test]
fn many_presses_by_each_in_turn_are_all_told() {
    let count = Rc::new(Cell::new(0));
    let counted = Rc::clone(&count);
    let mut app = App::new(move |children| {
        let pressed = Signal::new(0);
        let label = Element::label(move || pressed.get().to_string());
        children.add("label", label, |_| {});
        let share = button("Share").on_press(move |_| {
            counted.set(counted.get() + 1);
            pressed.update(|times| *times += 1);
        });
        children.add("share", share, |_| {});
    });
    for _ in 0..500 {
        app.press(AGENT, "main/share");
        app.press(PERSON, "main/share");
    }
    app.ui.take_actions();
    assert_eq!(count.get(), 1000);
}

/// A program that takes its actions before anything settled hears each handler's under its own cause.
#[test]
fn handlers_run_as_the_program_takes_its_actions_keep_their_causes() {
    let mut app = sharing(|open| open.set(true));
    let own = app.signal(0);
    let seen = watching(&mut app, [own]);
    app.caused_by(PROGRAM, || own.set(1));
    app.press(PERSON, "main/share");
    app.ui.take_actions();
    app.after(FRAME);
    assert_eq!(*seen.borrow(), [PROGRAM]);
    assert_eq!(app.next_key(), THEIRS);
}

#[test]
fn an_effect_made_in_an_agent_s_name_stays_the_agent_s_as_the_program_wakes_it() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let loaded = Rc::new(Cell::new(None));
        let given = Rc::clone(&loaded);
        let mut app = App::new(move |children| {
            let loaded = Signal::new(false);
            given.set(Some(loaded));
            let share = button("Share").on_press(move |_| dialog(loaded));
            children.add("share", share, |_| {});
        });
        let loaded: Signal<bool> = loaded.get().expect("made");
        app.press(by, "main/share");
        app.after(FRAME);
        app.after(SECOND);
        app.caused_by(PROGRAM, || loaded.set(true));
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "{by:?}");
    }
}

#[test]
fn an_effect_that_an_agent_makes_first_runs_as_the_agent_s() {
    let mut app = App::new(|_| {});
    let open = app.signal(true);
    app.after(MINUTE);
    app.ui.as_origin(AGENT, |ui| ui.in_scope(|| dialog(open)));
    app.after(FRAME);
    assert_eq!(app.next_key(), NOTHING);
}

/// What the person's act in an agent's name would be, an agent's press does not become.
#[test]
fn a_handler_passes_no_agent_s_press_on_as_the_person_s() {
    let mut app = App::new(|children| {
        let pass_on = button("Share").on_press(|ui| {
            let other = ui.element_by_path("main/other");
            ui.act(Action::new(other, ActionKind::Press, PERSON));
            ui.as_origin(PERSON, |ui| {
                ui.act(Action::new(other, ActionKind::Press, PERSON));
            });
        });
        children.add("share", pass_on, |_| {});
        children.add("other", button("Other"), |_| {});
    });
    app.press(AGENT, "main/share");
    let origins: Vec<Origin> = app
        .ui
        .take_actions()
        .iter()
        .map(|each| each.origin)
        .collect();
    assert_eq!(origins, [AGENT, AGENT]);
}

/// What runs within a call meets an agent's value: what made the call goes on with it.
#[test]
fn what_a_call_within_met_is_met_by_who_made_it() {
    type Way = fn(&mut Ui, Signal<bool>) -> bool;
    let ways: [(&str, Way); 4] = [
        ("read in place", |_, asked| asked.get()),
        ("untracked", |_, asked| untracked(|| asked.get())),
        ("as_origin", |ui, asked| {
            ui.as_origin(PROGRAM, |_| asked.get())
        }),
        ("in_scope", |ui, asked| ui.in_scope(|| asked.get())),
    ];
    for (name, way) in ways {
        let mut app = App::new(|_| {});
        let (tick, asked) = (app.signal(0), app.signal(false));
        let seen = Rc::new(Cell::new(PERSON));
        let told = Rc::clone(&seen);
        app.ui.in_scope(|| {
            effect(move |ui| {
                tick.get();
                way(ui, asked);
                told.set(cause());
            });
        });
        app.caused_by(AGENT, || asked.set(true));
        app.after(FRAME);
        app.after(MINUTE);
        app.caused_by(PROGRAM, || tick.set(1));
        app.after(FRAME);
        assert_eq!(seen.get(), AGENT, "{name}");
    }
}

// What a host builds of itself.

#[test]
fn a_dialog_built_by_a_host_s_plain_code_is_whose_press_asked_it() {
    let other = TargetId(1);
    for another_window in [false, true] {
        for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            let mut app = App::new(|children| {
                children.add("share", button("Share"), |_| {});
            });
            let size = TargetSize::new([200, 200], 1.0).expect("a size");
            app.ui.set_target_size(other, size);
            app.ui.add_root("other", RootSettings::on(other), |s| s);
            app.press(by, "main/share");
            assert_eq!(app.ui.take_actions().len(), 1);
            if another_window {
                app.ui.frame(other);
            }
            open_dialog(&mut app.ui);
            app.after(FRAME);
            assert_eq!(app.next_key(), expected, "{by:?}, {another_window}");
        }
    }
}

/// What an agent did is over once a frame showed it and the program took what came since.
#[test]
fn a_dialog_built_by_a_host_long_after_an_agent_s_act_is_the_person_s() {
    let mut app = App::new(|children| {
        children.add("share", button("Share"), |_| {});
    });
    app.press(AGENT, "main/share");
    app.ui.take_actions();
    app.after(FRAME);
    app.press(PERSON, "main/share");
    app.ui.take_actions();
    open_dialog(&mut app.ui);
    app.after(FRAME);
    assert_eq!(app.next_key(), THEIRS);
}

// A value stays an agent's until someone else writes it.

/// What opens the dialog a minute after `by` wrote, and what the person's next key finds.
fn a_minute_after(by: Origin, act: impl FnOnce(&mut App, Signal<bool>)) -> (bool, usize) {
    let (mut app, open) = with_dialog();
    let asked = app.signal(false);
    app.caused_by(by, || asked.set(true));
    app.after(FRAME);
    app.after(MINUTE);
    act(&mut app, asked);
    app.caused_by(PROGRAM, || {
        if asked.get() {
            open.set(true);
        }
    });
    app.after(FRAME);
    app.next_key()
}

#[test]
fn what_the_program_does_on_an_agent_s_value_is_the_agent_s_however_late() {
    assert_eq!(a_minute_after(AGENT, |_, _| {}), NOTHING);
    assert_eq!(a_minute_after(PERSON, |_, _| {}), THEIRS);
    assert_eq!(a_minute_after(PROGRAM, |_, _| {}), THEIRS);
}

#[test]
fn a_value_written_again_is_its_last_writer_s_though_it_is_the_same() {
    let again = |by| {
        move |app: &mut App, asked: Signal<bool>| {
            app.caused_by(by, || asked.set(true));
            app.after(FRAME);
        }
    };
    assert_eq!(a_minute_after(AGENT, again(PERSON)), THEIRS);
    assert_eq!(a_minute_after(AGENT, again(PROGRAM)), THEIRS);
    // An agent makes nothing worse by saying what is there.
    assert_eq!(a_minute_after(PERSON, again(AGENT)), THEIRS);
}

#[test]
fn an_agent_s_value_read_through_a_memo_by_the_program_s_timer() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog();
        let asked = app.signal(0);
        app.ui.in_scope(|| {
            let twice = Memo::new(move || asked.get() * 2);
            spawn(async move {
                while twice.get() == 0 {
                    sleep(SECOND).await;
                }
                open.set(true);
            });
        });
        app.after(FRAME);
        app.caused_by(by, || asked.set(1));
        for _ in 0..3 {
            app.after(SECOND);
        }
        assert_eq!(app.next_key(), expected, "{by:?}");
    }
}

/// A signal made of what an agent wrote, as a composed widget makes its own.
#[test]
fn a_signal_made_in_an_agent_s_name_and_read_by_the_program_later() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog();
        let (asked, tick) = (app.signal(false), app.signal(0));
        app.ui.in_scope(|| {
            effect(move |_| {
                let mine = Signal::new(asked.get());
                effect(move |_| {
                    if tick.get() > 0 && mine.get() {
                        open.set(true);
                    }
                });
            });
        });
        app.after(FRAME);
        app.caused_by(by, || asked.set(true));
        app.after(FRAME);
        app.after(MINUTE);
        app.caused_by(PROGRAM, || tick.set(1));
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "{by:?}");
    }
}

/// [`Signal::update`] gives the value to be read, and marks it.
#[test]
fn what_the_program_s_timer_takes_from_a_queue_that_an_agent_filled() {
    for (by, expected) in [(PROGRAM, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog();
        let queue = app.signal(VecDeque::<&str>::new());
        app.ui.in_scope(|| {
            spawn(async move {
                loop {
                    sleep(SECOND).await;
                    let mut next = None;
                    queue.update(|queue| next = queue.pop_front());
                    if next.is_some() {
                        open.set(true);
                    }
                }
            });
        });
        app.after(FRAME);
        app.caused_by(by, || queue.update(|queue| queue.push_back("send?")));
        for _ in 0..3 {
            app.after(SECOND);
        }
        assert_eq!(app.next_key(), expected, "{by:?}");
    }
}

#[test]
fn what_the_program_adds_to_a_value_leaves_an_agent_s_part_the_agent_s() {
    let (mut app, open) = with_dialog();
    let notes = app.signal(Vec::<&str>::new());
    app.caused_by(AGENT, || notes.update(|notes| notes.push("send?")));
    app.after(FRAME);
    app.caused_by(PROGRAM, || notes.update(|notes| notes.push("saved")));
    app.after(FRAME);
    app.caused_by(PROGRAM, || {
        if notes.with(|notes| notes.contains(&"send?")) {
            open.set(true);
        }
    });
    app.after(FRAME);
    assert_eq!(app.next_key(), NOTHING);
}

/// In a [`SignalList`], each entry is its writer's, and the order the least trusted's.
#[test]
fn each_entry_of_a_list_is_its_writer_s() {
    type Notes = SignalList<u32, &'static str>;
    type Way = fn(Notes);
    let mut app = App::new(|_| {});
    let notes: Notes = app.ui.in_scope(|| SignalList::new([(0, "the program's")]));
    app.caused_by(PERSON, || notes.push(3, "the person's"));
    app.caused_by(AGENT, || notes.insert(1, 1, "the agent's"));
    app.caused_by(PROGRAM, || notes.push(2, "the program's"));
    let own: [Way; 5] = [
        |notes| assert!(notes.get(&0).is_some()),
        |notes| assert!(notes.get(&2).is_some()),
        |notes| assert!(notes.get(&3).is_some()),
        |notes| assert!(notes.set(&2, "again")),
        |notes| assert!(notes.move_to(&2, 0)),
    ];
    let after = |app: &mut App, way: Way| {
        app.ui.as_origin(PROGRAM, |ui| {
            ui.in_scope(|| {
                way(notes);
                cause()
            })
        })
    };
    for (at, way) in own.into_iter().enumerate() {
        assert_eq!(after(&mut app, way), PROGRAM, "its own, {at}");
    }
    let agents: [Way; 4] = [
        |notes| assert!(notes.get(&1).is_some()),
        |notes| assert!(notes.update(&1, |_| ()).is_some()),
        |notes| assert!(notes.key_at(1).is_some()),
        |notes| assert_eq!(notes.remove(&1), Some("the agent's")),
    ];
    for (at, way) in agents.into_iter().enumerate() {
        assert_eq!(after(&mut app, way), AGENT, "the agent's, {at}");
    }
}

#[test]
fn a_list_given_whole_again_keeps_an_agent_s_part_only_for_the_agent() {
    let mut app = App::new(|_| {});
    let read = |app: &mut App, notes: SignalList<u32, &'static str>| {
        app.ui.as_origin(PROGRAM, |ui| {
            ui.in_scope(|| {
                assert_eq!(notes.get(&0), Some("a"));
                cause()
            })
        })
    };
    let notes = app.ui.in_scope(|| SignalList::new([]));
    app.caused_by(AGENT, || notes.replace([(0, "a")]));
    assert_eq!(read(&mut app, notes), AGENT);
    app.caused_by(PROGRAM, || notes.replace([(0, "a")]));
    assert_eq!(read(&mut app, notes), PROGRAM);
    app.caused_by(AGENT, || notes.replace([(0, "a"), (1, "b")]));
    assert_eq!(read(&mut app, notes), PROGRAM);
}

/// What the program shows of an agent's text makes nothing else an agent's.
#[test]
fn the_program_s_own_dialog_takes_the_focus_though_a_label_shows_an_agent_s_value() {
    let title = Rc::new(Cell::new(None));
    let given = Rc::clone(&title);
    let mut app = App::new(move |children| {
        let title = Signal::new(String::new());
        given.set(Some(title));
        children.add("title", Element::label(move || title.get()), |_| {});
    });
    let title: Signal<String> = title.get().expect("made");
    let open = app.signal(false);
    app.ui.in_scope(|| dialog(open));
    app.caused_by(AGENT, || title.set("an agent's".to_owned()));
    app.after(FRAME);
    app.after(MINUTE);
    app.caused_by(PROGRAM, || open.set(true));
    app.after(FRAME);
    assert_eq!(app.next_key(), THEIRS);
}

// Tasks.

/// A loop that looks at a value each second, which the person started.
#[test]
fn an_agent_s_value_read_by_a_task_that_the_person_started_before() {
    for starts in [PROGRAM, PERSON] {
        let asked = Rc::new(Cell::new(None));
        let given = Rc::clone(&asked);
        let mut app = sharing(move |open| {
            let asked = Signal::new(false);
            given.set(Some(asked));
            spawn(async move {
                while !asked.get() {
                    sleep(SECOND).await;
                }
                open.set(true);
            });
        });
        app.press(starts, "main/share");
        for _ in 0..60 {
            app.after(SECOND);
        }
        let asked: Signal<bool> = asked.get().expect("made");
        app.caused_by(AGENT, || asked.set(true));
        for _ in 0..3 {
            app.after(SECOND);
        }
        assert_eq!(app.next_key(), NOTHING, "started by {starts:?}");
    }
}

/// What the person asked of what an agent wrote before is theirs, however slow; read through a memo that
/// nothing worked out before, too.
#[test]
fn a_dialog_that_the_person_asked_by_a_slow_task_on_what_an_agent_wrote_before() {
    for through_a_memo in [false, true] {
        let title = Rc::new(Cell::new(None));
        let given = Rc::clone(&title);
        let mut app = App::new(move |children| {
            let (open, title) = (Signal::new(false), Signal::new(String::new()));
            given.set(Some(title));
            dialog(open);
            let long = Memo::new(move || !title.get().is_empty());
            let share = button("Share").on_press(move |_| {
                spawn(async move {
                    sleep(Duration::from_millis(300)).await;
                    let there = if through_a_memo {
                        long.get()
                    } else {
                        !title.get().is_empty()
                    };
                    open.set(there);
                });
            });
            children.add("share", share, |_| {});
        });
        let title: Signal<String> = title.get().expect("made");
        app.caused_by(AGENT, || title.set("a document".to_owned()));
        app.after(MINUTE);
        app.press(PERSON, "main/share");
        for _ in 0..3 {
            app.after(Duration::from_millis(200));
        }
        assert_eq!(app.next_key(), THEIRS, "{through_a_memo}");
    }
}

#[test]
fn a_task_that_an_agent_s_message_reached_stays_the_agent_s() {
    let (mut app, open) = with_dialog();
    let sender = app.ui.in_scope(|| {
        let (sender, receiver) = channel::<()>(4);
        spawn(async move {
            receiver.recv().await;
            sleep(Duration::from_millis(50)).await;
            open.set(true);
        });
        sender
    });
    app.after(FRAME);
    app.ui.as_origin(AGENT, |ui| {
        ui.in_scope(|| sender.try_send(()).expect("room"));
    });
    app.after(FRAME);
    app.after(Duration::from_millis(100));
    assert_eq!(app.next_key(), NOTHING);
}

/// A task that hears an agent and the program, each message by `each`, keeps neither's cause.
#[test]
fn a_message_handled_apart_leaves_its_task_as_trusted_as_before() {
    let mut app = App::new(|_| {});
    let seen = Seen::default();
    let told = Rc::clone(&seen);
    let sender = app.ui.in_scope(|| {
        let (sender, receiver) = channel::<Origin>(4);
        spawn(async move {
            receiver
                .each(|by| {
                    assert_eq!(cause(), by);
                    told.borrow_mut().push(by);
                })
                .await;
        });
        sender
    });
    for by in [AGENT, PROGRAM, Origin::Agent(8), PROGRAM] {
        app.ui.as_origin(by, |ui| {
            ui.in_scope(|| sender.try_send(by).expect("room"));
        });
        app.after(FRAME);
    }
    assert_eq!(*seen.borrow(), [AGENT, PROGRAM, Origin::Agent(8), PROGRAM]);
}

// Beside what the person is typing.

/// An interface of a field, of *Share* that opens the dialog a second later, the field focused.
fn typing_app() -> App {
    let mut app = App::new(|children| {
        let open = Signal::new(false);
        dialog(open);
        children.add("field", Element::text_field("").style(sized), |_| {});
        let share = button("Share").on_press(move |_| {
            spawn(async move {
                sleep(SECOND).await;
                open.set(true);
            });
        });
        children.add("share", share, |_| {});
    });
    app.ui.set_focus(Some(app.id("main/field")));
    app
}

#[test]
fn what_comes_once_the_person_types_again_takes_the_field_from_no_one() {
    let mut app = typing_app();
    app.press(PERSON, "main/share");
    app.after(FRAME);
    typed(&mut app.ui, "a");
    app.after(SECOND);
    assert!(app.ui.element_by_path("dialog/send").is_some());
    assert_eq!(app.ui.focus(), Some(app.id("main/field")));
    // Its other side: nothing typed since, the dialog that they asked for is under their hand.
    let mut app = typing_app();
    typed(&mut app.ui, "a");
    app.press(PERSON, "main/share");
    app.after(FRAME);
    app.after(SECOND);
    assert_eq!(app.next_key(), THEIRS);
}

#[test]
fn what_was_typed_in_a_field_that_goes_is_told_as_the_person_s() {
    for by in [PROGRAM, AGENT] {
        let shown = Rc::new(Cell::new(None));
        let given = Rc::clone(&shown);
        let mut app = App::new(move |children| {
            let shown = Signal::new(true);
            given.set(Some(shown));
            children.live("part", Element::container(), move |part| {
                if shown.get() {
                    part.add("field", Element::text_field("").style(sized), |_| {});
                }
            });
        });
        app.ui.set_focus(Some(app.id("main/part/field")));
        typed(&mut app.ui, "a");
        app.ui.take_actions();
        let shown: Signal<bool> = shown.get().expect("made");
        app.caused_by(by, || shown.set(false));
        app.after(FRAME);
        let told: Vec<_> = app
            .ui
            .take_actions()
            .into_iter()
            .map(|action| (action.kind, action.origin))
            .collect();
        let committed = ActionKind::Committed(FieldValue::Text("a".to_owned()));
        assert_eq!(told, [(committed, PERSON)], "removed by {by:?}");
    }
}

/// The clipboard's answer comes a frame later: it is whose act asked it.
#[test]
fn a_clipboard_s_text_is_whose_act_asked_it() {
    for by in [PERSON, PROGRAM, AGENT] {
        let mut app = App::new(|children| {
            let paste = button("Paste").on_press(|ui| {
                ui.read_clipboard();
            });
            children.add("paste", paste, |_| {});
        });
        app.press(by, "main/paste");
        app.after(FRAME);
        let reads = app.ui.outputs(TargetId::MAIN).clipboard_reads;
        assert_eq!(reads.len(), 1);
        let answer = Input::ClipboardText {
            read: reads[0],
            text: Some("text"),
        };
        let time = EventTime::received(app.at);
        let _ = app.ui.event(Event::new(TargetId::MAIN, time, answer));
        let origins: Vec<_> = app
            .ui
            .take_actions()
            .iter()
            .map(|each| each.origin)
            .collect();
        assert_eq!(origins, [by]);
    }
}

// What an agent caused takes no focus.

/// A menu opened beside what it presses, a list to choose from, a color well: none of what an agent opens
/// falls under the person's next key.
#[test]
fn nothing_that_an_agent_opens_takes_the_focus() {
    let opened = |by: Origin, path: &str| {
        let mut app = App::new(|children| {
            let choice = Element::choice(["One", "Two"], 0).style(sized);
            children.add("choice", choice, |_| {});
            let menu = button("Menu").on_press(|ui| {
                let element = ui.element_by_path("main/menu").expect("there");
                let place = Place::Beside {
                    element,
                    side: Side::Below,
                    along: Along::Start,
                };
                let layer = ui.open_layer("opened", Layer::new(place).dismiss(), |s| s);
                ui.view(layer, |children| {
                    children.add("send", button("Send"), |_| {});
                });
            });
            children.add("menu", menu, |_| {});
        });
        app.press(by, path);
        app.after(FRAME);
        app.ui.focus().is_some()
    };
    for path in ["main/choice", "main/menu"] {
        assert!(!opened(AGENT, path), "{path}, by an agent");
        assert!(opened(PERSON, path), "{path}, by the person");
    }
}

/// An agent moves the focus by asking it of an element.
#[test]
fn an_agent_gives_the_focus_to_the_element_that_it_names() {
    let mut app = App::new(|children| {
        children.add("share", button("Share"), |_| {});
    });
    let share = app.id("main/share");
    app.ui.as_origin(AGENT, |ui| ui.set_focus(Some(share)));
    assert_eq!(app.ui.focus(), Some(share));
    assert_eq!(app.ui.focus_given_by(), AGENT);
}

// What stays open, and what the honest pay, both accepted by the owner.

/// The view that shows what an agent asked is opened later, by the person's press on its tab.
#[test]
fn limit_an_agent_s_old_value_read_by_a_view_that_the_person_opens_is_the_person_s() {
    let asked = Rc::new(Cell::new(None));
    let given = Rc::clone(&asked);
    let mut app = App::new(move |children| {
        let asked = Signal::new(false);
        given.set(Some(asked));
        let share = button("Share").on_press(move |_| dialog(asked));
        children.add("share", share, |_| {});
    });
    let asked: Signal<bool> = asked.get().expect("made");
    app.caused_by(AGENT, || asked.set(true));
    app.after(MINUTE);
    app.press(PERSON, "main/share");
    app.after(FRAME);
    assert_eq!(app.next_key(), THEIRS);
}

#[test]
fn limit_a_line_that_the_person_ticks_makes_the_agent_s_whole_value_theirs() {
    let mut app = App::new(|_| {});
    let lines = app.signal(vec![("send?", false)]);
    app.caused_by(AGENT, || {
        lines.update(|lines| lines.push(("erase?", false)))
    });
    app.caused_by(PERSON, || lines.update(|lines| lines[0].1 = true));
    let read = app.ui.as_origin(PROGRAM, |ui| {
        ui.in_scope(|| {
            lines.with(Vec::len);
            cause()
        })
    });
    assert_eq!(read, PROGRAM);
}

#[test]
fn limit_a_task_that_read_an_agent_s_value_stays_the_agent_s() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog();
        let count = app.signal(0);
        app.ui.in_scope(|| {
            spawn(async move {
                while count.get() < 2 {
                    sleep(SECOND).await;
                }
                open.set(true);
            });
        });
        app.after(FRAME);
        app.caused_by(by, || count.set(1));
        for _ in 0..3 {
            app.after(SECOND);
        }
        app.caused_by(PERSON, || count.set(2));
        for _ in 0..3 {
            app.after(SECOND);
        }
        assert_eq!(app.next_key(), expected, "first by {by:?}");
    }
}

#[test]
fn limit_what_the_program_copies_in_a_frame_where_an_agent_wrote_is_the_agent_s() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (mut app, open) = with_dialog();
        let [own, other, own_copy, other_copy] = [(); 4].map(|()| app.signal(false));
        app.ui.in_scope(|| {
            effect(move |_| own_copy.set(own.get()));
            effect(move |_| other_copy.set(other.get()));
        });
        app.after(FRAME);
        app.caused_by(PROGRAM, || own.set(true));
        app.caused_by(by, || other.set(true));
        app.after(FRAME);
        app.after(MINUTE);
        app.caused_by(PROGRAM, || {
            if own_copy.get() {
                open.set(true);
            }
        });
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "the other by {by:?}");
    }
}

// Programs drawn at random, against a model that follows the agent's hand by the values themselves.

/// A value that says itself whether an agent had a hand in it, and in which step it was written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Held {
    number: u64,
    agents: bool,
    step: u32,
}

/// Numbers that look random.
#[derive(Clone)]
struct Random(Rc<Cell<u64>>);

impl Random {
    fn below(&self, most: u64) -> u64 {
        let seed = self.0.get().wrapping_mul(6364136223846793005);
        self.0.set(seed.wrapping_add(1442695040888963407));
        (self.0.get() >> 33) % most
    }

    fn origin(&self) -> Origin {
        [PERSON, PROGRAM, AGENT][self.below(3) as usize]
    }
}

/// What the model knows beside the values.
#[derive(Clone)]
struct Model {
    random: Random,
    /// The step under way: what is written between two frames, and what follows it.
    step: Rc<Cell<u32>>,
    /// Whether an agent wrote or made anything in it.
    agent_acted: Rc<Cell<bool>>,
    tasks_ran: Rc<Cell<bool>>,
}

impl Model {
    /// What ran under `cause` read `read`: checks the cause, and gives the value that it writes. `met` says
    /// that an agent's hand was known already.
    fn ran(&self, name: &str, cause: Origin, met: bool, read: &[Held]) -> Held {
        let step = self.step.get();
        // What waits answers all that was written since anything last ran, which tasks do in turn; an act,
        // itself alone.
        self.tasks_ran
            .set(self.tasks_ran.get() || name.ends_with("task"));
        let waited = name == "an effect" && !self.tasks_ran.get();
        let now = waited && read.iter().any(|held| held.agents && held.step == step);
        let before = read.iter().any(|held| held.agents);
        // What the person asks on an agent's older value is theirs, by a task too, which goes on as no less.
        let asked = cause == PERSON || name == "a person's task";
        let must = met || now || (before && !asked);
        assert!(
            cause.is_agent() || !must,
            "{name} ran as {cause:?} in step {step}, met {met}, on {read:?}"
        );
        assert!(
            !cause.is_agent() || met || before || self.agent_acted.get(),
            "{name} ran as {cause:?} in step {step} though no agent had a hand in it: {read:?}"
        );
        if cause.is_agent() {
            self.agent_acted.set(true);
        }
        Held {
            number: read.iter().map(|held| held.number).sum::<u64>() + 1,
            agents: cause.is_agent(),
            step,
        }
    }

    /// Two of `among`, drawn now.
    fn two<T: Copy>(&self, among: &[T]) -> [T; 2] {
        [(); 2].map(|()| among[self.random.below(among.len() as u64) as usize])
    }
}

/// A source that something reads.
#[derive(Clone, Copy)]
enum Source {
    Signal(Signal<Held>),
    Memo(Memo<Held>),
}

impl Source {
    fn get(self) -> Held {
        match self {
            Self::Signal(signal) => signal.get(),
            Self::Memo(memo) => memo.get(),
        }
    }
}

/// An effect that reads two of `sources`, which one it reads second told by the first, and writes `to`.
fn copies(model: &Model, sources: &[Source], to: Signal<Held>, made_by_agent: bool) {
    let [first, second] = model.two(sources);
    let third = model.two(sources)[0];
    let model = model.clone();
    effect(move |_| {
        let one = first.get();
        let other = if one.number % 2 == 0 { second } else { third };
        let read = [one, other.get()];
        let met = made_by_agent && cause() != PERSON;
        let written = model.ran("an effect", cause(), met, &read);
        to.set(written);
    });
}

/// A task that reads two of `sources` again and again, and writes `to`, and stays an agent's once it met one.
fn follows(model: &Model, sources: &[Source], to: Signal<Held>, began: u32) {
    let sources = model.two(sources);
    let (model, mut met) = (model.clone(), cause().is_agent());
    let name = if cause() == PERSON {
        "a person's task"
    } else {
        "a task"
    };
    spawn(async move {
        for _ in 0..4 {
            sleep(Duration::from_millis(1 + model.random.below(40))).await;
            let read = sources.map(Source::get);
            // One of the person's lets what an agent wrote before it began be: the program's does not.
            met |= read.iter().any(|held| held.agents && held.step > began);
            to.set(model.ran(name, cause(), met, &read));
            met |= cause().is_agent();
        }
    });
}

#[test]
fn programs_drawn_at_random_never_take_an_agent_s_hand_for_another_s() {
    for seed in 0..600 {
        let model = Model {
            random: Random(Rc::new(Cell::new(seed))),
            step: Rc::default(),
            agent_acted: Rc::default(),
            tasks_ran: Rc::default(),
        };
        let mut app = App::new(|_| {});
        let signals = [(); 4].map(|()| app.signal(Held::default()));
        // What the effects write, no effect reads: they end.
        let copies_of = [(); 3].map(|()| app.signal(Held::default()));
        let mut sources: Vec<Source> = signals.map(Source::Signal).into();
        app.ui.in_scope(|| {
            for _ in 0..2 {
                let [one, other] = model.two(&sources);
                let memo = Memo::new(move || {
                    let read = [one.get(), other.get()];
                    let by_agent = read.iter().filter(|held| held.agents);
                    Held {
                        number: read[0].number + read[1].number,
                        agents: read.iter().any(|held| held.agents),
                        // When an agent last had a hand in it.
                        step: by_agent.map(|held| held.step).max().unwrap_or(0),
                    }
                });
                sources.push(Source::Memo(memo));
            }
            for to in copies_of {
                copies(&model, &sources, to, false);
            }
        });
        let everything: Vec<Source> = (sources.iter().copied())
            .chain(copies_of.map(Source::Signal))
            .collect();
        for _ in 0..30 {
            app.after(Duration::from_millis(model.random.below(30)));
            model.step.set(model.step.get() + 1);
            model.agent_acted.set(false);
            model.tasks_ran.set(false);
            for _ in 0..=model.random.below(3) {
                let by = model.random.origin();
                model
                    .agent_acted
                    .set(model.agent_acted.get() || by.is_agent());
                let [to, copy] = [model.two(&signals)[0], model.two(&copies_of)[0]];
                app.ui.as_origin(by, |ui| {
                    ui.in_scope(|| match model.random.below(5) {
                        0 => copies(&model, &sources, copy, by.is_agent()),
                        1 => follows(&model, &everything, to, model.step.get()),
                        2 => {
                            let read = model.two(&everything).map(Source::get);
                            to.set(model.ran("a call", cause(), by.is_agent(), &read));
                        }
                        _ => {
                            let number = model.random.below(9);
                            let step = model.step.get();
                            to.set(Held {
                                number,
                                agents: by.is_agent(),
                                step,
                            });
                        }
                    });
                });
            }
        }
    }
}
