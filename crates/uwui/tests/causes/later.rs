//! What comes one step after an act, or of an end: what a task of the person's starts and wakes, a channel
//! that ends, a value said again, a dialog that changes once open.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uwui::action::ActionKind;
use uwui::host::{Person as _, TargetId};
use uwui::input::{Key, NamedKey};
use uwui::signals::{Memo, Signal, SignalList, cause, effect, untracked};
use uwui::tasks::{Closed, Receiver, Sender, channel, latest, sleep, spawn};
use uwui::tree::{Along, Children, Element, Layer, Place, RootSettings, Side, Ui};

use super::{
    AGENT, App, FRAME, MINUTE, NOTHING, PERSON, PROGRAM, SECOND, THEIRS, button, dialog, key,
    sharing, sized, typed, typing_app, with_dialog,
};

/// What a view made, for the test.
type Kept<T> = Rc<Cell<Option<T>>>;

/// Keeps what a view makes for the test that made it.
fn kept<T: 'static>() -> (Kept<T>, Kept<T>) {
    let kept = Rc::new(Cell::new(None));
    (Rc::clone(&kept), kept)
}

// What a task of the person's starts, wakes and handles.

/// What the person asked long ago holds for what was there then: what a task of theirs starts, wakes or
/// handles since is no more theirs than the task is.
#[test]
fn what_an_agent_wrote_since_the_person_s_task_began_is_the_agent_s_one_step_on_too() {
    type Way = fn(Signal<bool>, Signal<bool>);
    let ways: [(&str, Way); 6] = [
        ("the task", |asked, open| {
            spawn(async move {
                while !asked.get() {
                    sleep(SECOND).await;
                }
                open.set(true);
            });
        }),
        ("a task that it starts", |asked, open| {
            spawn(async move {
                loop {
                    sleep(SECOND).await;
                    spawn(async move {
                        if asked.get() {
                            open.set(true);
                        }
                    });
                }
            });
        }),
        ("an effect that it wakes", |asked, open| {
            let tick = Signal::new(0);
            effect(move |_| {
                if tick.get() > 0 && asked.get_untracked() {
                    open.set(true);
                }
            });
            spawn(async move {
                loop {
                    sleep(SECOND).await;
                    tick.update(|tick| *tick += 1);
                }
            });
        }),
        (
            "what an effect that it wakes does as the person",
            |asked, open| {
                let tick = Signal::new(0);
                effect(move |ui| {
                    if tick.get() > 0 {
                        ui.as_origin(PERSON, |_| {
                            if asked.get_untracked() {
                                open.set(true);
                            }
                        });
                    }
                });
                spawn(async move {
                    loop {
                        sleep(SECOND).await;
                        tick.update(|tick| *tick += 1);
                    }
                });
            },
        ),
        ("a message that it handles", |asked, open| {
            let (sender, receiver) = channel::<()>(4);
            spawn(async move {
                receiver
                    .each(|()| {
                        if asked.get() {
                            open.set(true);
                        }
                    })
                    .await;
            });
            spawn(async move {
                loop {
                    sleep(SECOND).await;
                    sender.try_send(()).expect("room");
                }
            });
        }),
        ("a last value that it handles", |asked, open| {
            let (sender, receiver) = latest::<()>();
            spawn(async move {
                receiver
                    .each(|()| {
                        if asked.get() {
                            open.set(true);
                        }
                    })
                    .await;
            });
            spawn(async move {
                loop {
                    sleep(SECOND).await;
                    sender.send(()).expect("read");
                }
            });
        }),
    ];
    for (name, way) in ways {
        for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            let (asked, given) = kept();
            let mut app = App::new(move |children| {
                let (open, asked) = (Signal::new(false), Signal::new(false));
                given.set(Some(asked));
                dialog(open);
                let share = button("Share").on_press(move |_| way(asked, open));
                children.add("share", share, |_| {});
            });
            app.press(PERSON, "main/share");
            for _ in 0..5 {
                app.after(SECOND);
            }
            // What the last tick started has run.
            app.after(FRAME);
            let asked = asked.take().expect("made");
            app.caused_by(by, || asked.set(true));
            for _ in 0..4 {
                app.after(SECOND);
            }
            assert_eq!(app.next_key(), expected, "{name}, written by {by:?}");
        }
    }
}

