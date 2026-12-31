//! What the person asked, while an agent acts beside them: theirs for what was there as they asked, the
//! agent's for what it did since.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use uwui::action::Origin;
use uwui::host::{Event, Input, Person as _, TargetId};
use uwui::input::{Key, NamedKey};
use uwui::signals::{Signal, cause, effect};
use uwui::style::Dimension;
use uwui::tasks::{Sender, channel, latest, next_frame, sleep, spawn};
use uwui::time::EventTime;
use uwui::tree::{Along, Element, Layer, Place, RootSettings, Side};

use super::{
    AGENT, App, FRAME, MINUTE, NOTHING, PERSON, PROGRAM, SECOND, THEIRS, button, dialog, key,
    open_dialog, sized, typed, typing_app, with_dialog,
};

/// Starts `task` by an act of `by`'s.
fn starts(app: &mut App, by: Origin, task: impl Future<Output = ()> + 'static) {
    app.ui.as_origin(by, |ui| ui.in_scope(|| spawn(task)));
}

// The tasks of the person's.

/// A task of the person's in one interface has an effect of another start a loop, whose moments are not theirs:
/// it is older than all that an agent writes there, though the person typed since.
fn a_loop_started_from_another(types: bool) -> (bool, usize) {
    let mut app = App::new(|children| {
        children.add("field", Element::text_field("").style(sized), |_| {});
    });
    let open = app.signal(false);
    let (asked, go) = (app.signal(false), app.signal(false));
    app.ui.in_scope(|| {
        dialog(open);
        effect(move |_| {
            if go.get() {
                spawn(async move {
                    while !asked.get() {
                        sleep(SECOND).await;
                    }
                    open.set(true);
                });
            }
        });
    });
    app.after(FRAME);
    let mut other = App::new(|_| {});
    starts(&mut other, PERSON, async move { go.set(true) });
    other.after(FRAME);
    app.after(FRAME);
    app.after(FRAME);
    if types {
        app.ui.set_focus(Some(app.id("main/field")));
        typed(&mut app.ui, "a");
        app.ui.key(&key(Key::Named(NamedKey::Enter), None));
    }
    app.after(MINUTE);
    app.caused_by(AGENT, || asked.set(true));
    for _ in 0..3 {
        app.after(SECOND);
    }
    app.next_key()
}

#[test]
fn an_agent_s_later_value_read_by_a_loop_started_from_another_interface() {
    for types in [false, true] {
        let given = a_loop_started_from_another(types);
        assert_eq!(given, NOTHING, "the person typed there since: {types}");
    }
}

#[test]
fn a_task_started_from_another_interface_takes_no_field_that_the_person_types_in() {
    for from_another in [false, true] {
        let mut app = App::new(|children| {
            children.add("field", Element::text_field("").style(sized), |_| {});
        });
        let (open, go) = (app.signal(false), app.signal(false));
        app.ui.in_scope(|| {
            dialog(open);
            effect(move |_| {
                if go.get() {
                    spawn(async move {
                        sleep(MINUTE).await;
                        open.set(true);
                    });
                }
            });
        });
        app.after(FRAME);
        if from_another {
            let mut other = App::new(|_| {});
            starts(&mut other, PERSON, async move { go.set(true) });
            other.after(FRAME);
        } else {
            starts(&mut app, PERSON, async move { go.set(true) });
        }
        app.after(FRAME);
        app.after(FRAME);
        let field = app.id("main/field");
        app.ui.set_focus(Some(field));
        typed(&mut app.ui, "a");
        app.after(MINUTE * 2);
        app.after(FRAME);
        assert!(app.ui.element_by_path("dialog/send").is_some());
        assert_eq!(
            app.ui.focus(),
            Some(field),
            "from another interface: {from_another}"
        );
    }
}

