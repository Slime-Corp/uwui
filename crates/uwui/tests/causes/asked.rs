//! What the person asks on what an agent wrote before, by each way from the act to what it changes, beside
//! what goes on already.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use uwui::action::Origin;
use uwui::host::{Event, Input, Person as _, TargetId};
use uwui::input::{Key, NamedKey};
use uwui::signals::{Memo, Signal, effect};
use uwui::tasks::{channel, next_frame, sleep, spawn};
use uwui::time::EventTime;
use uwui::tree::{Element, RootSettings, Ui};

use super::{
    AGENT, App, FRAME, MINUTE, NOTHING, PERSON, PROGRAM, SECOND, THEIRS, button, dialog, key,
    open_dialog, sized, starts, typed, typing_app, with_dialog,
};

/// Long enough that the host answers no more what it heard.
fn long_after(app: &mut App) {
    for _ in 0..3 {
        app.after(MINUTE);
        app.ui.take_actions();
    }
}

/// How what a press found reaches the signal that opens the dialog.
#[derive(Clone, Copy, Debug)]
enum Way {
    Signal,
    Loop,
    Each,
    Thread,
    Memo,
}

/// The person presses *Reply*, which reads a text and says so by `way`: once, then once more a while after.
fn replies(text_by: Origin, way: Way) -> [(bool, usize); 2] {
    let mut app = App::new(|_| {});
    let text = app.signal(false);
    app.caused_by(text_by, || text.set(true));
    long_after(&mut app);
    let main = app.id("main");
    app.ui.view(main, |children| {
        let answers = Signal::new(0);
        let told = Memo::new(move || answers.get());
        effect(move |ui| {
            let answers = if matches!(way, Way::Memo) {
                told.get()
            } else {
                answers.get()
            };
            if answers > 0 {
                open_dialog(ui);
            }
        });
        let (sender, receiver) = channel::<()>(4);
        // The program's, for as long as the view.
        spawn(async move {
            let answer = |()| answers.update(|answers| *answers += 1);
            if matches!(way, Way::Each) {
                receiver.each(answer).await;
            } else {
                while let Some(message) = receiver.recv().await {
                    answer(message);
                }
            }
        });
        let reply = button("Reply").on_press(move |_| {
            assert!(text.get());
            let sender = sender.clone();
            match way {
                Way::Signal | Way::Memo => answers.update(|answers| *answers += 1),
                Way::Loop | Way::Each => sender.try_send(()).expect("room"),
                Way::Thread => {
                    let sent = std::thread::spawn(move || sender.try_send(()).is_ok());
                    assert!(sent.join().expect("no panic"));
                }
            }
        });
        children.add("reply", reply, |_| {});
    });
    app.after(FRAME);
    [(); 2].map(|()| {
        app.press(PERSON, "main/reply");
        for _ in 0..3 {
            app.after(FRAME);
        }
        let given = app.next_key();
        let dialog = app.id("dialog");
        app.ui.as_origin(PERSON, |ui| ui.remove(dialog));
        long_after(&mut app);
        given
    })
}

#[test]
fn what_the_person_does_with_an_agent_s_old_text_is_theirs_by_each_way() {
    for way in [Way::Signal, Way::Loop, Way::Each, Way::Thread, Way::Memo] {
        for by in [PROGRAM, AGENT] {
            assert_eq!(
                replies(by, way),
                [THEIRS; 2],
                "a text of {by:?}, by {way:?}"
            );
        }
    }
}

/// A loop of the program's that such a message woke is the program's again, and no agent's once the person typed.
#[test]
fn a_loop_that_the_person_s_message_woke_stays_the_program_s_as_they_type() {
    let mut app = typing_app();
    let (open, text) = (app.signal(false), app.signal(false));
    let (sender, receiver) = channel::<bool>(4);
    app.ui.in_scope(|| {
        dialog(open);
        spawn(async move {
            while let Some(opens) = receiver.recv().await {
                open.set(opens);
            }
        });
    });
    app.after(FRAME);
    app.caused_by(AGENT, || text.set(true));
    long_after(&mut app);
    app.caused_by(PERSON, || {
        assert!(text.get());
        sender.try_send(false).expect("room");
    });
    app.after(FRAME);
    typed(&mut app.ui, "a");
    app.ui.key(&key(Key::Named(NamedKey::Enter), None));
    long_after(&mut app);
    app.caused_by(PROGRAM, || sender.try_send(true).expect("room"));
    app.after(FRAME);
    app.after(FRAME);
    assert_eq!(app.next_key(), THEIRS);
}