#[test]
fn a_builder_that_the_person_s_task_wakes_builds_an_agent_s_later_value_as_the_agent_s() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (asked, given) = kept();
        let mut app = App::new(move |children| {
            let (tick, asked) = (Signal::new(0), Signal::new(false));
            given.set(Some(asked));
            children.live("part", Element::container(), move |part| {
                if tick.get() > 0 && untracked(|| asked.get()) {
                    let ready = part.once("ready", || Signal::new(true));
                    part.once("dialog", || dialog(ready));
                }
            });
            let share = button("Share").on_press(move |_| {
                spawn(async move {
                    loop {
                        sleep(SECOND).await;
                        tick.update(|tick| *tick += 1);
                    }
                });
            });
            children.add("share", share, |_| {});
        });
        app.press(PERSON, "main/share");
        for _ in 0..5 {
            app.after(SECOND);
        }
        let asked = asked.take().expect("made");
        app.caused_by(by, || asked.set(true));
        for _ in 0..3 {
            app.after(SECOND);
        }
        assert_eq!(app.next_key(), expected, "written by {by:?}");
    }
}

/// An effect that two of the person's tasks wake at once answers the older one too.
#[test]
fn what_two_of_the_person_s_tasks_wake_is_as_old_as_the_older() {
    for (older_too, expected) in [(false, THEIRS), (true, NOTHING)] {
        for older_first in [false, true] {
            let (mut app, open) = with_dialog();
            let (asked, ticks) = (app.signal(false), [app.signal(0), app.signal(0)]);
            app.ui.in_scope(|| {
                effect(move |_| {
                    if ticks.map(|tick| tick.get()) != [0, 0] && asked.get_untracked() {
                        open.set(true);
                    }
                });
            });
            let starts = |app: &mut App, wait: u32, tick: usize| {
                app.ui.as_origin(PERSON, |ui| {
                    ui.in_scope(|| {
                        spawn(async move {
                            sleep(SECOND * wait).await;
                            ticks[tick].set(1);
                        });
                    });
                });
            };
            let [older, newer] = if older_first { [0, 1] } else { [1, 0] };
            if older_too {
                starts(&mut app, 3, older);
            }
            app.after(FRAME);
            app.after(SECOND);
            app.caused_by(AGENT, || asked.set(true));
            app.after(SECOND);
            starts(&mut app, 1, newer);
            app.after(FRAME);
            for _ in 0..3 {
                app.after(SECOND);
            }
            assert_eq!(app.next_key(), expected, "the older too: {older_too}");
        }
    }
}

/// While it is the person's, a task may read what an agent wrote before: once they typed again it is the
/// program's, which has no such right.
#[test]
fn a_task_that_is_the_person_s_no_more_is_the_agent_s_that_it_read() {
    for (by, expected) in [(PERSON, PROGRAM), (AGENT, AGENT)] {
        let mut app = typing_app();
        let (asked, seen) = (app.signal(0), Rc::new(RefCell::new(Vec::new())));
        app.caused_by(by, || asked.set(1));
        app.after(MINUTE);
        let log = Rc::clone(&seen);
        app.ui.as_origin(PERSON, |ui| {
            ui.in_scope(|| {
                spawn(async move {
                    asked.get();
                    log.borrow_mut().push(cause());
                    sleep(MINUTE).await;
                    log.borrow_mut().push(cause());
                });
            });
        });
        app.after(FRAME);
        typed(&mut app.ui, "a");
        app.after(MINUTE);
        assert_eq!(*seen.borrow(), [PERSON, expected], "written by {by:?}");
    }
}

// A channel that ends.

/// The end of a channel is an act too, of who let the last sender go, or the receiver.
#[test]
fn a_channel_that_an_agent_ends_wakes_its_task_in_the_agent_s_name() {
    type Way = fn(Signal<bool>) -> Box<dyn Fn()>;
    /// What drops `held` once it is called.
    fn drops<T: 'static>(held: T) -> Box<dyn Fn()> {
        let held = Cell::new(Some(held));
        Box::new(move || drop(held.take()))
    }
    let ways: [(&str, Way); 6] = [
        ("recv", |open| {
            let (sender, receiver) = channel::<()>(4);
            spawn(async move {
                assert_eq!(receiver.recv().await, None);
                open.set(true);
            });
            drops(sender)
        }),
        ("each", |open| {
            let (sender, receiver) = channel::<()>(4);
            spawn(async move {
                receiver.each(|()| {}).await;
                open.set(true);
            });
            // The last of two alone ends it.
            drop(sender.clone());
            drops(sender)
        }),
        ("the last value", |open| {
            let (sender, receiver) = latest::<()>();
            spawn(async move {
                assert_eq!(receiver.recv().await, None);
                open.set(true);
            });
            drops(sender)
        }),
        ("each last value", |open| {
            let (sender, receiver) = latest::<()>();
            spawn(async move {
                receiver.each(|()| {}).await;
                open.set(true);
            });
            drops(sender)
        }),
        ("a send that waits", |open| {
            let (sender, receiver): (Sender<()>, Receiver<()>) = channel(1);
            spawn(async move {
                sender.send(()).await.expect("room");
                assert_eq!(sender.send(()).await, Err(Closed(())));
                open.set(true);
            });
            drops(receiver)
        }),
        ("a last value sent later", |open| {
            let (sender, receiver) = latest::<()>();
            spawn(async move {
                while sender.send(()).is_ok() {
                    sleep(SECOND).await;
                }
                open.set(true);
            });
            drops(receiver)
        }),
    ];
    for (name, way) in ways {
        for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            let mut app = App::new(|children| {
                let open = Signal::new(false);
                dialog(open);
                let end = way(open);
                children.add("end", button("End").on_press(move |_| end()), |_| {});
            });
            app.press(by, "main/end");
            for _ in 0..3 {
                app.after(SECOND);
            }
            assert_eq!(app.next_key(), expected, "{name}, ended by {by:?}");
        }
    }
}

