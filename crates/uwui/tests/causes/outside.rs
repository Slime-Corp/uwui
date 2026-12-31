//! The host's own code, which no handler nor effect runs, and several interfaces on one thread.

use std::cell::RefCell;
use std::rc::Rc;

use uwui::action::Origin;
use uwui::host::{Person as _, TargetId, TargetSize};
use uwui::input::{Key, NamedKey};
use uwui::signals::{Signal, SignalList, cause, effect};
use uwui::tasks::{Sender, channel, sleep, spawn};
use uwui::text::Fonts;
use uwui::tree::{Element, RootSettings, Ui};

use super::{
    AGENT, App, FRAME, MINUTE, NOTHING, PERSON, PROGRAM, SECOND, THEIRS, button, dialog, key,
    open_dialog, sized, starts, typed, typing_app, with_dialog,
};

/// An interface of two buttons that no handler takes.
fn two_buttons() -> App {
    App::new(|children| {
        children.add("share", button("Share"), |_| {});
        children.add("open", button("Open"), |_| {});
    })
}

/// The person presses the button that holds the focus.
fn enter(app: &mut App) {
    app.ui.key(&key(Key::Named(NamedKey::Enter), None));
}

/// A channel whose task sets `open` at each message.
fn opens(app: &App, open: Signal<bool>) -> Sender<()> {
    app.ui.in_scope(|| {
        let (sender, receiver) = channel::<()>(4);
        spawn(async move { receiver.each(|()| open.set(true)).await });
        sender
    })
}

#[test]
fn what_is_done_as_an_agent_is_the_agent_s_to_who_asks_and_to_who_receives() {
    let (mut app, open) = with_dialog();
    assert_eq!(cause(), PROGRAM);
    for by in [PERSON, PROGRAM, AGENT] {
        assert_eq!(app.caused_by(by, cause), by);
    }
    assert_eq!(cause(), PROGRAM);
    let sender = opens(&app, open);
    app.after(FRAME);
    app.caused_by(AGENT, || sender.try_send(()).expect("room"));
    app.after(FRAME);
    app.after(FRAME);
    assert_eq!(app.next_key(), NOTHING);
}

#[test]
fn a_host_that_answers_an_agent_by_its_own_code_does_so_in_the_agent_s_name() {
    type Way = fn(Signal<bool>, &Sender<()>);
    let ways: [(&str, Way); 2] = [
        ("a signal", |open, _| open.set(true)),
        ("a message", |_, sender| sender.try_send(()).expect("room")),
    ];
    for (name, way) in ways {
        for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            let mut app = two_buttons();
            let open = app.signal(false);
            app.ui.in_scope(|| dialog(open));
            let sender = opens(&app, open);
            app.after(FRAME);
            app.ui.take_actions();
            app.press(by, "main/share");
            assert_eq!(app.ui.take_actions().len(), 1);
            assert_eq!(cause(), by);
            way(open, &sender);
            app.after(FRAME);
            app.after(FRAME);
            assert_eq!(app.next_key(), expected, "{name}, for {by:?}");
        }
    }
}

/// The person's press is taken with what an agent wrote by a handler meanwhile: the host's code, which may
/// read it, answers both.
#[test]
fn what_a_handler_did_for_an_agent_counts_beside_the_action_that_the_host_takes() {
    let mut app = App::new(|children| {
        let count = Signal::new(0);
        let share = button("Share").on_press(move |_| count.set(1));
        children.add("share", share, |_| {});
        children.add("open", button("Open"), |_| {});
    });
    app.after(FRAME);
    app.ui.take_actions();
    app.press(AGENT, "main/share");
    app.press(PERSON, "main/open");
    assert_eq!(app.ui.take_actions().len(), 1);
    assert_eq!(cause(), AGENT);
    app.press(PERSON, "main/open");
    assert_eq!(app.ui.take_actions().len(), 1);
    assert_eq!(cause(), PERSON);
}

/// What the host's code changes in place in a value of an agent's leaves the rest the agent's.
#[test]
fn what_the_host_s_code_changes_in_an_agent_s_value_stays_the_agent_s() {
    let mut app = App::new(|_| {});
    let notes = app.signal(vec!["send?"]);
    let list = app.ui.in_scope(|| SignalList::new([(0, String::new())]));
    app.caused_by(AGENT, || {
        notes.update(|notes| notes.push("erase?"));
        list.set(&0, "erase?".to_owned())
    });
    for _ in 0..3 {
        app.after(SECOND);
        app.ui.take_actions();
    }
    assert_eq!(cause(), PROGRAM);
    notes.update(|notes| notes.push("saved"));
    list.update(&0, |note| note.push('!'));
    app.after(FRAME);
    let read = |ui: &mut Ui, read: &dyn Fn()| {
        ui.as_origin(PROGRAM, |ui| {
            ui.in_scope(|| {
                read();
                cause()
            })
        })
    };
    let first = read(&mut app.ui, &|| assert_eq!(notes.with(Vec::len), 3));
    let second = read(&mut app.ui, &|| assert!(list.get(&0).is_some()));
    assert_eq!([first, second], [AGENT; 2]);
}