/// An effect that an agent made starts a task as the person wakes it: the person's, until they type again.
#[test]
fn a_task_that_an_agent_s_effect_started_for_the_person_is_the_agent_s_once_they_type() {
    for (by, expected) in [(PROGRAM, THEIRS), (AGENT, NOTHING)] {
        let mut app = typing_app();
        let (open, go) = (app.signal(false), app.signal(false));
        app.ui.in_scope(|| dialog(open));
        app.ui.as_origin(by, |ui| {
            ui.in_scope(|| {
                effect(move |_| {
                    if go.get() {
                        spawn(async move {
                            sleep(MINUTE).await;
                            open.set(true);
                        });
                    }
                });
            });
        });
        long_after(&mut app);
        app.caused_by(PERSON, || go.set(true));
        app.after(FRAME);
        app.after(FRAME);
        typed(&mut app.ui, "a");
        app.ui.key(&key(Key::Named(NamedKey::Enter), None));
        long_after(&mut app);
        assert_eq!(app.next_key(), expected, "made by {by:?}");
    }
}

/// The person asks for what a channel holds, that an agent had ended before.
#[test]
fn a_channel_that_an_agent_ended_before_the_person_asked_is_theirs_to_read() {
    let (mut app, open) = with_dialog();
    let (sender, receiver) = channel::<()>(1);
    app.caused_by(AGENT, move || drop(sender));
    long_after(&mut app);
    starts(&mut app, PERSON, async move {
        assert_eq!(receiver.recv().await, None);
        open.set(true);
    });
    app.after(FRAME);
    app.after(FRAME);
    assert_eq!(app.next_key(), THEIRS);
}

/// The same from another interface on the thread.
#[test]
fn what_the_person_sends_another_interface_on_an_agent_s_old_text_is_theirs() {
    for types in [false, true] {
        let mut app = typing_app();
        let open = app.signal(false);
        let (sender, receiver) = channel::<bool>(1);
        app.ui.in_scope(|| {
            dialog(open);
            spawn(async move {
                while let Some(opens) = receiver.recv().await {
                    open.set(opens);
                }
            });
        });
        if types {
            typed(&mut app.ui, "a");
            app.ui.key(&key(Key::Named(NamedKey::Enter), None));
        }
        let mut other = App::new(|_| {});
        let text = other.signal(false);
        other.caused_by(AGENT, || text.set(true));
        // The first reads the agent's text; the second, long after, nothing.
        for opens in [false, true] {
            long_after(&mut other);
            long_after(&mut app);
            other.caused_by(PERSON, || {
                assert!(opens || text.get());
                sender.try_send(opens).expect("room");
            });
            app.after(FRAME);
        }
        app.after(FRAME);
        assert_eq!(app.next_key(), THEIRS, "they typed here before: {types}");
    }
}

/// The person asks to paste, and an agent writes before the answer comes: as a task of theirs, what the program
/// does of the answer has no right to it.
#[test]
fn what_an_agent_wrote_since_the_person_asked_the_clipboard_is_the_agent_s() {
    for by in [PERSON, AGENT] {
        let (mut app, open) = with_dialog();
        let asked = app.signal(false);
        app.ui.as_origin(PERSON, Ui::read_clipboard);
        app.after(SECOND);
        app.caused_by(by, || asked.set(true));
        long_after(&mut app);
        for read in app.ui.outputs(TargetId::MAIN).clipboard_reads {
            let answer = Input::ClipboardText {
                read,
                text: Some("pasted"),
            };
            let time = EventTime::received(app.at);
            let _ = app.ui.event(Event::new(TargetId::MAIN, time, answer));
            assert_eq!(app.ui.take_actions().len(), 1);
            app.ui.in_scope(|| open.set(asked.get()));
        }
        app.after(FRAME);
        app.after(FRAME);
        let expected = if by == AGENT { NOTHING } else { THEIRS };
        assert_eq!(app.next_key(), expected, "written by {by:?}");
    }
}