/// A sender that goes with the page that an agent closes ends its channel in the agent's name.
#[test]
fn a_channel_that_ends_with_what_an_agent_took_away_is_ended_by_the_agent() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (shown, given) = kept();
        let mut app = App::new(move |children| {
            let (open, shown) = (Signal::new(false), Signal::new(true));
            given.set(Some(shown));
            dialog(open);
            let (sender, receiver) = channel::<()>(4);
            spawn(async move {
                receiver.recv().await;
                open.set(true);
            });
            let sender = Rc::new(RefCell::new(Some(sender)));
            children.live("page", Element::container(), move |page| {
                if shown.get() {
                    page.once("sender", || Rc::new(sender.borrow_mut().take()));
                }
            });
        });
        let shown = shown.take().expect("made");
        app.caused_by(by, || shown.set(false));
        // The element that kept it goes with its page.
        let page = app.id("main/page");
        app.ui.as_origin(by, |ui| ui.remove(page));
        for _ in 0..3 {
            app.after(FRAME);
        }
        assert_eq!(app.next_key(), expected, "taken away by {by:?}");
    }
}

// A value said again.

#[test]
fn a_memo_is_the_agent_s_no_more_once_another_said_its_values_again() {
    let read = |app: &mut App, read: &dyn Fn()| {
        app.ui.as_origin(PROGRAM, |ui| {
            ui.in_scope(|| {
                read();
                cause()
            })
        })
    };
    let mut app = App::new(|_| {});
    let title = app.signal(0);
    let notes = app.ui.in_scope(|| SignalList::new([(0, 0)]));
    let (once, twice, noted) = app.ui.in_scope(|| {
        let once = Memo::new(move || title.get() * 2);
        let twice = Memo::new(move || once.get() * 2);
        (once, twice, Memo::new(move || notes.get(&0)))
    });
    let runs = Rc::new(Cell::new(0));
    let count = Rc::clone(&runs);
    app.ui.in_scope(|| {
        effect(move |_| {
            twice.get();
            noted.get();
            count.set(count.get() + 1);
        });
    });
    app.caused_by(AGENT, || (title.set(1), notes.set(&0, 1)));
    app.after(FRAME);
    let memos: [&dyn Fn(); 3] = [
        &|| assert_eq!(once.get(), 2),
        &|| assert_eq!(twice.get(), 4),
        &|| assert_eq!(noted.get(), Some(1)),
    ];
    assert_eq!(memos.map(|memo| read(&mut app, memo)), [AGENT; 3]);
    let before = runs.get();
    app.after(MINUTE);
    app.caused_by(PERSON, || (title.set(1), notes.set(&0, 1)));
    app.after(FRAME);
    // The person's value, which the program reads, is the program's to answer.
    assert_eq!(memos.map(|memo| read(&mut app, memo)), [PROGRAM; 3]);
    assert_eq!(
        runs.get(),
        before,
        "nothing runs for a value that is the same"
    );
}

/// A memo that reads something beside its signals may give another value as it says whose it is.
#[test]
fn a_memo_asked_again_whose_it_is_tells_its_readers_of_another_value() {
    let mut app = App::new(|_| {});
    let (title, beside, seen) = (app.signal(0), Rc::new(Cell::new(0)), app.signal(0));
    let reads = Rc::clone(&beside);
    let sum = app.ui.in_scope(|| {
        let sum = Memo::new(move || title.get() + reads.get());
        effect(move |_| seen.set(sum.get()));
        sum
    });
    app.caused_by(AGENT, || title.set(1));
    app.after(FRAME);
    beside.set(10);
    app.caused_by(PERSON, || title.set(1));
    app.ui.in_scope(|| assert_eq!(sum.get(), 11));
    app.after(FRAME);
    assert_eq!(app.ui.in_scope(|| seen.get()), 11);
}