/// What the program heard is over as it hears something else: what an agent did an hour ago, that drew
/// nothing, says nothing of what the person does now.
#[test]
fn what_the_person_does_after_an_agent_s_silent_act_is_answered_as_theirs() {
    type Act = fn(&mut App);
    let acts: [(&str, Act); 3] = [
        ("a press that the host takes", |app| {
            app.press(AGENT, "main/share");
            app.ui.settle();
            assert_eq!(app.ui.take_actions().len(), 1);
        }),
        ("a value that nothing shows", |app| {
            let silent = app.signal(0);
            app.caused_by(AGENT, || silent.set(1));
            app.ui.settle();
            assert!(app.ui.take_actions().is_empty());
        }),
        ("a timer that ticks", |app| {
            app.ui.as_origin(AGENT, |ui| {
                ui.in_scope(|| {
                    let ticks = Signal::new(0);
                    spawn(async move {
                        loop {
                            sleep(SECOND).await;
                            ticks.update(|ticks| *ticks += 1);
                        }
                    });
                });
            });
            // The host wakes for it, and draws nothing.
            for _ in 0..5 {
                app.at += SECOND;
                app.ui.set_now(app.at);
                app.ui.settle();
                assert!(app.ui.take_actions().is_empty());
            }
        }),
    ];
    type Answer = fn(&mut App, Signal<bool>);
    let answers: [Answer; 2] = [
        |app, _| open_dialog(&mut app.ui),
        |_, open: Signal<bool>| open.set(true),
    ];
    for (name, act) in acts {
        for answer in answers {
            let mut app = two_buttons();
            let open = app.signal(false);
            app.ui.in_scope(|| dialog(open));
            app.ui.set_focus(Some(app.id("main/open")));
            app.after(FRAME);
            app.after(FRAME);
            act(&mut app);
            assert!(!app.ui.needs_frame(TargetId::MAIN));
            enter(&mut app);
            let origins: Vec<_> = (app.ui.take_actions().iter())
                .map(|each| each.origin)
                .collect();
            assert_eq!(origins, [PERSON]);
            answer(&mut app, open);
            app.after(FRAME);
            app.after(FRAME);
            assert_eq!(app.next_key(), THEIRS, "after {name}");
        }
    }
}

/// The frames of other windows, however many, do not have the program forget whom it answers.
#[test]
fn what_the_host_heard_holds_until_the_same_window_is_drawn_twice() {
    for others in 0..=3 {
        let mut app = two_buttons();
        for each in 1..=others {
            let size = TargetSize::new([200, 200], 1.0).expect("a size");
            app.ui.set_target_size(TargetId(each), size);
            let settings = RootSettings::on(TargetId(each));
            app.ui.add_root(format!("other{each}"), settings, |s| s);
        }
        app.press(AGENT, "main/share");
        assert_eq!(app.ui.take_actions().len(), 1);
        for each in 1..=others {
            app.ui.frame(TargetId(each));
        }
        assert_eq!(cause(), AGENT, "{others} other windows drawn");
        open_dialog(&mut app.ui);
        app.after(FRAME);
        assert_eq!(app.next_key(), NOTHING, "{others} other windows drawn");
        for _ in 0..2 {
            app.after(FRAME);
        }
        assert_eq!(cause(), PROGRAM, "all is over");
    }
}

/// A host that opens a dialog by its own code does it for the person, who may be typing: it says otherwise
/// by [`Ui::as_origin`].
#[test]
fn what_a_host_s_plain_code_does_unasked_it_does_for_the_person() {
    for (own, takes) in [(false, true), (true, false)] {
        let mut app = App::new(|children| {
            children.add("field", Element::text_field("").style(sized), |_| {});
        });
        let field = app.id("main/field");
        app.ui.set_focus(Some(field));
        typed(&mut app.ui, "a");
        app.after(FRAME);
        app.after(MINUTE);
        app.ui.take_actions();
        if own {
            app.ui.as_origin(PROGRAM, open_dialog);
        } else {
            open_dialog(&mut app.ui);
        }
        app.after(FRAME);
        assert_eq!(app.ui.focus() != Some(field), takes, "of itself: {own}");
    }
}

// Two interfaces on one thread.

/// What the button of one interface, pressed by `by`, does to another by `way`.
fn from_another(by: Origin, way: fn(&mut Ui)) -> (bool, usize) {
    let mut other = App::new(|_| {});
    let own = std::mem::replace(&mut other.ui, Ui::new(Fonts::new()));
    let shared = Rc::new(RefCell::new(own));
    let held = Rc::clone(&shared);
    let mut app = App::new(move |children| {
        let share = button("Share").on_press(move |_| way(&mut held.borrow_mut()));
        children.add("share", share, |_| {});
    });
    app.press(by, "main/share");
    app.after(FRAME);
    drop(app);
    let own = Rc::try_unwrap(shared).ok().expect("held by none");
    other.ui = own.into_inner();
    other.after(FRAME);
    other.after(FRAME);
    other.next_key()
}