/// An answer of the clipboard that comes once the person types elsewhere takes the field from no one.
#[test]
fn a_paste_answered_as_the_person_types_takes_no_focus() {
    let mut app = typing_app();
    let open = app.signal(false);
    app.ui.in_scope(|| dialog(open));
    app.ui.as_origin(PERSON, Ui::read_clipboard);
    app.after(FRAME);
    let reads = app.ui.outputs(TargetId::MAIN).clipboard_reads;
    typed(&mut app.ui, "a");
    app.after(FRAME);
    app.ui.take_actions();
    let answer = Input::ClipboardText {
        read: reads[0],
        text: Some("pasted"),
    };
    let time = EventTime::received(app.at);
    let _ = app.ui.event(Event::new(TargetId::MAIN, time, answer));
    assert_eq!(app.ui.take_actions().len(), 1);
    app.ui.in_scope(|| open.set(true));
    app.after(FRAME);
    app.after(FRAME);
    assert!(app.ui.element_by_path("dialog/send").is_some());
    assert_eq!(app.ui.focus(), Some(app.id("main/field")));
}

/// A loop, the program's or one that the person started, reads itself the name that an agent gave since, to ask the
/// person who pressed. One that receives by `recv` met the agent's value, and stays the agent's.
#[test]
fn a_loop_answers_the_person_on_an_agent_s_old_value_as_theirs_by_each() {
    for (by_each, started_by) in [
        (true, PROGRAM),
        (true, PERSON),
        (false, PROGRAM),
        (false, PERSON),
    ] {
        for by in [PROGRAM, AGENT] {
            let (mut app, open) = with_dialog();
            let named = app.signal(false);
            let (sender, receiver) = channel::<()>(4);
            starts(&mut app, started_by, async move {
                if by_each {
                    receiver.each(|()| open.set(named.get())).await;
                } else {
                    while receiver.recv().await.is_some() {
                        open.set(named.get());
                    }
                }
            });
            app.after(FRAME);
            app.caused_by(by, || named.set(true));
            long_after(&mut app);
            app.caused_by(PERSON, || sender.try_send(()).expect("room"));
            app.after(FRAME);
            app.after(FRAME);
            let theirs = by_each || by == PROGRAM;
            let expected = if theirs { THEIRS } else { NOTHING };
            assert_eq!(
                app.next_key(),
                expected,
                "started by {started_by:?}, named by {by:?}, by each: {by_each}"
            );
        }
    }
}

/// The loop of a page's own answers the person, on a name that an agent gave once the page was open, or as an
/// agent opened the page.
#[test]
fn the_loop_of_a_page_answers_the_person_as_theirs_whoever_opened_it() {
    for opened_by in [PERSON, AGENT] {
        for (pressed_by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            let mut app = App::new(|_| {});
            let (page, open) = (app.signal(false), app.signal(false));
            let named = app.signal(false);
            let main = app.id("main");
            app.ui.in_scope(|| dialog(open));
            app.ui.view(main, |children| {
                children.live("page", Element::container(), move |inner| {
                    if page.get() {
                        let (sender, receiver) = channel::<()>(4);
                        spawn(async move { receiver.each(|()| open.set(named.get())).await });
                        let press = move |_: &mut _| sender.try_send(()).expect("room");
                        inner.add("delete", button("Delete").on_press(press), |_| {});
                    }
                });
            });
            app.caused_by(opened_by, || page.set(true));
            app.after(FRAME);
            app.caused_by(AGENT, || named.set(true));
            long_after(&mut app);
            app.press(pressed_by, "main/page/delete");
            app.after(FRAME);
            app.after(FRAME);
            assert_eq!(
                app.next_key(),
                expected,
                "opened by {opened_by:?}, pressed by {pressed_by:?}"
            );
        }
    }
}

/// A clock that the person started before an agent wrote ticks as they press: the host's own code answers the
/// press alone.
#[test]
fn what_the_host_answers_to_a_press_is_the_person_s_beside_a_clock_of_theirs() {
    for clock in [false, true] {
        let mut app = App::new(|children| {
            children.add("open", button("Open"), |_| {});
        });
        let (open, text) = (app.signal(false), app.signal(false));
        let (wanted, ticks) = (app.signal(false), app.signal(0));
        app.ui.in_scope(|| {
            dialog(open);
            effect(move |_| {
                if wanted.get() && text.get_untracked() {
                    open.set(true);
                }
            });
        });
        if clock {
            starts(&mut app, PERSON, async move {
                loop {
                    sleep(SECOND).await;
                    ticks.update(|ticks| *ticks += 1);
                }
            });
        }
        app.after(FRAME);
        app.caused_by(AGENT, || text.set(true));
        long_after(&mut app);
        app.press(PERSON, "main/open");
        app.at += SECOND;
        app.ui.set_now(app.at);
        app.ui.settle();
        assert_eq!(app.ui.take_actions().len(), 1);
        app.ui.in_scope(|| wanted.set(true));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), THEIRS, "beside a clock: {clock}");
    }
}

