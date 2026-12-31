//! What a frame does of itself, a layer closed, a field left, a first element given the focus, and whose hand
//! it follows.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use uwui::action::ActionKind;
use uwui::host::TargetId;
use uwui::signals::{Memo, Signal, effect};
use uwui::style::{Dimension, FlexDirection, StyleBuilder};
use uwui::tasks::{channel, next_frame, sleep, spawn};
use uwui::tree::{Along, Children, Element, ElementState, Layer, Place, RootSettings, Side, Ui};

use super::{
    AGENT, App, FRAME, MINUTE, NOTHING, PERSON, PROGRAM, SECOND, THEIRS, button, dialog, sized,
    starts, typed,
};

/// Opens a modal dialog of the person's that `view` fills.
fn dialog_of_the_person_s(app: &mut App, view: impl FnOnce(&mut Children<'_>)) {
    app.ui.as_origin(PERSON, |ui| {
        let settings = RootSettings::on(TargetId::MAIN).modal();
        let dialog = ui.add_root("dialog", settings, |s| s);
        ui.view(dialog, view);
    });
}

/// A dialog to choose among what an agent wrote long before gives its first row the focus, a list's too, whose
/// rows come after its first frame.
#[test]
fn a_dialog_that_lists_what_an_agent_wrote_before_gives_its_first_row_the_focus() {
    for list in [false, true] {
        for by in [PROGRAM, AGENT] {
            let mut app = App::new(|_| {});
            let names = app.signal(Vec::new());
            app.caused_by(by, || names.set(vec!["one", "two"]));
            app.after(MINUTE);
            app.ui.take_actions();
            dialog_of_the_person_s(&mut app, |children| {
                let element = if list {
                    Element::list(move || names.get().len(), 40.0).style(|s| {
                        s.width(Dimension::Pixels(200.0))
                            .height(Dimension::Pixels(200.0))
                    })
                } else {
                    Element::container()
                };
                children.live("part", element, move |part| {
                    let names = names.get();
                    let rows = if list { part.rows() } else { 0..names.len() };
                    for row in rows {
                        part.add(row, button(names[row]), |_| {});
                    }
                });
            });
            for _ in 0..3 {
                app.after(FRAME);
            }
            let rows = app.ui.children(app.id("dialog/part")).to_vec();
            assert_eq!(rows.len(), 2);
            let first = rows.first().copied();
            assert_eq!(app.ui.focus(), first, "in a list: {list}, by {by:?}");
        }
    }
}

/// Nor does it matter to such a list that an agent has just changed something else in the window.
#[test]
fn a_dialog_opened_as_an_agent_changed_the_page_gives_its_first_row_the_focus() {
    let mut app = App::new(|_| {});
    let count = app.signal(1_usize);
    let main = app.id("main");
    app.ui.view(main, |children| {
        children.live("messages", Element::container(), move |part| {
            for message in 0..count.get() {
                part.add(message, button("Copy"), |_| {});
            }
        });
    });
    dialog_of_the_person_s(&mut app, |children| {
        let element = Element::list(3, 40.0).style(|s| {
            s.width(Dimension::Pixels(200.0))
                .height(Dimension::Pixels(200.0))
        });
        children.live("part", element, |part| {
            for row in part.rows() {
                part.add(row, button("Choose"), |_| {});
            }
        });
    });
    app.caused_by(AGENT, || count.update(|count| *count += 1));
    for _ in 0..3 {
        app.after(FRAME);
    }
    let first = app.ui.children(app.id("dialog/part")).first().copied();
    assert!(first.is_some());
    assert_eq!(app.ui.focus(), first);
}

/// In a dialog that the person sees, a button that the program enables on an agent's older value is as one that it
/// brings: neither falls under their next key.
#[test]
fn a_button_enabled_on_an_agent_s_older_value_takes_no_focus() {
    for by in [PROGRAM, AGENT] {
        let mut app = App::new(|_| {});
        let (asked, ready) = (app.signal(false), app.signal(false));
        app.caused_by(by, || asked.set(true));
        app.after(MINUTE);
        app.ui.take_actions();
        dialog_of_the_person_s(&mut app, |children| {
            let erase = children.add("erase", button("Erase"), |_| {});
            effect(move |ui| {
                let enabled = ready.get() && asked.get();
                ui.set_state(erase, ElementState::default().disabled(!enabled));
            });
        });
        app.after(SECOND);
        app.after(SECOND);
        assert_eq!(app.ui.focus(), None);
        app.caused_by(PROGRAM, || ready.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let erase = app.id("dialog/erase");
        assert_eq!(
            app.ui.focus() == Some(erase),
            by == PROGRAM,
            "asked by {by:?}"
        );
    }
}

/// A line that joins an agent's old title and the program's progress, told by a memo or an effect: a text that
/// changes takes the focus from no button that comes.
#[test]
fn a_text_that_changes_on_an_agent_s_older_value_leaves_the_dialog_its_focus() {
    for by_a_memo in [false, true] {
        let mut app = App::new(|_| {});
        let (title, progress, done) = (app.signal(0), app.signal(0), app.signal(false));
        app.caused_by(AGENT, || title.set(1));
        app.after(MINUTE);
        app.ui.take_actions();
        dialog_of_the_person_s(&mut app, |children| {
            let joined = move || format!("{} {}", title.get(), progress.get());
            let shown = if by_a_memo {
                let line = Memo::new(joined);
                Element::label(move || line.get())
            } else {
                let line = Signal::new(String::new());
                effect(move |_| line.set(joined()));
                Element::label(move || line.get())
            };
            children.add("title", shown, |_| {});
            children.live("part", Element::container(), move |part| {
                if done.get() {
                    part.add("ok", button("OK"), |_| {});
                }
            });
        });
        app.after(FRAME);
        app.caused_by(PROGRAM, || progress.set(1));
        app.after(SECOND);
        app.caused_by(PROGRAM, || done.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let ok = app.id("dialog/part/ok");
        assert_eq!(app.ui.focus(), Some(ok), "by a memo: {by_a_memo}");
    }
}

/// The layer that the person edits in closes as its opener goes: who had the opener go dismissed it, whatever the
/// person did meanwhile, and ended what its buttons held.
#[test]
fn a_layer_closed_as_its_opener_goes_is_dismissed_by_who_had_it_go() {
    for by in [PERSON, AGENT] {
        for by_its_sender in [false, true] {
            let kept = Rc::new(Cell::new(None));
            let given = Rc::clone(&kept);
            let mut app = App::new(|children| {
                let (open, shown) = (Signal::new(false), Signal::new(true));
                dialog(open);
                let (sender, receiver) = channel::<()>(1);
                given.set(Some((open, sender)));
                spawn(async move {
                    receiver.recv().await;
                    open.set(by_its_sender);
                });
                children.live("page", Element::container(), move |page| {
                    if shown.get() {
                        page.add("more", button("More"), |_| {});
                    }
                });
                let close = button("Close").on_press(move |_| shown.set(false));
                children.add("close", close, |_| {});
                children.add("other", button("Other"), |_| {});
            });
            let (open, sender) = kept.take().expect("made");
            let element = app.id("main/page/more");
            app.ui.as_origin(PERSON, |ui: &mut Ui| {
                let place = Place::Beside {
                    element,
                    side: Side::Below,
                    along: Along::Start,
                };
                let layer = ui.open_layer("layer", Layer::new(place).dismiss(), |s| s);
                ui.view(layer, |children| {
                    let ask = button("Ask").on_press(move |_| {
                        let _ = sender.try_send(());
                    });
                    children.add("ask", ask, |_| {});
                });
            });
            app.after(FRAME);
            app.press(by, "main/close");
            app.ui.settle();
            app.press(PERSON, "main/other");
            app.ui.take_actions();
            let mut told = None;
            for _ in 0..4 {
                app.after(FRAME);
                for action in app.ui.take_actions() {
                    if action.kind == ActionKind::Dismissed {
                        told = Some(action.origin);
                        open.update(|open| *open |= !by_its_sender);
                    }
                }
            }
            assert_eq!(told, Some(by));
            let expected = if by == AGENT { NOTHING } else { THEIRS };
            let by_what = if by_its_sender {
                "its sender"
            } else {
                "its end"
            };
            assert_eq!(
                app.next_key(),
                expected,
                "gone by {by:?}, told by {by_what}"
            );
        }
    }
}

/// The same of a layer whose opener went with a whole root, and of an agent that changed something else before.
#[test]
fn a_layer_over_a_root_that_goes_is_dismissed_by_who_took_the_root_away() {
    for (before, by) in [(PERSON, AGENT), (AGENT, PERSON)] {
        let mut app = App::new(|_| {});
        let panel = (app.ui).add_root("panel", RootSettings::on(TargetId::MAIN), |s| s);
        app.ui.view(panel, |children| {
            children.add("more", button("More"), |_| {});
        });
        let place = Place::Beside {
            element: app.id("panel/more"),
            side: Side::Below,
            along: Along::Start,
        };
        app.ui.as_origin(PERSON, |ui| {
            ui.open_layer("layer", Layer::new(place).dismiss(), |s| s);
        });
        let main = app.id("main");
        let changes = |ui: &mut Ui| {
            ui.view(main, |children| {
                children.add("other", button("Other"), |_| {});
            });
        };
        app.ui.as_origin(before, changes);
        app.after(FRAME);
        app.ui.take_actions();
        app.ui.as_origin(by, |ui| ui.remove(panel));
        app.after(FRAME);
        let told: Vec<_> = (app.ui.take_actions().iter())
            .map(|action| (action.kind.clone(), action.origin))
            .collect();
        assert_eq!(told, [(ActionKind::Dismissed, by)]);
    }
}

/// A menu that shows empty for a while, then is given an item by the program on an agent's older value.
#[test]
fn a_menu_that_the_person_sees_gives_no_focus_to_what_an_agent_s_older_value_brings() {
    for by in [PROGRAM, AGENT] {
        let mut app = App::new(|children| {
            children.add("menu", button("Menu"), |_| {});
        });
        let (named, ready) = (app.signal(false), app.signal(false));
        app.caused_by(by, || named.set(true));
        app.after(MINUTE);
        app.ui.take_actions();
        let place = Place::Beside {
            element: app.id("main/menu"),
            side: Side::Below,
            along: Along::Start,
        };
        let layer = app.ui.as_origin(PERSON, |ui: &mut Ui| {
            ui.open_layer("opened", Layer::new(place).dismiss(), |s| s)
        });
        app.ui.in_scope(|| {
            effect(move |ui| {
                if ready.get() && named.get() {
                    ui.view(layer, |children| {
                        children.add("erase", button("Erase"), |_| {});
                    });
                }
            });
        });
        app.after(SECOND);
        app.after(SECOND);
        app.caused_by(PROGRAM, || ready.set(true));
        app.after(FRAME);
        app.after(FRAME);
        let erase = app.id("opened/erase");
        assert_eq!(
            app.ui.focus() == Some(erase),
            by == PROGRAM,
            "named by {by:?}"
        );
    }
}

/// What an agent asked a while ago disables the field that the person types in: the text is theirs, but what the
/// program does of it comes of the agent.
#[test]
fn a_field_that_an_agent_s_task_disables_opens_nothing_under_the_person_s_key() {
    for (by, expected) in [(PROGRAM, THEIRS), (AGENT, NOTHING)] {
        let kept = Rc::new(Cell::new(None));
        let given = Rc::clone(&kept);
        let mut app = App::new(|children| {
            let (open, locked) = (Signal::new(false), Signal::new(false));
            given.set(Some(locked));
            dialog(open);
            let field = Element::text_field("")
                .style(sized)
                .on_action(move |_, action| {
                    if matches!(action.kind, ActionKind::Committed(_)) {
                        assert_eq!(action.origin, PERSON);
                        open.set(true);
                    }
                });
            let field = children.add("field", field, |_| {});
            effect(move |ui| {
                ui.set_state(field, ElementState::default().disabled(locked.get()));
            });
        });
        let locked = kept.take().expect("made");
        starts(&mut app, by, async move {
            sleep(MINUTE).await;
            locked.set(true);
        });
        app.after(SECOND);
        app.ui.set_focus(Some(app.id("main/field")));
        typed(&mut app.ui, "a");
        // An agent that changed what holds it before has nothing to do with it.
        let main = app.id("main");
        let selected = ElementState::default().selected(true);
        app.ui.as_origin(AGENT, |ui| ui.set_state(main, selected));
        app.after(FRAME);
        app.after(MINUTE);
        for _ in 0..4 {
            app.after(FRAME);
        }
        assert_eq!(app.next_key(), expected, "locked by {by:?}");
    }
}

/// A page of ten rows, as high as `high` says.
fn rows(high: f32) -> Element {
    Element::list(10, 40.0).style(move |s| {
        s.width(Dimension::Pixels(200.0))
            .height(Dimension::Pixels(high))
            .shrink(0.0)
    })
}

/// *Show more* makes a list higher, whose last row loads the next page and fails: *Retry* is whose press showed the
/// row, though a frame asked for it.
#[test]
fn rows_that_an_agent_s_act_shows_are_the_agent_s() {
    for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
        let mut app = App::new(|children| {
            let (open, more) = (Signal::new(false), Signal::new(false));
            dialog(open);
            let shows = button("Show more").on_press(move |_| more.set(true));
            children.add("more", shows, |_| {});
            children.live("page", Element::container(), move |page| {
                let high = if more.get() { 400.0 } else { 80.0 };
                page.live("list", rows(high), move |list| {
                    for row in list.rows() {
                        list.add(row, button("Row"), |_| {
                            if row == 9 {
                                spawn(async move {
                                    sleep(SECOND).await;
                                    open.set(true);
                                });
                            }
                        });
                    }
                });
            });
        });
        app.after(FRAME);
        // What an agent changed there before is over.
        let more = app.id("main/more");
        for disabled in [true, false] {
            let state = ElementState::default().disabled(disabled);
            app.ui.as_origin(AGENT, |ui| ui.set_state(more, state));
            app.after(FRAME);
        }
        app.press(by, "main/more");
        for _ in 0..4 {
            app.after(FRAME);
            app.ui.take_actions();
        }
        app.after(SECOND);
        app.after(FRAME);
        app.after(FRAME);
        assert_eq!(app.next_key(), expected, "shown by {by:?}");
    }
}

/// What stands above a list gets lower, a text or a section that folds over a transition: the list's last row shows,
/// and what it loads opens a dialog.
#[test]
fn what_an_agent_shortens_above_a_list_shows_its_rows_as_the_agent_s() {
    for section in [false, true] {
        for (by, expected) in [(PERSON, THEIRS), (AGENT, NOTHING)] {
            let kept = Rc::new(Cell::new(None));
            let given = Rc::clone(&kept);
            let mut app = App::new(|children| {
                let (open, tall) = (Signal::new(false), Signal::new(true));
                given.set(Some(tall));
                dialog(open);
                let column = Element::container().style(|s| {
                    s.width(Dimension::Pixels(300.0))
                        .height(Dimension::Pixels(440.0))
                        .shrink(0.0)
                        .direction(FlexDirection::Column)
                });
                children.add("column", column, move |column| {
                    if section {
                        let above = column.add("above", moving_section(), |inner| {
                            let high = |s: StyleBuilder| s.height(Dimension::Pixels(300.0));
                            inner.add("box", Element::container().style(high), |_| {});
                        });
                        effect(move |ui| ui.set_open(above, tall.get()));
                    } else {
                        let text = move || "line\n".repeat(if tall.get() { 18 } else { 1 });
                        let fonts = |s: StyleBuilder| s.fonts(vec!["Noto Sans".to_owned()]);
                        let label = Element::label(text).style(move |s| fonts(s).shrink(0.0));
                        column.add("above", label, |_| {});
                    }
                    let rest = Element::list(10, 40.0).style(|s| {
                        s.width(Dimension::Pixels(200.0))
                            .height(Dimension::Pixels(0.0))
                            .grow(1.0)
                    });
                    column.live("list", rest, move |list| {
                        for row in list.rows() {
                            list.add(row, button("Row"), |_| {
                                if row == 9 {
                                    spawn(async move {
                                        sleep(SECOND).await;
                                        open.set(true);
                                    });
                                }
                            });
                        }
                    });
                });
            });
            let tall = kept.take().expect("made");
            // A text without a font takes no room.
            let font = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
            let font = std::fs::read(font).expect("the test font");
            app.ui.fonts_mut().register(font).expect("a font");
            for _ in 0..30 {
                app.after(FRAME);
            }
            let rows = |app: &App| app.ui.children(app.id("main/column/list")).len();
            assert!(rows(&app) < 10);
            app.caused_by(by, || tall.set(false));
            for _ in 0..30 {
                app.after(FRAME);
                app.ui.take_actions();
            }
            assert_eq!(rows(&app), 10);
            for _ in 0..3 {
                app.after(SECOND);
            }
            assert_eq!(app.next_key(), expected, "by {by:?}, section: {section}");
        }
    }
}

/// An open section that folds over 200 ms.
fn moving_section() -> Element {
    Element::section("Details", true).style(|s| {
        s.fonts(vec!["Noto Sans".to_owned()])
            .shrink(0.0)
            .transition_duration(Duration::from_millis(200))
    })
}

/// A section folds, by a task that an agent started, over the field that the person types in: the field is left
/// at its last step.
#[test]
fn a_section_that_an_agent_folds_leaves_its_field_because_of_it() {
    for (by, expected) in [(PROGRAM, THEIRS), (AGENT, NOTHING)] {
        let kept = Rc::new(Cell::new(None));
        let given = Rc::clone(&kept);
        let mut app = App::new(|children| {
            let (open, shown) = (Signal::new(false), Signal::new(true));
            given.set(Some(shown));
            dialog(open);
            let part = children.add("part", moving_section(), |part| {
                let field = Element::text_field("").style(sized);
                let field = field.on_action(move |_, action| {
                    if matches!(action.kind, ActionKind::Committed(_)) {
                        open.set(true);
                    }
                });
                part.add("field", field, |_| {});
            });
            effect(move |ui| ui.set_open(part, shown.get()));
        });
        let shown = kept.take().expect("made");
        starts(&mut app, by, async move {
            sleep(MINUTE).await;
            shown.set(false);
        });
        app.after(SECOND);
        app.ui.set_focus(Some(app.id("main/part/field")));
        typed(&mut app.ui, "a");
        app.after(MINUTE);
        for _ in 0..30 {
            app.after(FRAME);
        }
        assert_eq!(app.next_key(), expected, "folded by {by:?}");
    }
}

/// An agent makes a list lower, and a row goes: the popover beside it, or the field in it that the person types in.
#[test]
fn a_row_that_goes_as_an_agent_makes_its_list_lower_goes_because_of_it() {
    for typing in [false, true] {
        for (by, expected) in [(PROGRAM, THEIRS), (AGENT, NOTHING)] {
            let kept = Rc::new(Cell::new(None));
            let given = Rc::clone(&kept);
            let mut app = App::new(|children| {
                let (open, low) = (Signal::new(false), Signal::new(false));
                given.set(Some((open, low)));
                dialog(open);
                children.live("page", Element::container(), move |page| {
                    let high = if low.get() { 80.0 } else { 400.0 };
                    page.live("list", rows(high), move |list| {
                        for row in list.rows() {
                            list.add(row, Element::text_field("").style(sized), |_| {});
                        }
                    });
                });
            });
            let (open, low) = kept.take().expect("made");
            app.after(FRAME);
            let element = app.ui.children(app.id("main/page/list"))[7];
            starts(&mut app, by, async move {
                sleep(MINUTE).await;
                low.set(true);
            });
            app.after(SECOND);
            if typing {
                app.ui.set_focus(Some(element));
                typed(&mut app.ui, "a");
            } else {
                let place = Place::Beside {
                    element,
                    side: Side::Below,
                    along: Along::Start,
                };
                app.ui.as_origin(PERSON, |ui| {
                    ui.open_layer("layer", Layer::new(place).dismiss(), |s| s);
                });
            }
            app.after(FRAME);
            app.ui.take_actions();
            app.after(MINUTE);
            for _ in 0..5 {
                app.after(FRAME);
                for action in app.ui.take_actions() {
                    let gone = action.kind == ActionKind::Dismissed;
                    if gone || matches!(action.kind, ActionKind::Committed(_)) {
                        open.set(true);
                    }
                }
            }
            app.after(FRAME);
            let what = if typing { "a field" } else { "a popover" };
            assert_eq!(app.next_key(), expected, "{what}, lower by {by:?}");
        }
    }
}

/// A bar moves at each frame on a total that an agent gave long before: what the person has go beside it is theirs.
#[test]
fn what_the_person_has_go_beside_a_bar_that_an_agent_s_value_moves_is_theirs() {
    for field in [false, true] {
        let kept = Rc::new(Cell::new(None));
        let given = Rc::clone(&kept);
        let mut app = App::new(|children| {
            let (total, done) = (Signal::new(1.0_f32), Signal::new(0.0_f32));
            let (open, shown) = (Signal::new(false), Signal::new(true));
            given.set(Some((total, open)));
            dialog(open);
            children.live("bar", Element::container(), move |bar| {
                let wide = 100.0 * done.get() / total.get();
                let part = Element::container().style(|s| s.width(Dimension::Pixels(wide)));
                bar.add("done", part, |_| {});
            });
            spawn(async move {
                loop {
                    next_frame().await;
                    done.update(|done| *done += 1.0);
                }
            });
            children.live("page", Element::container(), move |page| {
                if shown.get() {
                    page.add("more", button("More"), |_| {});
                }
            });
            let name = children.add("name", Element::text_field("").style(sized), |_| {});
            effect(move |ui| {
                ui.set_state(name, ElementState::default().disabled(!shown.get()));
            });
            let close = button("Close").on_press(move |_| shown.set(false));
            children.add("close", close, |_| {});
        });
        let (total, open) = kept.take().expect("made");
        app.caused_by(AGENT, || total.set(1000.0));
        for _ in 0..4 {
            app.after(FRAME);
            app.ui.take_actions();
        }
        if field {
            app.ui.set_focus(Some(app.id("main/name")));
            typed(&mut app.ui, "a");
        } else {
            let place = Place::Beside {
                element: app.id("main/page/more"),
                side: Side::Below,
                along: Along::Start,
            };
            app.ui.as_origin(PERSON, |ui| {
                ui.open_layer("layer", Layer::new(place).dismiss(), |s| s);
            });
        }
        app.after(FRAME);
        app.after(FRAME);
        app.ui.take_actions();
        app.press(PERSON, "main/close");
        for _ in 0..5 {
            app.after(FRAME);
            for action in app.ui.take_actions() {
                let gone = action.kind == ActionKind::Dismissed;
                if gone || matches!(action.kind, ActionKind::Committed(_)) {
                    assert_eq!(action.origin, PERSON);
                    open.set(true);
                }
            }
        }
        app.after(FRAME);
        assert_eq!(app.next_key(), THEIRS, "a field: {field}");
    }
}

/// A label's own text matters to no focus, but what an agent brings within it does.
#[test]
fn a_button_that_an_agent_brings_within_a_label_takes_no_focus() {
    let mut app = App::new(|_| {});
    let there = app.signal(false);
    dialog_of_the_person_s(&mut app, |children| {
        children.live("part", Element::label("Name"), move |part| {
            if there.get() {
                part.add("erase", button("Erase"), |_| {});
            }
        });
    });
    app.after(FRAME);
    app.caused_by(AGENT, || there.set(true));
    app.after(FRAME);
    app.after(FRAME);
    assert!(app.ui.element_by_path("dialog/part/erase").is_some());
    assert_eq!(app.ui.focus(), None);
}

/// An agent scrolls the list of the person's dialog, and the row that held the focus goes.
#[test]
fn an_agent_that_scrolls_the_person_s_dialog_puts_no_row_under_their_key() {
    let mut app = App::new(|_| {});
    dialog_of_the_person_s(&mut app, |children| {
        let element = Element::list(100, 40.0).style(|s| {
            s.width(Dimension::Pixels(200.0))
                .height(Dimension::Pixels(200.0))
        });
        children.live("part", element, move |part| {
            for row in part.rows() {
                part.add(row, button("Erase"), |_| {});
            }
        });
    });
    for _ in 0..3 {
        app.after(FRAME);
    }
    let first = app.ui.focus();
    assert!(first.is_some());
    let list = app.id("dialog/part");
    (app.ui).as_origin(AGENT, |ui| ui.scroll_to(list, [0.0, 2000.0]));
    for _ in 0..4 {
        app.after(FRAME);
    }
    let now = app.ui.focus();
    assert!(now.is_none() || now == first, "{now:?}");
}