#[test]
fn what_an_agent_does_to_another_interface_is_the_agent_s_there() {
    type Way = fn(&mut Ui);
    let ways: [(&str, Way); 5] = [
        ("a dialog", open_dialog),
        ("a task", |ui| {
            ui.in_scope(|| {
                let open = Signal::new(false);
                dialog(open);
                spawn(async move { open.set(true) });
            });
        }),
        ("an effect", |ui| {
            ui.in_scope(|| dialog(Signal::new(true)));
        }),
        ("a write", |ui| {
            let open = ui.in_scope(|| {
                let open = Signal::new(false);
                dialog(open);
                open
            });
            ui.settle();
            open.set(true);
        }),
        ("a message", |ui| {
            let sender = ui.in_scope(|| {
                let open = Signal::new(false);
                dialog(open);
                let (sender, receiver) = channel::<()>(4);
                spawn(async move { receiver.each(|()| open.set(true)).await });
                sender
            });
            sender.try_send(()).expect("room");
        }),
    ];
    for (name, way) in ways {
        for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            assert_eq!(from_another(by, way), expected, "{name}, by {by:?}");
        }
    }
}

/// What one interface reads of another, in answer to the program, it takes the cause of.
#[test]
fn an_agent_s_value_read_from_another_interface_is_the_agent_s() {
    for (by, expected) in [(PROGRAM, THEIRS), (AGENT, NOTHING)] {
        let mut other = App::new(|_| {});
        let asked = other.signal(false);
        other.caused_by(by, || asked.set(true));
        let (mut app, open) = with_dialog();
        app.ui.in_scope(|| {
            effect(move |_| {
                if asked.get_untracked() {
                    open.set(true);
                }
            });
        });
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "written by {by:?}");
    }
}

/// So it does of what it runs in the other, and of what the other answers it.
#[test]
fn what_runs_in_another_interface_tells_the_first_what_it_met() {
    for (by, expected) in [(PERSON, PROGRAM), (AGENT, AGENT)] {
        let mut other = App::new(|_| {});
        let asked = other.signal(1);
        other.caused_by(by, || asked.set(2));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (log, held) = (Rc::clone(&seen), Rc::new(other));
        let mut app = App::new(|_| {});
        app.caused_by(PROGRAM, || {
            held.ui.in_scope(|| asked.get());
            log.borrow_mut().push(cause());
        });
        assert_eq!(*seen.borrow(), [expected], "written by {by:?}");
    }
}

/// The moments of one interface say nothing of another's: what the person asked in one some time ago, a
/// task of theirs still going, has no right to what an agent wrote in the other, whenever that was.
#[test]
fn a_task_of_the_person_s_takes_an_agent_s_value_of_another_interface_as_the_agent_s() {
    for within in [false, true] {
        let mut other = App::new(|_| {});
        let asked = other.signal(false);
        other.caused_by(AGENT, || asked.set(true));
        other.after(MINUTE);
        let held = Rc::new(other);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&seen);
        let mut app = App::new(|_| {});
        app.ui.as_origin(PERSON, |ui| {
            ui.in_scope(|| {
                spawn(async move {
                    if within {
                        held.ui.in_scope(|| asked.get());
                    } else {
                        asked.get_untracked();
                    }
                    log.borrow_mut().push(cause());
                });
            });
        });
        app.after(FRAME);
        assert_eq!(*seen.borrow(), [AGENT], "within the other: {within}");
    }
}

/// An agent acts in one interface on the channel of the other, whose task is the person's: what it sends is
/// its own, and so is the end. What the person sends from there may be older than what they typed here.
#[test]
fn a_channel_between_two_interfaces_carries_who_acted_not_when() {
    for (by, sends, types, expected) in [
        (AGENT, true, false, AGENT),
        (AGENT, false, false, AGENT),
        (PERSON, true, false, PERSON),
        (PERSON, true, true, PROGRAM),
    ] {
        let mut app = typing_app();
        if types {
            typed(&mut app.ui, "a");
        }
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&seen);
        let sender = app.ui.as_origin(PERSON, |ui| {
            ui.in_scope(|| {
                let (sender, receiver) = channel::<()>(4);
                spawn(async move {
                    receiver.recv().await;
                    log.borrow_mut().push(cause());
                });
                sender
            })
        });
        app.after(FRAME);
        let mut other = App::new(|_| {});
        // The moments of that one went on: they would be to come here.
        let count = other.signal(0);
        for each in 0..5 {
            other.caused_by(AGENT, || count.set(each));
            starts(&mut other, PERSON, async {});
        }
        other.caused_by(by, move || {
            if sends {
                sender.try_send(()).expect("room");
            }
        });
        app.after(FRAME);
        assert_eq!(
            *seen.borrow(),
            [expected],
            "by {by:?}, sent: {sends}, typed: {types}"
        );
    }
}