/// One loop for each press, as an animation: once an agent wrote after them all, they still wake what reads them
/// once a frame.
#[test]
fn loops_that_the_person_started_before_an_agent_wrote_wake_their_reader_once() {
    let mut app = App::new(|_| {});
    let (at, other) = (app.signal(0), app.signal(0));
    let runs = Rc::new(Cell::new(0));
    let counted = Rc::clone(&runs);
    app.ui.in_scope(|| {
        effect(move |_| {
            at.get();
            counted.set(counted.get() + 1);
        });
    });
    for _ in 0..20 {
        starts(&mut app, PERSON, async move {
            loop {
                next_frame().await;
                at.update(|at| *at += 1);
            }
        });
        app.after(FRAME);
    }
    app.caused_by(AGENT, || other.set(1));
    long_after(&mut app);
    runs.set(0);
    app.after(FRAME);
    assert_eq!(runs.get(), 1);
}

/// An agent acted long ago in an interface at rest since, which no frame draws: what the host does in answer to
/// the person in another is theirs.
#[test]
fn an_interface_at_rest_since_an_agent_acted_holds_nothing_of_another() {
    for frames in 0..3 {
        let mut other = App::new(|_| {});
        let silent = other.signal(0);
        other.caused_by(AGENT, || silent.set(1));
        for _ in 0..frames {
            other.after(FRAME);
        }
        let mut app = App::new(|children| {
            children.add("open", button("Open"), |_| {});
        });
        long_after(&mut app);
        app.press(PERSON, "main/open");
        assert_eq!(app.ui.take_actions().len(), 1);
        open_dialog(&mut app.ui);
        app.after(FRAME);
        assert_eq!(app.next_key(), THEIRS, "drawn {frames} times since");
    }
}

/// An agent chooses a tab; a clock of the program's then has the builder of the tabs run again. What the page
/// does of itself is the agent's still, but where the person chose it.
#[test]
fn a_clock_makes_no_page_that_an_agent_showed_the_program_s() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let kept = Rc::new(Cell::new(None));
        let given = Rc::clone(&kept);
        let mut app = App::new(move |children| {
            let (ticks, expired) = (Signal::new(0), Signal::new(false));
            given.set(Some((ticks, expired)));
            children.live("page", Element::container(), move |part| {
                ticks.get();
                let bar = part.add("bar", Element::tab_bar(0), |bar| {
                    for tab in ["one", "two"] {
                        bar.add(tab, Element::tab(tab).style(sized), |_| {});
                    }
                });
                if part.chosen(bar) == 1 {
                    part.live("body", Element::container(), move |body| {
                        if expired.get() {
                            let ready = body.once("ready", || Signal::new(true));
                            body.once("dialog", || dialog(ready));
                        }
                    });
                }
            });
        });
        let (ticks, expired) = kept.take().expect("made");
        app.press(by, "main/page/bar/two");
        long_after(&mut app);
        app.caused_by(PROGRAM, || ticks.set(1));
        app.after(MINUTE);
        app.caused_by(PROGRAM, || expired.set(true));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "chosen by {by:?}");
    }
}

/// An agent has a memo go that had made a signal, which goes with it; the person then takes away something else.
#[test]
fn what_went_with_what_an_agent_took_away_is_no_part_of_what_the_person_takes_away() {
    let mut app = App::new(|_| {});
    let parts = ["first", "second"].map(|name| {
        let part = (app.ui).add_root(name, RootSettings::on(TargetId::MAIN), |s| s);
        let made = Rc::new(RefCell::new(None));
        let given = Rc::clone(&made);
        app.ui.view(part, move |children| {
            *given.borrow_mut() = Some(Signal::new(0));
            let memo = Memo::new(|| Signal::new(2).get());
            let shown = Element::label(move || memo.get().to_string());
            children.add("label", shown, |_| {});
        });
        let there = made.borrow_mut().take().expect("viewed");
        (part, there)
    });
    let there = parts[1].1;
    app.ui.in_scope(|| {
        effect(move |ui| {
            if there.try_get().is_none() {
                open_dialog(ui);
            }
        });
    });
    app.after(FRAME);
    app.ui.as_origin(AGENT, |ui| ui.remove(parts[0].0));
    app.after(Duration::ZERO);
    app.ui.as_origin(PERSON, |ui| ui.remove(parts[1].0));
    app.after(FRAME);
    app.after(FRAME);
    assert_eq!(app.next_key(), THEIRS);
}