/// Once the person typed again, what they started is the program's: on an agent's value, the agent's, one step on
/// too.
#[test]
fn what_the_person_s_task_read_of_an_agent_s_goes_with_what_it_starts() {
    for name in [
        "the task itself",
        "a task that it starts",
        "a message that it sends",
        "a handler's task",
    ] {
        let mut app = typing_app();
        let (asked, open) = (app.signal(false), app.signal(false));
        app.ui.in_scope(|| dialog(open));
        app.caused_by(AGENT, || asked.set(true));
        app.after(MINUTE);
        let acts = move || match name {
            "the task itself" => spawn(async move {
                let asked = asked.get();
                sleep(MINUTE).await;
                open.set(asked);
            }),
            "a task that it starts" => spawn(async move {
                let asked = asked.get();
                spawn(async move {
                    sleep(MINUTE).await;
                    open.set(asked);
                });
            }),
            "a message that it sends" => {
                let (sender, receiver) = channel::<bool>(1);
                spawn(async move {
                    sender.try_send(asked.get()).expect("room");
                });
                spawn(async move {
                    let asked = receiver.recv().await;
                    sleep(MINUTE).await;
                    open.set(asked == Some(true));
                });
            }
            _ => {
                let asked = asked.get();
                spawn(async move {
                    sleep(MINUTE).await;
                    open.set(asked);
                });
            }
        };
        app.ui.as_origin(PERSON, |ui| ui.in_scope(acts));
        app.after(FRAME);
        app.after(FRAME);
        app.after(FRAME);
        typed(&mut app.ui, "a");
        // They commit what they typed: nothing keeps the focus from the program any more.
        app.ui.key(&key(Key::Named(NamedKey::Enter), None));
        app.after(MINUTE);
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), NOTHING, "{name}");
    }
}

/// What an agent wrote before the person asked is theirs to use, though a loop that they started before it
/// ticks in the same frame.
#[test]
fn what_the_person_asks_beside_an_older_loop_of_theirs_is_theirs() {
    for older in [false, true] {
        let (mut app, open) = with_dialog();
        let (text, wanted, tick) = (app.signal(false), app.signal(false), app.signal(0));
        app.ui.in_scope(|| {
            effect(move |_| {
                if wanted.get() && text.get_untracked() {
                    open.set(true);
                }
            });
        });
        if older {
            starts(&mut app, PERSON, async move {
                loop {
                    next_frame().await;
                    tick.update(|tick| *tick += 1);
                }
            });
        }
        app.after(SECOND);
        app.caused_by(AGENT, || text.set(true));
        app.after(MINUTE);
        starts(&mut app, PERSON, async move { wanted.set(true) });
        for _ in 0..3 {
            app.after(FRAME);
        }
        assert_eq!(app.next_key(), THEIRS, "beside an older loop: {older}");
    }
}

/// The same of what the person's act in one interface starts in another.
#[test]
fn what_the_person_read_of_an_agent_s_goes_with_what_they_start_in_another_interface() {
    for (writes, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let mut app = typing_app();
        let open = app.signal(false);
        app.ui.in_scope(|| dialog(open));
        let mut other = App::new(|_| {});
        let asked = other.signal(false);
        other.caused_by(writes, || asked.set(true));
        other.after(MINUTE);
        other.caused_by(PERSON, || {
            let asked = asked.get();
            app.ui.in_scope(|| {
                spawn(async move {
                    sleep(MINUTE).await;
                    open.set(asked);
                });
            });
        });
        app.after(FRAME);
        typed(&mut app.ui, "a");
        app.ui.key(&key(Key::Named(NamedKey::Enter), None));
        app.after(MINUTE);
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "written by {writes:?}");
    }
}