// A tab that an agent chose.

#[test]
fn a_tab_that_an_agent_chose_is_built_as_the_agent_s_though_the_person_presses_at_once() {
    for person_too in [false, true] {
        let mut app = App::new(|children| {
            children.live("panels", Element::container(), |children| {
                let bar = children.add("bar", Element::tab_bar(0), |tabs| {
                    for tab in ["one", "two"] {
                        tabs.add(tab, Element::tab(tab).style(sized), |_| {});
                    }
                });
                if children.chosen(bar) == 1 {
                    let ready = children.once("ready", || Signal::new(true));
                    children.once("dialog", || dialog(ready));
                }
            });
            let count = Signal::new(0);
            let other = button("Other").on_press(move |_| count.set(1));
            children.add("other", other, |_| {});
        });
        app.press(AGENT, "main/panels/bar/two");
        if person_too {
            app.press(PERSON, "main/other");
        }
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), NOTHING, "the person too: {person_too}");
    }
}

// What is open already.

/// Shows one button, `first`, then another, `second`, once `changed` is set.
fn steps(children: &mut Children<'_>, changed: Signal<bool>, first: Option<&'static str>) {
    children.live("part", Element::container(), move |part| {
        if changed.get() {
            part.add("second", button("Erase everything"), |_| {});
        } else if let Some(first) = first {
            part.add("first", button(first), |_| {});
        }
    });
}

/// Neither a step that an agent presses on to, nor what it brings to a dialog still empty, falls under the
/// person's next key, though the dialog is theirs.
#[test]
fn what_an_agent_changes_in_the_person_s_dialog_takes_no_focus() {
    for first in [Some("Next"), None] {
        for (by, takes) in [(PERSON, true), (AGENT, false)] {
            let mut app = App::new(|_| {});
            let changed = app.signal(false);
            app.ui.as_origin(PERSON, |ui| {
                let dialog = RootSettings::on(TargetId::MAIN).modal();
                let dialog = ui.add_root("dialog", dialog, |s| s);
                ui.view(dialog, |children| steps(children, changed, first));
            });
            app.after(FRAME);
            assert_eq!(app.ui.focus().is_some(), first.is_some());
            app.caused_by(by, || changed.set(true));
            app.after(FRAME);
            app.after(FRAME);
            let second = app.id("dialog/part/second");
            assert_eq!(app.ui.focus() == Some(second), takes, "changed by {by:?}");
            // The person goes there by a key of theirs; what the agent left first, no change gives them.
            app.ui.key(&key(Key::Named(NamedKey::Tab), None));
            app.after(FRAME);
            assert_eq!(app.ui.focus(), Some(second));
            app.caused_by(PERSON, || changed.set(false));
            app.after(FRAME);
            app.caused_by(PERSON, || changed.set(true));
            app.after(FRAME);
            let second = app.id("dialog/part/second");
            assert_eq!(app.ui.focus() == Some(second), takes, "since {by:?}");
        }
    }
}

/// An agent takes away the button that holds the focus, or the focus from it: the next is not put under the
/// person's key.
#[test]
fn what_an_agent_leaves_first_in_the_person_s_dialog_takes_no_focus() {
    type Act = fn(&mut App, Signal<bool>);
    let acts: [Act; 2] = [
        |app, kept| app.caused_by(AGENT, || kept.set(false)),
        |app, _| app.ui.as_origin(AGENT, |ui| ui.set_focus(None)),
    ];
    for act in acts {
        let mut app = App::new(|_| {});
        let kept = app.signal(true);
        app.ui.as_origin(PERSON, |ui| {
            let settings = RootSettings::on(TargetId::MAIN).modal();
            let dialog = ui.add_root("dialog", settings, |s| s);
            ui.view(dialog, |children| {
                children.live("part", Element::container(), move |part| {
                    if kept.get() {
                        part.add("cancel", button("Cancel"), |_| {});
                    }
                    part.add("erase", button("Erase"), |_| {});
                });
            });
        });
        app.after(FRAME);
        assert_eq!(app.ui.focus(), Some(app.id("dialog/part/cancel")));
        act(&mut app, kept);
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.ui.focus(), None);
    }
}