/// Two tasks of the person's, begun apart, wake an effect in one round: it runs for each only where an agent
/// wrote between their beginnings.
#[test]
fn what_two_tasks_of_the_person_s_wake_runs_once_unless_an_agent_wrote_between() {
    for (by, expected) in [(PROGRAM, 1), (AGENT, 2)] {
        let mut app = App::new(|_| {});
        let (ticks, other, runs) = (app.signal(0), app.signal(0), Rc::new(Cell::new(0)));
        let counted = Rc::clone(&runs);
        app.ui.in_scope(|| {
            effect(move |_| {
                ticks.get();
                counted.set(counted.get() + 1);
            });
        });
        starts(&mut app, PERSON, async move {
            sleep(MINUTE).await;
            ticks.update(|ticks| *ticks += 1);
        });
        app.after(FRAME);
        app.caused_by(by, || other.set(1));
        app.after(FRAME);
        starts(&mut app, PERSON, async move {
            sleep(MINUTE).await;
            ticks.update(|ticks| *ticks += 1);
        });
        app.after(FRAME);
        runs.set(0);
        app.after(MINUTE * 2);
        assert_eq!(runs.get(), expected, "{by:?} wrote between");
    }
}

// What ends, or is sent.

/// An agent's press holds the sender in work that goes on, by a thread or a task; the person waits on the
/// channel since; it ends.
#[test]
fn a_channel_that_an_agent_s_work_ends_ends_when_it_does() {
    type Way = fn(Sender<()>, std::sync::mpsc::Receiver<()>);
    let ways: [(&str, Way); 3] = [
        ("a press", |_, _| {}),
        ("a thread of the agent's press", |sender, end| {
            let sender = sender.clone();
            std::thread::spawn(move || {
                let _ = end.recv();
                drop(sender);
            });
        }),
        ("a task of the agent's press", |sender, _| {
            spawn(async move {
                sleep(MINUTE).await;
                drop(sender);
            });
        }),
    ];
    for (name, way) in ways {
        let by_a_press = name == "a press";
        let (mut app, open) = with_dialog();
        let (sender, receiver) = channel::<()>(4);
        let (end, ends) = std::sync::mpsc::channel();
        let mut sender = Some(sender);
        if !by_a_press {
            let sender = sender.take().expect("not taken");
            app.ui
                .as_origin(AGENT, |ui| ui.in_scope(|| way(sender, ends)));
        }
        app.after(SECOND);
        // The person asks for it, and waits.
        starts(&mut app, PERSON, async move {
            while receiver.recv().await.is_some() {}
            open.set(true);
        });
        app.after(SECOND);
        if by_a_press {
            app.caused_by(AGENT, || drop(sender.take()));
        }
        drop(end);
        std::thread::sleep(Duration::from_millis(100));
        app.after(MINUTE);
        app.after(MINUTE);
        app.after(FRAME);
        assert_eq!(app.next_key(), NOTHING, "{name}");
    }
}

/// The same of the receiver, whose end a send learns.
#[test]
fn a_receiver_that_an_agent_s_task_lets_go_closes_when_it_does() {
    let (mut app, open) = with_dialog();
    let (sender, receiver) = latest::<()>();
    starts(&mut app, AGENT, async move {
        sleep(MINUTE).await;
        drop(receiver);
    });
    app.after(SECOND);
    starts(&mut app, PERSON, async move {
        while sender.send(()).is_ok() {
            sleep(SECOND).await;
        }
        open.set(true);
    });
    app.after(MINUTE);
    app.after(SECOND);
    app.after(SECOND);
    assert_eq!(app.next_key(), NOTHING);
}

/// An agent closes a page whose button holds the last sender, and the person presses before the next frame.
#[test]
fn a_sender_that_a_button_held_ends_for_who_had_the_button_go() {
    for between in [false, true] {
        let mut app = App::new(|children| {
            let (open, shown) = (Signal::new(false), Signal::new(true));
            dialog(open);
            let (sender, receiver) = channel::<()>(4);
            spawn(async move {
                receiver.recv().await;
                open.set(true);
            });
            let sender = Rc::new(RefCell::new(Some(sender)));
            children.live("page", Element::container(), move |page| {
                if shown.get()
                    && let Some(sender) = sender.borrow_mut().take()
                {
                    let ask = button("Ask").on_press(move |_| {
                        let _ = sender.try_send(());
                    });
                    page.add("ask", ask, |_| {});
                }
            });
            children.add(
                "close",
                button("Close").on_press(move |_| shown.set(false)),
                |_| {},
            );
            children.add("other", button("Other"), |_| {});
        });
        app.after(FRAME);
        app.press(AGENT, "main/close");
        app.ui.take_actions();
        if between {
            app.press(PERSON, "main/other");
            assert_eq!(app.ui.take_actions().len(), 1);
        }
        for _ in 0..4 {
            app.after(FRAME);
        }
        assert_eq!(
            app.next_key(),
            NOTHING,
            "the person pressed between: {between}"
        );
    }
}

/// A sender that a press of the person's made, cloned by a task that they began before it.
#[test]
fn a_sender_cloned_by_an_older_task_of_the_person_s_is_as_old_as_the_task() {
    for by_a_thread in [false, true] {
        let (mut app, open) = with_dialog();
        let asked = app.signal(false);
        let held: Rc<RefCell<Option<Sender<()>>>> = Rc::default();
        let given = Rc::clone(&held);
        starts(&mut app, PERSON, async move {
            sleep(MINUTE).await;
            let sender = given.borrow().clone().expect("made");
            if by_a_thread {
                let sent = std::thread::spawn(move || sender.try_send(()).is_ok());
                assert!(sent.join().expect("no panic"));
            } else {
                sender.try_send(()).expect("room");
            }
        });
        app.after(SECOND);
        app.caused_by(AGENT, || asked.set(true));
        app.after(SECOND);
        app.ui.as_origin(PERSON, |ui| {
            ui.in_scope(|| {
                let (sender, receiver) = channel::<()>(4);
                *held.borrow_mut() = Some(sender);
                spawn(async move {
                    receiver
                        .each(|()| {
                            if asked.get() {
                                open.set(true);
                            }
                        })
                        .await;
                });
            });
        });
        app.after(MINUTE);
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), NOTHING, "by a thread: {by_a_thread}");
    }
}

/// A task of the person's asks the clipboard long after it began, and an agent wrote between.
#[test]
fn a_clipboard_s_text_asked_by_an_older_task_of_the_person_s_is_as_old_as_the_task() {
    for by_the_clipboard in [false, true] {
        let (mut app, open) = with_dialog();
        let (asked, tick) = (app.signal(false), app.signal(0));
        app.ui.in_scope(|| {
            effect(move |ui| {
                if tick.get() == 0 {
                } else if by_the_clipboard {
                    let _ = ui.read_clipboard();
                } else if asked.get_untracked() {
                    open.set(true);
                }
            });
        });
        starts(&mut app, PERSON, async move {
            sleep(MINUTE).await;
            tick.set(1);
        });
        app.after(SECOND);
        app.caused_by(AGENT, || asked.set(true));
        app.after(MINUTE);
        app.after(FRAME);
        for read in app.ui.outputs(TargetId::MAIN).clipboard_reads {
            app.ui.take_actions();
            let answer = Input::ClipboardText {
                read,
                text: Some("pasted"),
            };
            let _ = app.ui.event(Event::new(
                TargetId::MAIN,
                EventTime::received(app.at),
                answer,
            ));
            assert_eq!(app.ui.take_actions().len(), 1);
            app.ui.in_scope(|| {
                if asked.get() {
                    open.set(true);
                }
            });
        }
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(
            app.next_key(),
            NOTHING,
            "by the clipboard: {by_the_clipboard}"
        );
    }
}

// The dialogs of the person's.