/// A menu that the person opened, still empty, which an agent fills.
#[test]
fn what_an_agent_brings_to_a_layer_that_has_just_opened_takes_no_focus() {
    for (by, takes) in [(PERSON, true), (AGENT, false)] {
        let mut app = App::new(|children| {
            children.add("menu", button("Menu"), |_| {});
        });
        let loaded = app.signal(false);
        let element = app.id("main/menu");
        let layer = app.ui.as_origin(PERSON, |ui: &mut Ui| {
            let place = Place::Beside {
                element,
                side: Side::Below,
                along: Along::Start,
            };
            let layer = ui.open_layer("opened", Layer::new(place).dismiss(), |s| s);
            ui.view(layer, |children| {
                children.live("part", Element::container(), move |part| {
                    if loaded.get() {
                        part.add("erase", button("Erase"), |_| {});
                    }
                });
            });
            layer
        });
        app.caused_by(by, || loaded.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let erase = app.id("opened/part/erase");
        assert!(app.ui.children(layer).len() == 1);
        assert_eq!(app.ui.focus() == Some(erase), takes, "filled by {by:?}");
    }
}

/// The text is the person's, but what the program does of it comes of the agent's act.
#[test]
fn what_a_field_commits_as_an_agent_has_it_go_opens_nothing_under_the_person_s_key() {
    for (by, expected) in [(PERSON, THEIRS), (PROGRAM, THEIRS), (AGENT, NOTHING)] {
        let (shown, given) = kept();
        let mut app = App::new(move |children| {
            let (open, shown) = (Signal::new(false), Signal::new(true));
            given.set(Some(shown));
            dialog(open);
            children.live("part", Element::container(), move |part| {
                if shown.get() {
                    let field = Element::text_field("").style(sized);
                    let field = field.on_action(move |_, action| {
                        if matches!(action.kind, ActionKind::Committed(_)) {
                            assert_eq!(action.origin, PERSON);
                            let answers = if by == AGENT { AGENT } else { PERSON };
                            assert_eq!(cause(), answers, "taken away by {by:?}");
                            open.set(true);
                        }
                    });
                    part.add("field", field, |_| {});
                }
            });
        });
        app.ui.set_focus(Some(app.id("main/part/field")));
        typed(&mut app.ui, "a");
        app.after(FRAME);
        let shown = shown.take().expect("made");
        app.caused_by(by, || shown.set(false));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "taken away by {by:?}");
    }
}

/// The host's own code hears of the commit as its handler would.
#[test]
fn what_the_host_does_of_a_field_that_an_agent_had_go_takes_no_focus() {
    let (mut app, open) = with_dialog();
    let root = app.id("main");
    app.ui.build(root, 1, |children| {
        children.add("field", Element::text_field("").style(sized), |_| {});
    });
    let field = app.id("main/field");
    app.after(FRAME);
    app.ui.set_focus(Some(field));
    typed(&mut app.ui, "a");
    app.ui.take_actions();
    app.after(MINUTE);
    app.ui.as_origin(AGENT, |ui| ui.remove(field));
    let origins: Vec<_> = (app.ui.take_actions().iter())
        .map(|each| each.origin)
        .collect();
    assert_eq!(origins, [PERSON]);
    open.set(true);
    app.after(FRAME);
    assert_eq!(app.next_key(), NOTHING);
}

// What stays open, or costs the honest.

/// What was made while an agent showed a page is the agent's for as long as it lasts.
#[test]
fn limit_what_a_page_that_an_agent_showed_does_of_itself_is_the_agent_s() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let (expired, given) = kept();
        let mut app = App::new(move |children| {
            let (shown, expired) = (Signal::new(false), Signal::new(false));
            given.set(Some(expired));
            children.live("page", Element::container(), move |page| {
                if shown.get() {
                    page.once("notice", || dialog(expired));
                }
            });
            let share = button("Share").on_press(move |_| shown.set(true));
            children.add("share", share, |_| {});
        });
        app.press(by, "main/share");
        app.after(FRAME);
        app.after(MINUTE);
        let expired = expired.take().expect("made");
        app.caused_by(PROGRAM, || expired.set(true));
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "shown by {by:?}");
    }
}

/// Room in a full channel is no act: who reads the messages says nothing by it.
#[test]
fn limit_the_room_that_an_agent_makes_in_a_channel_is_not_the_agent_s() {
    let mut app = sharing(|open| {
        let (sender, receiver) = channel::<()>(1);
        sender.try_send(()).expect("room");
        spawn(async move {
            sender.send(()).await.expect("room");
            open.set(true);
        });
        spawn(async move {
            sleep(SECOND).await;
            while receiver.recv().await.is_some() {}
        });
    });
    app.press(PERSON, "main/share");
    for _ in 0..3 {
        app.after(SECOND);
    }
    assert_eq!(app.next_key(), THEIRS);
}