/// An agent brings a button before the one that holds the focus, which then goes.
#[test]
fn what_an_agent_brought_first_takes_no_focus_as_the_one_that_held_it_goes() {
    for (framed, by) in [(false, PROGRAM), (true, PROGRAM), (true, PERSON)] {
        let mut app = App::new(|_| {});
        let (brought, waits) = (app.signal(false), app.signal(true));
        app.ui.as_origin(PERSON, |ui| {
            let dialog = RootSettings::on(TargetId::MAIN).modal();
            let dialog = ui.add_root("dialog", dialog, |s| s);
            ui.view(dialog, |children| {
                children.live("part", Element::container(), move |part| {
                    if brought.get() {
                        part.add("send", button("Erase"), |_| {});
                    }
                });
                children.live("other", Element::container(), move |part| {
                    if waits.get() {
                        part.add("wait", button("Stop waiting"), |_| {});
                    }
                });
            });
        });
        app.after(FRAME);
        assert_eq!(app.ui.focus(), Some(app.id("dialog/other/wait")));
        app.caused_by(AGENT, || brought.set(true));
        if framed {
            app.after(FRAME);
        }
        app.caused_by(by, || waits.set(false));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(
            app.ui.focus(),
            None,
            "a frame between: {framed}, gone by {by:?}"
        );
    }
}

#[test]
fn rows_that_an_agent_brings_to_the_person_s_dialog_take_no_focus() {
    for list in [false, true] {
        let mut app = App::new(|_| {});
        let count = app.signal(0_usize);
        app.ui.as_origin(PERSON, |ui| {
            let dialog = RootSettings::on(TargetId::MAIN).modal();
            let dialog = ui.add_root("dialog", dialog, |s| s);
            ui.view(dialog, |children| {
                if list {
                    let element = Element::list(move || count.get(), 40.0).style(|s| {
                        s.width(Dimension::Pixels(200.0))
                            .height(Dimension::Pixels(200.0))
                    });
                    children.live("part", element, move |part| {
                        for row in part.rows() {
                            part.add(row, button("Erase"), |_| {});
                        }
                    });
                } else {
                    children.live("part", Element::container(), move |part| {
                        for row in 0..count.get() {
                            part.add(row, button("Erase"), |_| {});
                        }
                    });
                }
            });
        });
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.ui.focus(), None);
        app.caused_by(AGENT, || count.set(2));
        for _ in 0..3 {
            app.after(FRAME);
        }
        assert_eq!(app.ui.children(app.id("dialog/part")).len(), 2);
        assert_eq!(
            app.ui.focus(),
            None,
            "in a list: {list}, given by {:?}",
            app.ui.focus_given_by()
        );
    }
}

/// The person's dialog shows a progress beside a title, and its button once the program is done: whoever wrote the
/// title before it opened, the button takes the focus.
#[test]
fn a_dialog_of_the_person_s_that_shows_an_agent_s_old_title_gives_its_button_the_focus() {
    for by in [PERSON, AGENT] {
        let mut app = App::new(|_| {});
        let (title, progress, done) = (app.signal(0), app.signal(0), app.signal(false));
        app.caused_by(by, || title.set(1));
        app.after(MINUTE);
        app.ui.take_actions();
        app.ui.as_origin(PERSON, |ui| {
            let dialog = RootSettings::on(TargetId::MAIN).modal();
            let dialog = ui.add_root("dialog", dialog, |s| s);
            ui.view(dialog, |children| {
                let shown = move || format!("{} {}", title.get(), progress.get());
                children.add("title", Element::label(shown), |_| {});
                children.live("part", Element::container(), move |part| {
                    if done.get() {
                        part.add("ok", button("OK"), |_| {});
                    }
                });
            });
        });
        app.after(FRAME);
        app.caused_by(PROGRAM, || progress.set(1));
        app.after(SECOND);
        app.caused_by(PROGRAM, || done.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let ok = app.id("dialog/part/ok");
        assert_eq!(app.ui.focus(), Some(ok), "the title of {by:?}");
    }
}

#[test]
fn a_page_that_an_agent_showed_first_is_the_person_s_once_they_show_it_again() {
    // Nor does an agent that shows it again make it its own.
    for [first, then] in [[PERSON, PERSON], [AGENT, PERSON], [PERSON, AGENT]] {
        let kept = Rc::new(Cell::new(None));
        let given = Rc::clone(&kept);
        let mut app = App::new(move |children| {
            let (page, expired) = (Signal::new(0), Signal::new(false));
            given.set(Some((page, expired)));
            children.live("page", Element::container(), move |part| {
                if page.get() > 0 {
                    part.live("body", Element::container(), move |body| {
                        if expired.get() {
                            let ready = body.once("ready", || Signal::new(true));
                            body.once("dialog", || dialog(ready));
                        }
                    });
                }
            });
        });
        let (page, expired) = kept.take().expect("made");
        app.caused_by(first, || page.set(1));
        app.after(MINUTE);
        app.caused_by(then, || page.set(2));
        app.after(MINUTE);
        app.caused_by(PROGRAM, || expired.set(true));
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(
            app.next_key(),
            THEIRS,
            "shown by {first:?}, then by {then:?}"
        );
    }
}

/// What the program brings on an agent's older value takes the focus where the dialog opens on it, and not once
/// the person sees the dialog: they may be about to press.
#[test]
fn what_an_agent_s_older_value_brings_takes_the_focus_only_as_the_dialog_opens() {
    for shown in [false, true] {
        let mut app = App::new(|_| {});
        let (asked, ready) = (app.signal(false), app.signal(false));
        app.caused_by(AGENT, || asked.set(true));
        app.after(MINUTE);
        app.ui.take_actions();
        app.ui.as_origin(PERSON, |ui| {
            let dialog = RootSettings::on(TargetId::MAIN).modal();
            let dialog = ui.add_root("dialog", dialog, |s| s);
            ui.view(dialog, |children| {
                children.live("part", Element::container(), move |part| {
                    if ready.get() && asked.get() {
                        part.add("erase", button("Erase"), |_| {});
                    }
                });
            });
        });
        if shown {
            app.after(SECOND);
        }
        app.caused_by(PROGRAM, || ready.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let erase = app.id("dialog/part/erase");
        assert_eq!(
            app.ui.focus() == Some(erase),
            !shown,
            "shown before: {shown}"
        );
    }
}

/// A menu that the person opens takes the focus though the program fills it by what an agent wrote before.
#[test]
fn a_menu_of_the_person_s_that_shows_an_agent_s_old_text_takes_the_focus() {
    let mut app = App::new(|children| {
        children.add("menu", button("Menu"), |_| {});
    });
    let (named, ready) = (app.signal(false), app.signal(false));
    app.caused_by(AGENT, || named.set(true));
    app.after(MINUTE);
    app.ui.take_actions();
    let element = app.id("main/menu");
    app.ui.as_origin(PERSON, |ui| {
        let place = Place::Beside {
            element,
            side: Side::Below,
            along: Along::Start,
        };
        let layer = ui.open_layer("opened", Layer::new(place).dismiss(), |s| s);
        ui.view(layer, |children| {
            children.live("part", Element::container(), move |part| {
                if ready.get() && named.get() {
                    part.add("rename", button("Rename"), |_| {});
                }
            });
        });
    });
    app.caused_by(PROGRAM, || ready.set(true));
    app.after(FRAME);
    app.after(FRAME);
    assert_eq!(app.ui.focus(), Some(app.id("opened/part/rename")));
}

/// An effect of the program's meets an agent's hand in another interface, then has go what the person's dialog
/// held first.
#[test]
fn what_an_agent_wrote_in_another_interface_gives_no_focus_in_the_person_s_dialog() {
    for by in [PROGRAM, AGENT] {
        let mut other = App::new(|_| {});
        let asked = other.signal(false);
        other.caused_by(by, || asked.set(true));
        // Long before: the host answers it no more as it makes the effect.
        for _ in 0..3 {
            other.after(MINUTE);
            other.ui.take_actions();
        }
        let other = other.ui;
        let mut app = App::new(|_| {});
        let go = app.signal(false);
        app.ui.as_origin(PERSON, |ui| {
            let dialog = RootSettings::on(TargetId::MAIN).modal();
            let dialog = ui.add_root("dialog", dialog, |s| s);
            ui.view(dialog, |children| {
                children.add("wait", button("Stop waiting"), |_| {});
                children.add("erase", button("Erase"), |_| {});
            });
        });
        let wait = app.id("dialog/wait");
        app.ui.in_scope(|| {
            effect(move |ui| {
                if go.get() && other.in_scope(|| asked.get()) {
                    ui.remove(wait);
                }
            });
        });
        app.caused_by(PROGRAM, || go.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let erase = app.id("dialog/erase");
        assert_eq!(
            app.ui.focus() == Some(erase),
            by == PROGRAM,
            "written by {by:?}"
        );
    }
}

// The host's own code.

/// The person presses *Open*, and the host opens a dialog that shows what an agent wrote long before.
#[test]
fn a_host_s_dialog_that_the_person_asked_takes_the_focus_though_it_shows_an_agent_s_old_text() {
    for ticks in [false, true] {
        let mut app = App::new(|children| {
            children.add("open", button("Open"), |_| {});
        });
        let (title, tick) = (app.signal(String::new()), app.signal(0));
        app.caused_by(AGENT, || title.set("an agent's".to_owned()));
        for _ in 0..3 {
            app.after(MINUTE);
            app.ui.take_actions();
        }
        // A clock of the program's.
        app.ui.in_scope(|| {
            spawn(async move {
                loop {
                    sleep(SECOND).await;
                    tick.update(|tick| *tick += 1);
                }
            });
        });
        app.after(FRAME);
        app.ui.take_actions();
        if ticks {
            app.after(SECOND);
            app.after(SECOND);
        }
        app.press(PERSON, "main/open");
        assert_eq!(app.ui.take_actions().len(), 1);
        let settings = RootSettings::on(TargetId::MAIN).modal();
        let dialog = app.ui.add_root("dialog", settings, |s| s);
        app.ui.view(dialog, |children| {
            children.add("title", Element::label(move || title.get()), |_| {});
            children.add("send", button("Send"), |_| {});
        });
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), THEIRS, "a clock ticked since: {ticks}");
    }
}

/// The same of a host that takes its actions as the person acts, and not at each frame.
#[test]
fn what_an_agent_did_long_ago_is_no_part_of_what_the_person_asks() {
    for takes in [true, false] {
        let mut app = App::new(|children| {
            children.add("open", button("Open"), |_| {});
        });
        let silent = app.signal(0);
        app.caused_by(AGENT, || silent.set(1));
        for _ in 0..10 {
            app.after(MINUTE);
            if takes {
                app.ui.take_actions();
            }
        }
        assert_eq!(cause(), PROGRAM);
        app.press(PERSON, "main/open");
        assert_eq!(app.ui.take_actions().len(), 1);
        assert_eq!(cause(), PERSON, "taken at each frame: {takes}");
        open_dialog(&mut app.ui);
        app.after(FRAME);
        assert_eq!(app.next_key(), THEIRS, "taken at each frame: {takes}");
    }
}

/// The host hears an agent in one interface, and answers in another by its plain code.
#[test]
fn what_the_host_does_to_another_interface_in_answer_to_an_agent_is_the_agent_s() {
    type Way = fn(&mut App, Signal<bool>);
    let ways: [(&str, Way); 3] = [
        ("a dialog", |other, _| open_dialog(&mut other.ui)),
        ("a signal", |_, open| open.set(true)),
        ("a task", |other, open| {
            other.ui.in_scope(|| spawn(async move { open.set(true) }));
        }),
    ];
    for (name, way) in ways {
        let mut app = App::new(|children| {
            children.add("share", button("Share"), |_| {});
        });
        let (mut other, open) = with_dialog();
        app.after(FRAME);
        other.after(FRAME);
        app.ui.take_actions();
        other.ui.take_actions();
        app.press(AGENT, "main/share");
        assert_eq!(app.ui.take_actions().len(), 1);
        assert_eq!(cause(), AGENT);
        way(&mut other, open);
        other.after(FRAME);
        other.after(FRAME);
        assert_eq!(other.next_key(), NOTHING, "{name}");
    }
}
