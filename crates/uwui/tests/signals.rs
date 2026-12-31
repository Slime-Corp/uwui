//! Signals: what follows a value runs again as it changes, and nothing else; what makes a signal takes it
//! along as it goes; and what compiles and would stay silent is told.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use uwui::action::{Action, ActionKind, FieldValue, Intent, Origin};
use uwui::declaration::{Actions, Declaration};
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::input::{ButtonState, Key as Pressed, KeyCode, KeyEvent, NamedKey};
use uwui::shortcuts::Shortcuts;
use uwui::signals::{Memo, Signal, SignalList, effect, untracked};
use uwui::style::{Dimension, StyleBuilder};
use uwui::text::Fonts;
use uwui::theme::StyleSheet;
use uwui::time::{EventTime, Instant};
use uwui::tree::{Children, Element, ElementId, FrameStats, Kind, RootSettings, Ui};

const MAIN: TargetId = TargetId::MAIN;

struct App {
    ui: Ui,
    root: ElementId,
}

impl App {
    fn new(view: impl FnOnce(&mut Children<'_>)) -> Self {
        let mut app = Self::empty();
        app.ui.view(app.root, view);
        app.frame();
        app
    }

    fn empty() -> Self {
        let path = format!("{}/tests/fonts/NotoSans.ttf", env!("CARGO_MANIFEST_DIR"));
        let mut fonts = Fonts::new();
        fonts
            .register(std::fs::read(path).expect("the test font"))
            .expect("a font");
        let mut ui = Ui::new(fonts);
        let sheet = "every {\n    text { style { fonts \"Noto Sans\" } }\n}\n";
        let sheet = StyleSheet::from_text("test.style.kdl", sheet);
        ui.set_style(&[sheet], &[]).expect("a style");
        ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        Self { ui, root }
    }

    fn frame(&mut self) -> FrameStats {
        self.ui.frame(MAIN).1
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{path}"))
            .unwrap_or_else(|| panic!("no element at {path}"))
    }

    /// The text of the label at `path`.
    fn text(&self, path: &str) -> &str {
        match &self.ui.element(self.id(path)).expect("there").kind {
            Kind::Label(text) => text,
            other => panic!("{path} is {other:?}"),
        }
    }

    fn press(&mut self, path: &str) {
        let press = Action::new(Some(self.id(path)), ActionKind::Press, Origin::Person);
        self.ui.act(press);
    }

    fn typed(&mut self, text: &str) {
        for character in text.chars() {
            let logical = Pressed::Character(character.to_string());
            let event = KeyEvent::new(KeyCode::Unidentified, logical, ButtonState::Pressed)
                .text(character.to_string());
            let time = EventTime::simulated(Instant::ZERO);
            let _ = self.ui.event(Event::new(MAIN, time, Input::Key(&event)));
        }
    }

    /// The problems told, without the rest of the text of each after its first line's place.
    fn problems(&self) -> Vec<String> {
        self.ui
            .problems()
            .map(|problem| problem.to_string())
            .collect()
    }
}

/// How many times what holds a copy ran.
#[derive(Clone, Default)]
struct Runs(Rc<Cell<usize>>);

impl Runs {
    fn ran(&self) {
        self.0.set(self.0.get() + 1);
    }

    fn take(&self) -> usize {
        self.0.take()
    }
}

fn small(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(100.0))
        .height(Dimension::Pixels(20.0))
        .shrink(0.0)
}

/// What the call panics with.
fn panics(run: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("it panics");
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => (*payload.downcast::<&str>().expect("a message")).to_owned(),
    }
}

// The view, and its closures.

#[test]
fn one_label_changed_draws_one_element_and_the_view_runs_once() {
    let runs = Runs::default();
    let ran = runs.clone();
    let made: Rc<RefCell<Vec<Signal<u32>>>> = Rc::default();
    let kept = Rc::clone(&made);
    let mut app = App::new(move |children| {
        ran.ran();
        for row in 0..50_u64 {
            let count = Signal::new(0);
            kept.borrow_mut().push(count);
            let label = Element::label(move || format!("{} plays", count.get())).style(small);
            children.add(row, label, |_| {});
        }
    });
    assert_eq!(app.text("#7"), "0 plays");
    made.borrow()[7].set(3);
    assert!(app.ui.needs_frame(MAIN));
    let stats = app.frame();
    assert_eq!(app.text("#7"), "3 plays");
    assert_eq!((stats.painted, stats.built, stats.followed), (1, 0, 1));
    assert_eq!(runs.take(), 1);
    assert!(!app.ui.needs_frame(MAIN));
    assert_eq!(app.frame().painted, 0);
}

#[test]
fn an_equal_value_asks_no_frame_nor_does_a_closure_that_gives_the_same() {
    let mut signal = None;
    let mut app = App::new(|children| {
        let count = Signal::new(1);
        signal = Some(count);
        let parity = move || if count.get() % 2 == 0 { "even" } else { "odd" };
        children.add("parity", Element::label(parity), |_| {});
    });
    let count = signal.expect("made");
    count.set(1);
    assert!(!app.ui.needs_frame(MAIN));
    count.set(3);
    app.ui.settle();
    assert!(!app.ui.needs_frame(MAIN), "it still says odd");
    count.set(4);
    app.ui.settle();
    assert!(app.ui.needs_frame(MAIN));
    assert_eq!(app.text("parity"), "even");
}

#[test]
fn each_value_of_an_element_follows_the_signals_that_its_closure_reads() {
    let mut app = App::empty();
    let (on, words, number) =
        (app.ui).in_scope(|| (Signal::new(false), Signal::new("one"), Signal::new(1_u32)));
    app.ui.view(app.root, |children| {
        let word = move || words.get();
        children.add("button", Element::button(word), |_| {});
        children.add("box", Element::check_box(word, move || on.get()), |_| {});
        children.add(
            "toggle",
            Element::toggle_button(word, move || on.get()),
            |_| {},
        );
        let slider = Element::slider(move || f64::from(number.get()), 0.0, 10.0, 1.0);
        children.add("slider", slider, |_| {});
        let bar = Element::progress(move || Some(number.get() as f32 / 10.0));
        children.add("bar", bar, |_| {});
        let field = Element::text_field("").placeholder(word);
        children.add("field", field.tooltip(word), |_| {});
        let section = Element::section(word, move || on.get());
        children.add("section", section, |children| {
            children.add("inside", Element::label("inside"), |_| {});
        });
        let named = Element::container()
            .named(move || words.get().to_owned())
            .class("still")
            .class_if("on", move || on.get());
        children.add("named", named, |_| {});
    });
    app.frame();
    let kind = |app: &App, path: &str| app.ui.element(app.id(path)).expect("there").clone();
    assert_eq!(kind(&app, "named").classes, ["still"]);
    on.set(true);
    words.set("two");
    number.set(4);
    app.frame();
    let label = "two".to_owned();
    assert_eq!(
        kind(&app, "button").kind,
        Kind::Button {
            label: label.clone()
        }
    );
    assert_eq!(
        kind(&app, "box").kind,
        Kind::CheckBox {
            label: label.clone(),
            checked: true
        }
    );
    assert!(app.ui.state(app.id("box")).expect("there").checked);
    assert!(app.ui.state(app.id("toggle")).expect("there").checked);
    assert!(app.ui.state(app.id("section")).expect("there").expanded);
    assert!(matches!(kind(&app, "slider").kind, Kind::Slider { value, .. } if value == 4.0));
    assert!(matches!(
        kind(&app, "bar").kind,
        Kind::Progress { share: Some(share) } if share == 0.4
    ));
    let field = kind(&app, "field");
    assert_eq!(field.placeholder.as_deref(), Some("two"));
    assert_eq!(field.tooltip.expect("given").text, "two");
    let named = kind(&app, "named");
    assert_eq!(named.name.as_deref(), Some("two"));
    assert_eq!(named.classes, ["still", "on"]);
    on.set(false);
    app.frame();
    assert_eq!(kind(&app, "named").classes, ["still"]);
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_closure_follows_what_it_read_the_last_time_and_no_more() {
    let mut app = App::empty();
    let runs = Runs::default();
    let (first, one, two) =
        (app.ui).in_scope(|| (Signal::new(true), Signal::new(1), Signal::new(2)));
    let ran = runs.clone();
    app.ui.view(app.root, |children| {
        let either = move || {
            ran.ran();
            let shown = if first.get() { one.get() } else { two.get() };
            shown.to_string()
        };
        children.add("either", Element::label(either), |_| {});
    });
    app.frame();
    assert_eq!(runs.take(), 1);
    two.set(20);
    app.frame();
    assert_eq!(runs.take(), 0);
    first.set(false);
    one.set(10);
    app.frame();
    assert_eq!(runs.take(), 1, "two signals changed, one run");
    assert_eq!(app.text("either"), "20");
    one.set(11);
    app.frame();
    assert_eq!(runs.take(), 0);
}

#[test]
fn a_view_given_again_replaces_the_one_before_and_what_it_made_goes() {
    let mut app = App::empty();
    let mut signals = Vec::new();
    for shown in ["one", "two"] {
        app.ui.view(app.root, |children| {
            let text = Signal::new(shown);
            signals.push(text);
            children.add("label", Element::label(move || text.get()), |_| {});
        });
        app.frame();
        assert_eq!(app.text("label"), shown);
    }
    assert_eq!(signals[0].try_get(), None);
    assert_eq!(signals[1].try_get(), Some("two"));
    assert_eq!(app.problems(), [""; 0]);
}

// Memos and effects.

#[test]
fn a_memo_is_worked_out_when_asked_and_stops_a_change_that_changes_nothing() {
    let mut app = App::empty();
    let (worked, shown) = (Runs::default(), Runs::default());
    let count = app.ui.in_scope(|| Signal::new(1));
    let half = {
        let worked = worked.clone();
        app.ui.in_scope(|| {
            Memo::new(move || {
                worked.ran();
                count.get() / 2
            })
        })
    };
    assert_eq!(worked.take(), 0, "nothing asks yet");
    let ran = shown.clone();
    app.ui.view(app.root, |children| {
        let text = move || {
            ran.ran();
            half.get().to_string()
        };
        children.add("half", Element::label(text), |_| {});
    });
    app.frame();
    assert_eq!((worked.take(), shown.take()), (1, 1));
    count.set(0);
    app.frame();
    assert_eq!((worked.take(), shown.take()), (1, 0), "still 0");
    count.set(9);
    app.frame();
    assert_eq!((worked.take(), shown.take()), (1, 1));
    assert_eq!(app.text("half"), "4");
}

#[test]
fn what_is_read_by_two_ways_runs_once_with_both_up_to_date() {
    let mut app = App::empty();
    let seen: Rc<RefCell<Vec<(i32, i32)>>> = Rc::default();
    let count = app.ui.in_scope(|| Signal::new(1));
    let sees = Rc::clone(&seen);
    app.ui.view(app.root, |_| {
        let double = Memo::new(move || count.get() * 2);
        let quadruple = Memo::new(move || double.get() * 2);
        effect(move |_| sees.borrow_mut().push((count.get(), quadruple.get())));
    });
    app.frame();
    count.set(2);
    count.set(3);
    app.frame();
    assert_eq!(*seen.borrow(), [(1, 4), (3, 12)]);
}

#[test]
fn an_effect_runs_once_all_is_built_and_what_it_made_goes_as_it_runs_again() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let made: Rc<RefCell<Vec<Signal<i32>>>> = Rc::default();
    let children_seen = Runs::default();
    let (keeps, sees) = (Rc::clone(&made), children_seen.clone());
    let root = app.root;
    app.ui.view(root, |children| {
        effect(move |ui| {
            sees.0.set(ui.children(root).len());
            keeps.borrow_mut().push(Signal::new(count.get()));
        });
        for row in 0..3_u64 {
            children.add(row, Element::label("row"), |_| {});
        }
    });
    app.ui.settle();
    assert_eq!(children_seen.take(), 3);
    count.set(1);
    app.ui.settle();
    let made = made.borrow();
    assert_eq!([made[0].try_get(), made[1].try_get()], [None, Some(1)]);
}

#[test]
fn an_effect_that_writes_what_it_reads_is_told_where_it_is() {
    let mut app = App::empty();
    app.ui.view(app.root, |_| {
        let count = Signal::new(0);
        effect(move |_| count.set(count.get() + 1));
    });
    let message = panics(|| app.ui.settle());
    assert!(message.contains("signals.rs:"), "{message}");
    assert!(message.contains("100 times"), "{message}");
}

#[test]
fn a_memo_that_reads_itself_is_told() {
    let app = App::empty();
    let itself: Rc<Cell<Option<Memo<i32>>>> = Rc::default();
    let message = app.ui.in_scope(|| {
        let reads = Rc::clone(&itself);
        let memo = Memo::new(move || reads.get().map_or(0, |memo| memo.get()));
        itself.set(Some(memo));
        panics(|| {
            memo.get();
        })
    });
    assert!(message.contains("reads itself"), "{message}");
}

// Children made again.

#[test]
fn a_live_child_is_built_again_with_what_it_reads_and_nothing_around_it() {
    let mut app = App::empty();
    let (count, other) = app.ui.in_scope(|| (Signal::new(0), Signal::new(0)));
    let [outer, inner, beside] = [(); 3].map(|()| Runs::default());
    let ran = [outer.clone(), inner.clone(), beside.clone()];
    app.ui.view(app.root, |children| {
        let [outer, inner, beside] = ran;
        children.live("counted", Element::container(), move |children| {
            outer.ran();
            children.add("label", Element::label("Count"), |_| {});
            let inner = inner.clone();
            children.live("inner", Element::container(), move |children| {
                inner.ran();
                let value = Element::label(count.get().to_string());
                children.add("value", value, |_| {});
            });
        });
        children.live("other", Element::container(), move |children| {
            beside.ran();
            let value = Element::label(other.get().to_string());
            children.add("value", value, |_| {});
        });
    });
    app.frame();
    assert_eq!((outer.take(), inner.take(), beside.take()), (1, 1, 1));
    count.set(1);
    let stats = app.frame();
    assert_eq!((outer.take(), inner.take(), beside.take()), (0, 1, 0));
    assert_eq!((stats.built, app.text("counted/inner/value")), (1, "1"));
}

#[test]
fn what_a_live_builder_leaves_out_is_not_run_for_a_change_that_took_it_away() {
    let mut app = App::empty();
    let entry = app.ui.in_scope(|| Signal::new(Some(1)));
    app.ui.view(app.root, |children| {
        children.live("shown", Element::container(), move |children| {
            if entry.with(Option::is_some) {
                // It would panic, run once the entry is gone.
                let text = move || entry.get().expect("an entry").to_string();
                children.add("entry", Element::label(text), |_| {});
            }
        });
    });
    app.frame();
    assert_eq!(app.text("shown/entry"), "1");
    entry.set(None);
    app.frame();
    assert_eq!(app.ui.children(app.id("shown")), []);
}

#[test]
fn what_a_live_builder_made_goes_as_it_runs_again_and_once_keeps_what_it_makes() {
    let mut app = App::empty();
    let turn = app.ui.in_scope(|| Signal::new(0));
    let seen: Rc<RefCell<Vec<[Signal<i32>; 2]>>> = Rc::default();
    let sees = Rc::clone(&seen);
    app.ui.view(app.root, |children| {
        children.live("part", Element::container(), move |children| {
            turn.get();
            let made = Signal::new(0);
            let kept = children.once("kept", || Signal::new(0));
            sees.borrow_mut().push([made, kept]);
        });
    });
    app.frame();
    seen.borrow()[0][1].set(7);
    turn.set(1);
    app.frame();
    let [first, second] = [seen.borrow()[0], seen.borrow()[1]];
    assert_eq!([first[0].try_get(), second[0].try_get()], [None, Some(0)]);
    assert_eq!((first[1], second[1].get()), (second[1], 7));
    // It goes with its element.
    app.ui.remove(app.id("part"));
    app.frame();
    assert_eq!(second[1].try_get(), None);
}

#[test]
fn the_same_name_kept_twice_in_one_element_is_refused() {
    let mut app = App::empty();
    let message = panics(|| {
        app.ui.view(app.root, |children| {
            children.once("count", || 0);
            children.once("count", || 1);
        });
    });
    assert!(message.contains("`count` is kept twice"), "{message}");
}

#[test]
fn a_child_no_longer_live_is_built_by_who_gives_it() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let runs = Runs::default();
    let ran = runs.clone();
    app.ui.build(app.root, 0, |children| {
        children.live("part", Element::container(), move |children| {
            ran.ran();
            let value = Element::label(count.get().to_string());
            children.add("value", value, |_| {});
        });
    });
    app.ui.build(app.root, 1, |children| {
        children.add("part", Element::container(), |children| {
            children.add("value", Element::label("still"), |_| {});
        });
    });
    runs.take();
    count.set(1);
    app.frame();
    assert_eq!((runs.take(), app.text("part/value")), (0, "still"));
}

#[test]
fn a_live_list_builds_the_rows_that_show_as_it_scrolls() {
    let mut app = App::empty();
    let rows = app.ui.in_scope(|| Signal::new(1000));
    app.ui.view(app.root, |children| {
        let list = Element::list(move || rows.get(), 20.0).style(|s| {
            s.width(Dimension::Pixels(200.0))
                .height(Dimension::Pixels(100.0))
        });
        children.live("list", list, |children| {
            for row in children.rows() {
                children.add(row, Element::label(row.to_string()), |_| {});
            }
        });
    });
    app.frame();
    assert!(app.ui.needs_frame(MAIN), "its rows are to be built");
    app.frame();
    let list = app.id("list");
    assert_eq!(app.ui.children(list).len(), 5);
    app.ui.scroll_to(list, [0.0, 400.0]);
    app.frame();
    assert_eq!(app.text("list/#20"), "20");
    rows.set(3);
    app.frame();
    app.frame();
    assert_eq!(app.ui.children(list).len(), 3);
    assert_eq!(app.problems(), [""; 0]);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_tab_chosen_shows_its_panel_by_the_person_or_by_a_signal() {
    let mut app = App::empty();
    let chosen = app.ui.in_scope(|| Signal::new(0));
    app.ui.view(app.root, |children| {
        children.live("panels", Element::container(), move |children| {
            let bar = Element::tab_bar(move || chosen.get());
            let bar = children.add("bar", bar, |tabs| {
                for tab in ["one", "two", "three"] {
                    tabs.add(tab, Element::tab(tab), |_| {});
                }
            });
            let shown = children.chosen(bar);
            children.add("panel", Element::label(shown.to_string()), |_| {});
        });
    });
    app.frame();
    app.press("panels/bar/two");
    app.frame();
    assert_eq!(app.text("panels/panel"), "1");
    chosen.set(2);
    app.frame();
    assert_eq!(app.text("panels/panel"), "2");
    assert!(
        app.ui
            .state(app.id("panels/bar/three"))
            .expect("there")
            .selected
    );
}

// Handlers.

#[test]
fn a_press_runs_its_handler_whoever_presses_and_the_program_reads_the_others() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    app.ui.view(app.root, |children| {
        let shown = Element::label(move || count.get().to_string());
        children.add("count", shown, |_| {});
        let add = Element::button("Add").on_press(move |_| count.update(|count| *count += 1));
        children.add("add", add, |_| {});
        children.add("other", Element::button("Other"), |_| {});
    });
    app.frame();
    app.press("add");
    app.press("other");
    app.press("add");
    let other = app.id("other");
    let left = app.ui.take_actions();
    assert_eq!(
        left,
        [Action::new(Some(other), ActionKind::Press, Origin::Person)]
    );
    app.frame();
    assert_eq!(app.text("count"), "2");
    assert_eq!(app.ui.take_actions(), []);
}

#[test]
fn a_handler_acts_as_who_did_the_action() {
    let mut app = App::empty();
    app.ui.view(app.root, |children| {
        let field = children.add("field", Element::text_field(""), |_| {});
        let edit = Element::button("Edit").on_press(move |ui| ui.set_focus(Some(field)));
        children.add("edit", edit, |_| {});
    });
    app.frame();
    let edit = app.id("edit");
    for origin in [Origin::Agent(3), Origin::Person] {
        app.ui.set_focus(None);
        app.ui
            .act(Action::new(Some(edit), ActionKind::Press, origin));
        app.ui.settle();
        assert_eq!(app.ui.focus(), Some(app.id("field")));
        assert_eq!(app.ui.focus_given_by(), origin);
    }
}

#[test]
fn a_field_removed_still_gives_what_was_typed_to_its_handler() {
    let mut app = App::empty();
    let (shown, kept) = (app.ui).in_scope(|| (Signal::new(true), Signal::new(String::new())));
    app.ui.view(app.root, |children| {
        children.live("dialog", Element::container(), move |children| {
            if shown.get() {
                let draft = children.once("draft", || Signal::new(0));
                let field = Element::text_field("")
                    .style(small)
                    .on_action(move |_, action| {
                        if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                            draft.get();
                            kept.set(text.clone());
                        }
                    });
                children.add("field", field, |_| {});
            }
        });
    });
    app.frame();
    app.ui.set_focus(Some(app.id("dialog/field")));
    app.typed("words");
    shown.set(false);
    app.frame();
    assert_eq!(kept.get(), "words");
    assert_eq!(app.ui.take_actions(), []);
}

#[test]
fn a_field_is_emptied_by_an_update_though_its_signal_held_nothing_all_along() {
    let mut app = App::empty();
    let draft = app.ui.in_scope(|| Signal::new(String::new()));
    app.ui.view(app.root, |children| {
        let field = Element::text_field(move || draft.get())
            .style(small)
            .on_action(move |_, action| {
                if let ActionKind::Committed(_) = &action.kind {
                    draft.update(String::clear);
                }
            });
        children.add("field", field, |_| {});
    });
    app.frame();
    let field = app.id("field");
    app.ui.set_focus(Some(field));
    app.typed("sent");
    app.ui.set_focus(None);
    app.frame();
    assert_eq!(app.ui.field_text(field), Some(""));
}

// What goes.

#[test]
fn a_signal_gone_says_where_it_was_made_and_where_it_is_read() {
    let mut app = App::empty();
    let mut made = None;
    app.ui.view(app.root, |children| {
        children.add("part", Element::container(), |children| {
            made = Some(children.once("count", || Signal::new(1)));
        });
    });
    let gone = made.expect("made");
    app.ui.remove(app.id("part"));
    app.ui.settle();
    assert_eq!(gone.try_get(), None);
    gone.set(2);
    gone.update(|count| *count += 1);
    assert_eq!(gone.try_get(), None);
    let message = panics(|| {
        gone.get();
    });
    assert_eq!(message.matches("signals.rs:").count(), 2, "{message}");
}

#[test]
fn a_signal_outside_an_interface_is_refused_with_what_to_write() {
    let message = panics(|| {
        let _ = Signal::new(0);
    });
    assert!(message.contains("Ui::in_scope"), "{message}");
}

#[test]
fn a_signal_of_another_interface_is_refused() {
    let (one, mut two) = (App::empty(), App::empty());
    let count = one.ui.in_scope(|| Signal::new(0));
    let message = panics(|| {
        let label = Element::label(move || count.get().to_string());
        two.ui.view(two.root, |children| {
            children.add("count", label, |_| {});
        });
    });
    assert!(message.contains("another interface"), "{message}");
}

#[test]
fn a_graph_is_whole_after_a_panic() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    app.ui.view(app.root, |children| {
        children.live("part", Element::container(), move |_| {
            assert!(count.get() != 1, "meant");
        });
        children.add(
            "count",
            Element::label(move || count.get().to_string()),
            |_| {},
        );
    });
    app.frame();
    count.set(1);
    assert_eq!(panics(|| app.ui.settle()), "meant");
    // What runs now is no part's: it follows nothing, and belongs to the interface.
    let after = app.ui.in_scope(|| Signal::new(5));
    count.set(2);
    app.frame();
    assert_eq!((app.text("count"), after.get()), ("2", 5));
}

#[test]
fn a_value_dropped_may_write_a_signal() {
    struct Tells(Signal<u32>);
    impl Drop for Tells {
        fn drop(&mut self) {
            self.0.update(|told| *told += 1);
        }
    }
    let mut app = App::empty();
    let (told, shown) = app.ui.in_scope(|| (Signal::new(0), Signal::new(true)));
    app.ui.view(app.root, |children| {
        children.live("part", Element::container(), move |children| {
            if shown.get() {
                children.add("held", Element::container(), |children| {
                    children.once("tells", || Signal::new(Tells(told)));
                });
            }
        });
        children.add(
            "told",
            Element::label(move || told.get().to_string()),
            |_| {},
        );
    });
    app.frame();
    shown.set(false);
    app.frame();
    app.frame();
    assert_eq!(app.text("told"), "1");
}

// A list fed by its changes.

#[test]
fn a_list_draws_the_row_that_changed_and_builds_the_rows_again_for_its_order_alone() {
    let mut app = App::empty();
    let songs: SignalList<u64, String> = app
        .ui
        .in_scope(|| SignalList::new((0..1000).map(|song| (song, format!("song {song}")))));
    app.ui.view(app.root, |children| {
        let list = Element::list(move || songs.len(), 20.0).style(|s| {
            s.width(Dimension::Pixels(200.0))
                .height(Dimension::Pixels(100.0))
        });
        children.live("list", list, move |children| {
            for row in children.rows() {
                let Some(song) = songs.key_at(row) else { break };
                let title = move || songs.get(&song).unwrap_or_default();
                children.add(row, Element::label(title), |_| {});
            }
        });
    });
    app.frame();
    app.frame();
    songs.set(&2, "renamed".to_owned());
    let stats = app.frame();
    assert_eq!(app.text("list/#2"), "renamed");
    assert_eq!((stats.painted, stats.built, stats.followed), (1, 0, 1));
    // One that no row shows changes nothing.
    songs.set(&900, "unseen".to_owned());
    assert!(!app.ui.needs_frame(MAIN));
    songs.insert(0, 5000, "first".to_owned());
    songs.remove(&1);
    let stats = app.frame();
    assert_eq!(stats.built, 1);
    let shown: Vec<&str> = ["list/#0", "list/#1", "list/#2", "list/#3"]
        .map(|row| app.text(row))
        .into();
    assert_eq!(shown, ["first", "song 0", "renamed", "song 3"]);
    assert_eq!(songs.place_of(&900), Some(899 + 1));
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_list_replaced_whole_tells_what_changed_alone() {
    let mut app = App::empty();
    let list = app
        .ui
        .in_scope(|| SignalList::new([("a", 1), ("b", 2), ("c", 3)]));
    let [order, a, b, d] = [(); 4].map(|()| Runs::default());
    let ran = [order.clone(), a.clone(), b.clone(), d.clone()];
    app.ui.view(app.root, |_| {
        let [order, a, b, d] = ran;
        effect(move |_| {
            order.ran();
            let _ = list.len();
        });
        for (key, runs) in [("a", a), ("b", b), ("d", d)] {
            effect(move |_| {
                runs.ran();
                let _ = list.get(&key);
            });
        }
    });
    app.ui.settle();
    let take = || (order.take(), a.take(), b.take(), d.take());
    assert_eq!(take(), (1, 1, 1, 1));
    list.replace([("a", 1), ("b", 20), ("c", 3)]);
    app.ui.settle();
    assert_eq!(take(), (0, 0, 1, 0));
    list.replace([("a", 1), ("d", 4)]);
    app.ui.settle();
    assert_eq!(take(), (1, 0, 1, 1));
    list.update(&"d", |value| *value += 1);
    assert_eq!(list.get(&"d"), Some(5));
    assert!(list.move_to(&"d", 0));
    app.ui.settle();
    assert_eq!(take(), (1, 0, 1, 1), "what found no `b` waits for one");
    assert_eq!((list.key_at(0), list.key_at(1)), (Some("d"), Some("a")));
    assert_eq!(list.push("a", 9), Some(1));
    list.clear();
    assert!(list.is_empty());
}

// What compiles and would stay silent.

#[test]
fn a_later_builder_that_captured_another_value_is_told_and_one_that_did_not_is_not() {
    let mut app = App::empty();
    let give = |app: &mut App, revision: u64, given: &'static str, same: u32| {
        app.ui.build(app.root, revision, |children| {
            children.live("part", Element::container(), move |children| {
                let made = Signal::new(0);
                made.set(made.get_untracked() + 1);
                let label = Element::label(move || format!("{same} {}", made.get()));
                children.add("same", label.class_if("odd", true), |_| {});
                children.add("row", Element::container(), |children| {
                    children.add("value", Element::label(given), |_| {});
                });
            });
        });
        app.frame();
    };
    give(&mut app, 0, "one", 1);
    give(&mut app, 1, "one", 1);
    assert_eq!(app.problems(), [""; 0]);
    give(&mut app, 2, "two", 1);
    assert_eq!(app.text("part/row/value"), "one", "the first builder stays");
    let told = app.problems();
    assert_eq!(told.len(), usize::from(cfg!(debug_assertions)), "{told:?}");
    if let [told] = &told[..] {
        assert!(told.contains("the builder of `part`"), "{told}");
        assert!(told.contains("`row/value`"), "{told}");
    }
}

#[test]
fn a_builder_tried_makes_nothing_and_runs_no_effect() {
    let mut app = App::empty();
    let (effects, dropped) = (Runs::default(), Runs::default());
    let turn = app.ui.in_scope(|| Signal::new(0));
    let (ran, sees) = (effects.clone(), dropped.clone());
    app.ui.view(app.root, |children| {
        children.live("outer", Element::container(), move |children| {
            turn.get();
            let captured = (ran.clone(), sees.clone());
            children.live("inner", Element::container(), move |children| {
                let ran = captured.0.clone();
                effect(move |_| ran.ran());
                let kept = children.once("kept", || Signal::new(0));
                let value = Element::label(move || kept.get().to_string());
                children.add("value", value, |_| {});
            });
        });
    });
    app.frame();
    let elements = app.ui.len();
    turn.set(1);
    app.frame();
    assert_eq!((effects.take(), app.ui.len()), (1, elements));
    assert_eq!(app.problems(), [""; 0]);
}

// What the order of what runs, and what goes, promise.

fn list_style(s: StyleBuilder) -> StyleBuilder {
    s.width(Dimension::Pixels(200.0))
        .height(Dimension::Pixels(100.0))
}

#[test]
fn a_view_given_to_a_slot_is_not_run_for_a_part_about_to_go() {
    let mut app = App::empty();
    let entry = app.ui.in_scope(|| Signal::new(Some(1)));
    let slot = Rc::new(Cell::new(None));
    let gives = Rc::clone(&slot);
    app.ui.view(app.root, |children| {
        children.live("a", Element::container(), move |children| {
            let gives = Rc::clone(&gives);
            children.live("b", Element::container(), move |children| {
                if entry.with(Option::is_some) {
                    gives.set(Some(children.add_slot("slot", Element::container())));
                }
            });
        });
    });
    app.ui.view(slot.get().expect("a slot"), |children| {
        let text = move || entry.get().expect("an entry").to_string();
        children.add("entry", Element::label(text), |_| {});
    });
    app.frame();
    entry.set(None);
    app.frame();
}

#[test]
fn a_list_that_scrolled_is_not_run_for_a_part_about_to_go() {
    let mut app = App::empty();
    let open = app.ui.in_scope(|| Signal::new(Some(1000_usize)));
    app.ui.view(app.root, |children| {
        children.live("page", Element::container(), move |children| {
            if open.with(Option::is_some) {
                children.live(
                    "list",
                    Element::list(1000, 20.0).style(list_style),
                    move |children| {
                        let _ = open.get().expect("a document open");
                        for row in children.rows() {
                            children.add(row, Element::label(row.to_string()), |_| {});
                        }
                    },
                );
            }
        });
    });
    app.frame();
    app.frame();
    let list = app.id("page/list");
    app.ui.scroll_to(list, [0.0, 400.0]);
    open.set(None);
    app.frame();
}

#[test]
fn a_later_builder_that_reads_another_moment_captured_nothing() {
    let mut app = App::empty();
    let (turn, draft) = app.ui.in_scope(|| (Signal::new(0), Signal::new("a")));
    app.ui.view(app.root, |children| {
        children.live("outer", Element::container(), move |children| {
            turn.get();
            children.live("inner", Element::container(), move |children| {
                children.add("field", Element::text_field(draft.get_untracked()), |_| {});
            });
        });
    });
    app.frame();
    draft.set("b");
    app.frame();
    assert_eq!(app.problems(), [""; 0]);
    turn.set(1);
    app.frame();
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_later_builder_of_a_list_made_shorter_captured_nothing() {
    let mut app = App::empty();
    let names = app.ui.in_scope(|| Signal::new(vec!["a", "b", "c", "d"]));
    app.ui.view(app.root, |children| {
        children.live("outer", Element::container(), move |children| {
            let count = names.with(Vec::len);
            let list = Element::list(count, 20.0).style(list_style);
            children.live("list", list, move |children| {
                for row in children.rows() {
                    let name = move || names.with(|names| names.get(row).copied()).unwrap_or("");
                    children.add(row, Element::label(name), |_| {});
                }
            });
        });
    });
    app.frame();
    app.frame();
    names.update(|names| names.truncate(2));
    app.frame();
    app.frame();
    assert_eq!(app.ui.children(app.id("outer/list")).len(), 2);
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_memo_that_panicked_is_worked_out_the_next_time() {
    let app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let memo = app.ui.in_scope(|| {
        Memo::new(move || {
            assert!(count.get() != 0, "meant");
            count.get()
        })
    });
    assert_eq!(
        panics(|| {
            memo.get();
        }),
        "meant"
    );
    count.set(3);
    assert_eq!(memo.get(), 3);
}

#[test]
fn a_builder_tried_that_panics_leaves_the_interface_whole() {
    let mut app = App::empty();
    let turn = app.ui.in_scope(|| Signal::new(0));
    app.ui.view(app.root, |children| {
        children.live("outer", Element::container(), move |children| {
            let given = turn.get();
            children.live("inner", Element::container(), move |children| {
                assert!(given != 1, "meant");
                children.add("x", Element::label("x"), |_| {});
            });
        });
    });
    app.frame();
    turn.set(1);
    if cfg!(debug_assertions) {
        assert_eq!(panics(|| app.ui.settle()), "meant");
    }
    app.ui.view(app.root, |children| {
        children.add("after", Element::label("after"), |_| {});
    });
    app.frame();
    assert_eq!(app.text("after"), "after");
}

#[test]
fn a_view_s_effects_go_as_a_builder_takes_its_place() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let runs = Runs::default();
    app.ui.build(app.root, 0, |children| {
        children.add_slot("part", Element::container());
    });
    let ran = runs.clone();
    let part = app.id("part");
    app.ui.view(part, |_| {
        effect(move |_| {
            count.get();
            ran.ran();
        });
    });
    app.frame();
    app.ui.build(app.root, 1, |children| {
        children.add("part", Element::container(), |_| {});
    });
    app.frame();
    runs.take();
    count.set(1);
    app.frame();
    assert_eq!(runs.take(), 0);
}

#[test]
fn a_build_whose_revision_a_signal_moves_is_told_nothing() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0_u64));
    for n in 0..3 {
        count.set(n);
        app.ui.build(app.root, count.get(), |children| {
            children.add("n", Element::label(count.get().to_string()), |_| {});
        });
        app.frame();
        assert_eq!(app.text("n"), n.to_string());
    }
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn what_an_effect_makes_once_its_element_went_goes_too() {
    let mut app = App::empty();
    let (count, root) = (app.ui.in_scope(|| Signal::new(0)), app.root);
    let runs = Runs::default();
    let ran = runs.clone();
    app.ui.view(root, |children| {
        children.live("part", Element::container(), move |_| {
            let ran = ran.clone();
            effect(move |ui| {
                let part = ui.element_by_path("main/part").expect("there");
                ui.remove(part);
                let ran = ran.clone();
                effect(move |_| {
                    count.get();
                    ran.ran();
                });
            });
        });
    });
    app.frame();
    runs.take();
    count.set(1);
    app.frame();
    assert_eq!(runs.take(), 0);
}

#[test]
fn a_live_list_runs_once_for_one_entry_less_whatever_else_reads_how_many_there_are() {
    let mut app = App::empty();
    let songs = app
        .ui
        .in_scope(|| SignalList::new((0..3).map(|song| (song, song.to_string()))));
    let runs = Runs::default();
    let ran = runs.clone();
    app.ui.view(app.root, |children| {
        let count = Element::label(move || songs.len().to_string());
        children.add("count", count, |_| {});
        let list = Element::list(move || songs.len(), 20.0).style(list_style);
        children.live("list", list, move |children| {
            ran.ran();
            for row in children.rows() {
                let song = songs.key_at(row).expect("an entry for each row");
                children.add(row, Element::label(song.to_string()), |_| {});
            }
        });
    });
    app.frame();
    app.frame();
    for left in [2, 1, 0] {
        runs.take();
        songs.remove(&left);
        app.frame();
        assert_eq!(runs.take(), 1);
        assert_eq!(app.ui.children(app.id("list")).len(), left as usize);
    }
}

#[test]
fn what_reads_by_try_get_gives_another_value_once_the_signal_went() {
    let mut app = App::empty();
    let (shown, chosen) = app
        .ui
        .in_scope(|| (Signal::new(true), Signal::new(None::<Signal<&'static str>>)));
    let twice = app
        .ui
        .in_scope(|| Memo::new(move || chosen.get().map(|name| name.get().len())));
    app.ui.view(app.root, |children| {
        children.live("row", Element::container(), move |children| {
            if shown.get() {
                chosen.set(Some(Signal::new("Ann")));
            }
            children.add("in", Element::container(), |_| {});
        });
        let said = move || {
            chosen
                .get()
                .and_then(|name| name.try_get())
                .unwrap_or("none")
        };
        children.add("said", Element::label(said), |_| {});
    });
    app.frame();
    assert_eq!((app.text("said"), twice.get()), ("Ann", Some(3)));
    shown.set(false);
    app.frame();
    // The memo, which reads by `get`, is asked for nothing meanwhile.
    assert_eq!(app.text("said"), "none");
    chosen.set(None);
    assert_eq!(twice.get(), None);
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_closure_that_stays_and_reads_what_went_panics_with_both_places() {
    let mut app = App::empty();
    app.ui.view(app.root, |children| {
        let mut count = None;
        children.add("part", Element::container(), |children| {
            count = Some(children.once("count", || Signal::new(1)));
        });
        let count = count.expect("made");
        children.add(
            "shown",
            Element::label(move || count.get().to_string()),
            |_| {},
        );
    });
    app.frame();
    let part = app.id("part");
    app.ui.remove(part);
    let told = panics(|| {
        app.frame();
    });
    assert!(
        told.contains("once what made it is gone\n  fix: "),
        "{told}"
    );
}

#[test]
fn a_memo_that_writes_what_it_reads_is_told() {
    let app = App::empty();
    let told = app.ui.in_scope(|| {
        let (count, worked) = (Signal::new(1), Signal::new(0));
        let double = Memo::new(move || {
            worked.set(worked.get() + 1);
            count.get() * 2
        });
        panics(|| {
            double.get();
        })
    });
    assert!(
        told.contains("writes a signal that it reads\n  fix: "),
        "{told}"
    );
}

#[test]
fn a_handler_that_does_what_it_takes_without_an_end_is_told() {
    let mut app = App::empty();
    app.ui.view(app.root, |children| {
        let field = Element::text_field("")
            .style(small)
            .on_action(move |ui, action| {
                if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                    ui.set_value(action.element.expect("the field"), text.trim());
                }
            });
        children.add("field", field, |_| {});
    });
    app.frame();
    let field = app.id("field");
    app.ui.set_focus(Some(field));
    app.typed(" words ");
    app.ui.set_focus(None);
    let told = panics(|| {
        app.frame();
    });
    assert!(told.contains("without an end\n  fix: "), "{told}");
}

#[test]
fn a_handler_takes_all_that_came_at_once_and_corrects_a_field_by_its_signal() {
    let mut app = App::empty();
    let runs = Runs::default();
    let ran = runs.clone();
    app.ui.view(app.root, |children| {
        let name = Signal::new(String::new());
        let field = Element::text_field(move || name.get())
            .style(small)
            .on_action(move |_, action| {
                ran.ran();
                if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                    name.update(|name| *name = text.trim().to_owned());
                }
            });
        children.add("field", field, |_| {});
    });
    app.frame();
    let field = app.id("field");
    app.ui.set_focus(Some(field));
    app.typed(&format!(" {} ", "w".repeat(300)));
    app.ui.set_focus(None);
    app.frame();
    assert!(runs.take() > 300);
    assert_eq!(app.ui.field_text(field), Some("w".repeat(300).as_str()));
}

#[test]
fn each_handler_that_takes_a_press_runs() {
    let mut app = App::empty();
    let order = Rc::new(RefCell::new(Vec::new()));
    let ran = [(); 3].map(|()| Rc::clone(&order));
    app.ui.view(app.root, |children| {
        let [first, second, third] = ran;
        let button = Element::button("Add")
            .on_press(move |_| first.borrow_mut().push("first"))
            .on_action(move |_, _| second.borrow_mut().push("second"))
            .on_press(move |_| third.borrow_mut().push("third"));
        children.add("add", button, |_| {});
    });
    app.frame();
    app.press("add");
    app.frame();
    assert_eq!(*order.borrow(), ["first", "second", "third"]);
    assert!(app.ui.take_actions().is_empty());
}

#[test]
fn what_is_read_untracked_is_followed_by_nothing() {
    let mut app = App::empty();
    let songs = app.ui.in_scope(|| SignalList::new([(1, "a")]));
    app.ui.view(app.root, |children| {
        let first = untracked(|| songs.get(&1));
        children.add("first", Element::label(first.unwrap_or("none")), |_| {});
        let all = move || untracked(|| songs.len()).to_string();
        children.add("all", Element::label(all), |_| {});
    });
    app.frame();
    songs.clear();
    assert!(!app.ui.needs_frame(MAIN));
    assert_eq!((app.text("first"), app.text("all")), ("a", "1"));
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_row_more_or_less_lays_out_its_list_alone() {
    let mut app = App::empty();
    let songs = app
        .ui
        .in_scope(|| SignalList::new((0..100).map(|song| (song, song.to_string()))));
    app.ui.view(app.root, |children| {
        let list = Element::list(move || songs.len(), 20.0).style(list_style);
        children.live("list", list, move |children| {
            for row in children.rows() {
                let Some(song) = songs.key_at(row) else { break };
                children.add(row, Element::label(song.to_string()), |_| {});
            }
        });
    });
    app.frame();
    app.frame();
    let list = app.id("list");
    songs.push(100, "new".to_owned());
    let stats = app.frame();
    assert_eq!((stats.layouts, stats.lists), (0, 1), "{stats:?}");

    // The new row can be reached; and shorter than what it had scrolled by, the list shows its last rows.
    app.ui.scroll_to(list, [0.0, 10_000.0]);
    app.frame();
    app.frame();
    let last = app.ui.children(list).to_vec();
    assert_eq!(last.len(), 5);
    let bottom = app.ui.rect(last[4]).expect("laid out");
    for song in 10..101 {
        songs.remove(&song);
    }
    while app.ui.needs_frame(MAIN) {
        assert_eq!(app.frame().layouts, 0);
    }
    let rows = app.ui.children(list).to_vec();
    assert_eq!(rows.len(), 5);
    assert_eq!(app.ui.rect(rows[4]), Some(bottom));
    assert_eq!(app.text("list/#9"), "9");
}

#[test]
fn what_a_handler_that_panicked_had_made_goes_with_its_element() {
    struct Tells(Runs);
    impl Drop for Tells {
        fn drop(&mut self) {
            self.0.ran();
        }
    }
    let mut app = App::empty();
    let gone = Runs::default();
    let told = gone.clone();
    app.ui.view(app.root, |children| {
        let button = Element::button("Go").on_press(move |_| {
            let _ = Signal::new(Tells(told.clone()));
            panic!("meant");
        });
        children.add("go", button, |_| {});
    });
    app.frame();
    app.press("go");
    assert_eq!(panics(|| app.ui.settle()), "meant");
    app.ui.settle();
    assert_eq!(gone.take(), 0, "it lasts as long as the button");
    app.ui.remove(app.id("go"));
    app.ui.settle();
    assert_eq!(gone.take(), 1);
}

#[test]
fn handlers_that_double_what_they_do_are_told_before_the_memory_ends() {
    let mut app = App::empty();
    app.ui.view(app.root, |children| {
        let button = Element::button("Go")
            .on_press(|_| {})
            .on_action(|ui, action| {
                for _ in 0..2 {
                    ui.act(action.clone());
                }
            });
        children.add("go", button, |_| {});
    });
    app.frame();
    app.press("go");
    let told = panics(|| app.ui.settle());
    assert!(told.contains("without an end\n  fix: "), "{told}");
    let places = told.matches("signals.rs:").count();
    assert_eq!(places, 2, "each handler that takes it: {told}");
}

#[test]
fn a_handler_may_take_the_programs_actions_and_the_others_keep_their_turn() {
    let mut app = App::empty();
    let order = Rc::new(RefCell::new(Vec::new()));
    let count = app.ui.in_scope(|| Signal::new(0));
    let (told, seen) = (Rc::clone(&order), Rc::clone(&order));
    app.ui.view(app.root, |children| {
        children.add("plain", Element::button("Plain"), |_| {});
        for name in ["a", "b"] {
            let told = Rc::clone(&told);
            let button = Element::button(name).on_press(move |ui| {
                told.borrow_mut()
                    .push(format!("{name} {}", ui.take_actions().len()));
                count.update(|count| *count += 1);
            });
            children.add(name, button, |_| {});
        }
        effect(move |_| {
            count.get();
            seen.borrow_mut().push("effect".to_owned());
        });
    });
    app.frame();
    order.borrow_mut().clear();
    for path in ["plain", "a", "b"] {
        app.press(path);
    }
    app.ui.settle();
    assert_eq!(*order.borrow(), ["a 1", "b 0", "effect"]);
}

/// The rows that a list shows, each a label of its number.
fn numbers(children: &mut Children<'_>) {
    for row in children.rows() {
        children.add(row, Element::label(row.to_string()), |_| {});
    }
}

/// Draws until nothing asks for a frame.
fn at_rest(app: &mut App) {
    for _ in 0..20 {
        if !app.ui.needs_frame(MAIN) {
            return;
        }
        app.frame();
    }
    panic!("frames without an end");
}

#[test]
fn a_list_that_scrolled_as_another_builder_takes_its_rows_asks_for_no_frame_without_an_end() {
    let mut app = App::empty();
    let live = app.ui.in_scope(|| Signal::new(true));
    app.ui.view(app.root, |children| {
        children.live("page", Element::container(), move |children| {
            let list = Element::list(1000, 20.0).style(list_style);
            if live.get() {
                children.live("list", list, numbers);
            } else {
                children.add("list", list, numbers);
            }
        });
    });
    app.frame();
    at_rest(&mut app);
    app.ui.scroll_to(app.id("page/list"), [0.0, 400.0]);
    live.set(false);
    at_rest(&mut app);
    assert_eq!(app.text("page/list/#22"), "22");
}

#[test]
fn what_a_build_gave_is_forgotten_once_another_builder_gives_the_children() {
    let mut app = App::empty();
    let slot = app.ui.in_scope(|| Signal::new(true));
    app.ui.view(app.root, |children| {
        children.live("page", Element::container(), move |children| {
            let list = Element::list(1000, 20.0).style(list_style);
            if slot.get() {
                children.add_slot("part", Element::container());
                children.add_slot("list", list);
            } else {
                children.add("part", Element::container(), |children| {
                    children.add("other", Element::label("other"), |_| {});
                });
                children.add("list", list, numbers);
            }
        });
    });
    app.frame();
    let (part, list) = (app.id("page/part"), app.id("page/list"));
    let build = |app: &mut App| {
        app.ui.settle();
        app.ui.build(part, 1, |children| {
            children.add("own", Element::label("own"), |_| {});
        });
        app.ui.build(list, 1, numbers);
        app.frame();
    };
    build(&mut app);
    build(&mut app);
    slot.set(false);
    app.frame();
    app.ui.scroll_to(list, [0.0, 400.0]);
    at_rest(&mut app);
    assert_eq!(app.text("page/part/other"), "other");
    assert_eq!(app.text("page/list/#22"), "22");
    // A slot again, its revision the same.
    slot.set(true);
    build(&mut app);
    assert_eq!(app.text("page/part/own"), "own");
}

#[test]
fn what_an_effect_views_runs_after_it_and_so_does_a_slot_viewed_there_later() {
    let mut app = App::empty();
    let (entry, other) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(true)));
    let expects = move |_: &mut Ui| {
        entry.get().expect("an entry");
    };
    app.ui.view(app.root, |children| {
        // Leaves the entry's readers first, which changes their order.
        let read = move || {
            if other.get() {
                format!("{:?}", entry.get())
            } else {
                String::new()
            }
        };
        children.add("read", Element::label(read), |_| {});
        let slot = children.add_slot("slot", Element::container());
        effect(move |ui| {
            let there = entry.with(Option::is_some);
            ui.view(slot, |children| {
                if there {
                    let shown = move || entry.get().expect("an entry").to_string();
                    children.add("shown", Element::label(shown), |_| {});
                    children.live("live", Element::container(), move |_| {
                        entry.get().expect("an entry");
                    });
                    children.add_slot("inner", Element::container());
                    effect(expects);
                }
            });
        });
    });
    app.frame();
    let inner = app.id("slot/inner");
    app.ui.view(inner, |_| {
        effect(expects);
    });
    app.frame();
    other.set(false);
    app.frame();
    entry.set(None);
    app.frame();
    assert!(app.ui.element(inner).is_none());
}

#[test]
fn what_a_handler_has_its_element_keep_goes_with_it_though_the_handler_made_something_first() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let runs = Runs::default();
    let ran = runs.clone();
    app.ui.view(app.root, |children| {
        let part = Element::button("Part").on_action(move |ui, action| {
            let ran = ran.clone();
            let _ = Signal::new(0);
            ui.view(action.element.expect("the part"), move |children| {
                children.once("kept", || {
                    effect(move |_| {
                        count.get();
                        ran.ran();
                    });
                });
            });
        });
        children.add("part", part, |_| {});
    });
    app.frame();
    app.press("part");
    app.frame();
    assert_eq!(runs.take(), 1);
    app.ui.remove(app.id("part"));
    app.frame();
    count.set(1);
    app.frame();
    assert_eq!(runs.take(), 0);
}

#[test]
fn what_was_made_untracked_in_a_view_that_panics_goes_with_the_view() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let runs = Runs::default();
    let ran = runs.clone();
    let root = app.root;
    let told = panics(|| {
        app.ui.view(root, move |_| {
            untracked(|| {
                effect(move |_| {
                    count.get();
                    ran.ran();
                });
                panic!("meant");
            });
        });
    });
    assert_eq!(told, "meant");
    app.ui.view(root, |_| {});
    app.ui.settle();
    runs.take();
    count.set(1);
    app.ui.settle();
    assert_eq!(runs.take(), 0);
}

#[test]
fn a_list_made_shorter_than_it_had_scrolled_shows_its_last_rows_at_once() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(100_usize));
    app.ui.view(app.root, |children| {
        let list = Element::list(move || count.get(), 20.0).style(list_style);
        children.live("list", list, numbers);
        children.live("made", Element::container(), move |children| {
            let list = Element::list(count.get(), 20.0).style(list_style);
            children.live("list", list, numbers);
        });
    });
    app.frame();
    at_rest(&mut app);
    let lists = [app.id("list"), app.id("made/list")];
    for list in lists {
        app.ui.scroll_to(list, [0.0, 10_000.0]);
    }
    at_rest(&mut app);
    count.set(10);
    app.frame();
    let shown = lists.map(|list| app.ui.children(list).to_vec());
    assert_eq!(shown.each_ref().map(Vec::len), [5, 5]);
    let places = shown.map(|rows| {
        rows.into_iter()
            .map(|row| app.ui.rect(row))
            .collect::<Vec<_>>()
    });
    at_rest(&mut app);
    for (list, places) in lists.into_iter().zip(places) {
        let rows = app.ui.children(list).iter();
        assert_eq!(
            rows.map(|&row| app.ui.rect(row)).collect::<Vec<_>>(),
            places
        );
    }
    assert_eq!(app.text("made/list/#9"), "9");
}

#[test]
fn a_host_that_ends_commits_what_is_typed_and_the_field_keeps_the_focus() {
    let mut app = App::empty();
    let kept = app.ui.in_scope(|| Signal::new(String::new()));
    app.ui.view(app.root, |children| {
        let field = Element::text_field("")
            .style(small)
            .on_action(move |_, action| {
                if let ActionKind::Committed(FieldValue::Text(text)) = &action.kind {
                    kept.set(text.clone());
                }
            });
        children.add("field", field, |_| {});
    });
    app.frame();
    let field = app.id("field");
    app.ui.set_focus(Some(field));
    app.typed("words");
    app.ui.commit_fields();
    app.ui.settle();
    assert_eq!(kept.get(), "words");
    assert_eq!(app.ui.focus(), Some(field));
}

#[test]
fn an_effect_made_by_a_handler_waits_for_what_gives_its_element() {
    let mut app = App::empty();
    let (entry, other) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(true)));
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("slot", Element::container());
        effect(move |ui| {
            // Leaves the first place among the readers of the entry to the handler's effect.
            other.get();
            let there = entry.with(Option::is_some);
            ui.view(slot, |children| {
                if there {
                    let button = Element::button("Go").on_press(move |_| {
                        effect(move |_| {
                            entry.get().expect("an entry");
                        });
                    });
                    children.add("go", button, |_| {});
                }
            });
        });
    });
    app.frame();
    app.press("slot/go");
    app.frame();
    other.set(false);
    app.frame();
    entry.set(None);
    app.frame();
}

#[test]
fn a_later_builder_is_told_by_the_child_that_differs_whatever_the_order_of_the_classes() {
    let mut app = App::empty();
    let more = app.ui.in_scope(|| Signal::new(false));
    app.ui.view(app.root, |children| {
        children.live("page", Element::container(), move |children| {
            let more = more.get();
            children.live("part", Element::container(), move |children| {
                let one = Element::label("a");
                let one = if more {
                    one.class("y").class("x")
                } else {
                    one.class("x").class("y")
                };
                children.add("a", one, |_| {});
                if more {
                    children.add("b", Element::label("b"), |_| {});
                }
            });
        });
    });
    app.frame();
    more.set(true);
    app.frame();
    let told = app.problems();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("`b`"), "{told:?}");
}

#[test]
fn what_a_handler_makes_once_its_element_went_goes_too() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(0));
    let runs = Runs::default();
    let ran = runs.clone();
    let root = app.root;
    app.ui.view(root, |children| {
        let state = Signal::new(0);
        let next = Element::button("Next").on_press(move |ui| {
            ui.view(root, |children| {
                children.add("page", Element::label("2"), |_| {});
            });
            let ran = ran.clone();
            effect(move |_| {
                count.get();
                state.get();
                ran.ran();
            });
        });
        children.add("next", next, |_| {});
    });
    app.frame();
    app.press("next");
    app.frame();
    runs.take();
    count.set(1);
    app.frame();
    assert_eq!(runs.take(), 0);
}

#[test]
fn an_action_whose_handler_went_before_its_turn_keeps_its_place_for_the_program() {
    let mut app = App::empty();
    let root = app.root;
    let plain = |children: &mut Children<'_>| {
        for name in ["a", "b", "c", "d"] {
            children.add(name, Element::button(name), |_| {});
        }
    };
    app.ui.view(root, |children| {
        let a = Element::button("a").on_press(move |ui| ui.view(root, plain));
        children.add("a", a, |_| {});
        children.add("b", Element::button("b").on_press(|_| {}), |_| {});
        children.add("c", Element::button("c"), |_| {});
        children.add("d", Element::button("d").on_press(|_| {}), |_| {});
    });
    app.frame();
    let ids = ["b", "c", "d"].map(|name| Some(app.id(name)));
    for name in ["a", "b", "c", "d"] {
        app.press(name);
    }
    let actions = app.ui.take_actions();
    let elements: Vec<_> = actions.iter().map(|action| action.element).collect();
    assert_eq!(elements, ids);
}

#[test]
fn an_effect_finds_up_to_date_what_another_effect_viewed() {
    let mut app = App::empty();
    let root = app.root;
    let count = app.ui.in_scope(|| Signal::new(1));
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let sees = Rc::clone(&seen);
    app.ui.in_scope(|| {
        let shown = Cell::new(false);
        effect(move |ui| {
            count.get();
            if !shown.replace(true) {
                ui.view(root, |children| {
                    let text = move || count.get().to_string();
                    children.add("count", Element::label(text), |_| {});
                });
            }
        });
        effect(move |ui| {
            count.get();
            let id = ui.element_by_path("main/count").expect("the count");
            let Kind::Label(text) = &ui.element(id).expect("there").kind else {
                panic!("a label")
            };
            sees.borrow_mut().push(text.clone());
        });
    });
    app.frame();
    count.set(2);
    app.frame();
    assert_eq!(*seen.borrow(), ["1", "2"]);
}

#[test]
fn an_effect_runs_once_for_a_change_told_through_a_live_child_of_another_effects_view() {
    let mut app = App::empty();
    let root = app.root;
    let (source, told) = app.ui.in_scope(|| (Signal::new(1), Signal::new(0)));
    let runs = Runs::default();
    let ran = runs.clone();
    app.ui.in_scope(|| {
        effect(move |ui| {
            ui.view(root, |children| {
                children.live("live", Element::container(), move |_| {
                    told.set(source.get())
                });
            });
        });
        effect(move |_| {
            source.get();
            told.get();
            ran.ran();
        });
    });
    app.frame();
    runs.take();
    source.set(2);
    app.frame();
    assert_eq!(runs.take(), 1);
}

#[test]
fn nested_effects_go_from_the_outside_in_whatever_the_order_of_the_readers() {
    let mut app = App::empty();
    let root = app.root;
    let (entry, other) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(true)));
    app.ui.in_scope(|| {
        effect(move |ui| {
            let there = entry.with(Option::is_some);
            other.get();
            ui.view(root, |children| {
                if !there {
                    return;
                }
                children.live("a", Element::container(), move |children| {
                    entry.get().expect("a");
                    children.live("b", Element::container(), move |children| {
                        entry.get().expect("b");
                        let slot = children.add_slot("c", Element::container());
                        effect(move |ui| {
                            entry.get().expect("c");
                            ui.view(slot, |children| {
                                let text = move || entry.get().expect("d").to_string();
                                children.add("d", Element::label(text), |_| {});
                                effect(move |_| {
                                    entry.get().expect("e");
                                });
                            });
                        });
                    });
                });
            });
        });
    });
    app.frame();
    assert_eq!(app.text("a/b/c/d"), "1");
    entry.set(Some(2));
    app.frame();
    assert_eq!(app.text("a/b/c/d"), "2");
    other.set(false);
    app.frame();
    entry.set(None);
    app.frame();
    entry.set(Some(3));
    app.frame();
    assert_eq!(app.text("a/b/c/d"), "3");
}

#[test]
fn what_an_effect_viewed_waits_for_the_one_that_replaces_it() {
    let mut app = App::empty();
    let (entry, other) = app.ui.in_scope(|| (Signal::new(Some(1)), Signal::new(0)));
    app.ui.view(app.root, move |children| {
        children.live("panel", Element::container(), move |children| {
            other.get();
            let there = entry.with(Option::is_some);
            // Takes the place of the effect that went, at each run.
            let _ = Signal::new(0);
            let slot = children.add_slot("slot", Element::container());
            effect(move |ui| {
                ui.view(slot, move |children| {
                    if there {
                        let text = move || entry.get().expect("an entry").to_string();
                        children.add("name", Element::label(text), |_| {});
                        // The same one, which the next effect gives again.
                        children.live("kept", Element::container(), move |_| {
                            entry.get().expect("an entry");
                        });
                    }
                });
            });
        });
    });
    app.frame();
    other.set(1);
    app.frame();
    entry.set(None);
    app.frame();
    assert!(app.ui.element_by_path("main/panel/slot/name").is_none());
}

/// Numbers that look drawn at random, the same for one seed.
struct Drawn(u64);

impl Drawn {
    fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % most
    }
}

/// What reads what, in a tree drawn at random.
struct Watched {
    signals: Vec<Signal<u64>>,
    /// By the path of each builder and effect.
    read: RefCell<HashMap<String, Read>>,
}

/// What a builder or an effect read last.
struct Read {
    one: usize,
    /// It read half of the signal, by a memo.
    halved: bool,
    /// None once what read it went, what it gave staying.
    value: Option<u64>,
}

impl Read {
    fn of(&self, signals: &[u64]) -> u64 {
        signals[self.one] / if self.halved { 2 } else { 1 }
    }
}

impl Watched {
    fn now(&self) -> Vec<u64> {
        let signals = self.signals.iter();
        signals.map(|signal| signal.get_untracked()).collect()
    }

    /// Something runs at `path`: all that is around it has to be up to date.
    fn runs(&self, path: &str) {
        let read = self.read.borrow();
        for (at, _) in path.match_indices('/').skip(1) {
            if let Some(around) = read.get(&path[..at])
                && let Some(value) = around.value
            {
                let now = around.of(&self.now());
                assert_eq!(value, now, "{path} runs before {}", &path[..at]);
            }
        }
    }

    /// What stands at `path` reads the signal `one`.
    fn read(&self, path: &str, one: usize) -> u64 {
        self.runs(path);
        self.signals[one].get()
    }

    /// What gives the elements below `path` reads the signal `one`, or `half` of it.
    fn builds(&self, path: &str, one: usize, half: Option<Memo<u64>>) -> u64 {
        self.runs(path);
        let value = half.map_or_else(|| self.signals[one].get(), |half| half.get());
        let read = Read {
            one,
            halved: half.is_some(),
            value: Some(value),
        };
        self.read.borrow_mut().insert(path.to_owned(), read);
        value
    }

    /// What read the signal `one` for `path` went.
    fn goes(&self, path: &str, one: usize) {
        let read = Read {
            one,
            halved: false,
            value: None,
        };
        self.read.borrow_mut().insert(path.to_owned(), read);
    }
}

/// A panel whose builder runs again makes another effect, which gives its live child again; an effect of the
/// view's then reads the page that this child shows. `again`: how many times the panel ran again before.
fn last_row_found(again: u64) -> (String, String) {
    let mut app = App::empty();
    let (rows, other) = app.ui.in_scope(|| (Signal::new(1_u64), Signal::new(0_u64)));
    let found = Rc::new(RefCell::new(String::new()));
    let finds = Rc::clone(&found);
    app.ui.view(app.root, move |children| {
        children.live("panel", Element::container(), move |children| {
            other.get();
            let slot = children.add_slot("slot", Element::container());
            effect(move |ui| {
                ui.view(slot, move |children| {
                    children.live("page", Element::container(), move |children| {
                        for row in 0..rows.get() {
                            children.add(row, Element::button(format!("row {row}")), |_| {});
                        }
                    });
                });
            });
        });
        // Finds the last row, as one that gives it the focus.
        effect(move |ui| {
            let last = format!("main/panel/slot/page/#{}", rows.get() - 1);
            let there = ui.element_by_path(&last).is_some();
            *finds.borrow_mut() = format!("{last}: {there}");
        });
    });
    app.frame();
    for value in 1..=again {
        other.set(value);
        app.frame();
    }
    // Alone: nothing around the page is to run.
    rows.set(2);
    app.frame();
    let found = found.borrow().clone();
    (found, "main/panel/slot/page/#1: true".to_owned())
}

#[test]
fn an_effect_finds_the_page_that_another_gave_though_its_panel_ran_again() {
    for again in 0..3 {
        let (found, expected) = last_row_found(again);
        assert_eq!(found, expected, "again {again}");
    }
}

#[test]
fn an_effect_finds_the_text_though_a_memo_of_the_effect_around_may_change() {
    let mut app = App::empty();
    let count = app.ui.in_scope(|| Signal::new(1_u64));
    let found = Rc::new(RefCell::new(String::new()));
    let finds = Rc::clone(&found);
    app.ui.view(app.root, move |children| {
        let slot = children.add_slot("slot", Element::container());
        effect(move |ui| {
            count.get();
            if let Some(id) = ui.element_by_path("main/slot/text")
                && let Kind::Label(text) = &ui.element(id).expect("there").kind
            {
                finds.borrow_mut().clone_from(text);
            }
        });
        let any = Memo::new(move || count.get() > 0);
        effect(move |ui| {
            any.get();
            ui.view(slot, move |children| {
                children.add(
                    "text",
                    Element::label(move || count.get().to_string()),
                    |_| {},
                );
            });
        });
    });
    app.frame();
    count.set(2);
    app.frame();
    assert_eq!(*found.borrow(), "2");
}

/// An effect within a live child kept, `page`, stops showing the entry; an effect of the view's takes the
/// entry out as `asked` changes, which the entry's own text reads too.
fn entry_taken_out_by_an_effect(again: u64) {
    let mut app = App::empty();
    let (entry, asked, other) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(false), Signal::new(0_u64)));
    app.ui.view(app.root, move |children| {
        children.live("panel", Element::container(), move |children| {
            other.get();
            let slot = children.add_slot("slot", Element::container());
            effect(move |ui| {
                ui.view(slot, move |children| {
                    children.live("page", Element::container(), move |children| {
                        let part = children.add_slot("part", Element::container());
                        effect(move |ui| {
                            let there = entry.with(Option::is_some);
                            ui.view(part, move |children| {
                                if there {
                                    let text = move || {
                                        format!(
                                            "{} {}",
                                            asked.get(),
                                            entry.get().expect("an entry")
                                        )
                                    };
                                    children.add("name", Element::label(text), |_| {});
                                }
                            });
                        });
                    });
                });
            });
        });
        effect(move |_| {
            if asked.get() {
                entry.set(None);
            }
        });
    });
    app.frame();
    for value in 1..=again {
        other.set(value);
        app.frame();
    }
    asked.set(true);
    app.frame();
    assert!(
        app.ui
            .element_by_path("main/panel/slot/page/part/name")
            .is_none()
    );
}

#[test]
fn an_entry_that_an_effect_takes_out_is_read_no_more_though_its_panel_ran_again() {
    for again in 0..3 {
        entry_taken_out_by_an_effect(again);
    }
}

/// Notes, as `rows` changes, whether the last row of the list at `path` is there.
fn finds_last_row(rows: Signal<u64>, path: &'static str, found: &Rc<Cell<Option<bool>>>) {
    let found = Rc::clone(found);
    effect(move |ui| {
        let last = format!("main/{path}/#{}", rows.get() - 1);
        found.set(Some(ui.element_by_path(&last).is_some()));
    });
}

fn rows_live(children: &mut Children<'_>, rows: Signal<u64>) {
    children.live("list", Element::container(), move |children| {
        for row in 0..rows.get() {
            children.add(row, Element::button(format!("row {row}")), |_| {});
        }
    });
}

/// A button opens a page in the place of the one that it is in.
#[test]
fn an_effect_finds_the_row_of_a_page_that_a_button_gone_since_opened() {
    let mut app = App::empty();
    let rows = app.ui.in_scope(|| Signal::new(1_u64));
    let found = Rc::new(Cell::new(None));
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        finds_last_row(rows, "page/list", &found);
        effect(move |ui| {
            ui.view(slot, move |children| {
                let open = Element::button("Open").on_press(move |ui| {
                    ui.view(slot, move |children| rows_live(children, rows));
                });
                children.add("open", open, |_| {});
            });
        });
    });
    app.frame();
    app.press("page/open");
    app.frame();
    rows.set(2);
    app.frame();
    assert_eq!(found.get(), Some(true), "the last row");
}

/// The effect that viewed a slot went for good.
#[test]
fn an_effect_finds_the_row_of_a_page_whose_effect_went() {
    let mut app = App::empty();
    let (rows, opens) = app.ui.in_scope(|| (Signal::new(1_u64), Signal::new(true)));
    let found = Rc::new(Cell::new(None));
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        finds_last_row(rows, "page/list", &found);
        children.live("side", Element::container(), move |_| {
            if opens.get() {
                effect(move |ui| ui.view(slot, move |children| rows_live(children, rows)));
            }
        });
    });
    app.frame();
    opens.set(false);
    app.frame();
    rows.set(2);
    app.frame();
    assert_eq!(found.get(), Some(true), "the last row");
}

/// A memo of a part about to go, which an effect there reads. `label`: whether that effect views a label.
fn memo_of_a_part_about_to_go(label: bool) {
    let mut app = App::empty();
    let (entry, other) = app.ui.in_scope(|| (Signal::new(Some(1)), Signal::new(0)));
    app.ui.view(app.root, |children| {
        children.live("panel", Element::container(), move |children| {
            let there = entry.with(Option::is_some);
            let slot = children.add_slot("slot", Element::container());
            effect(move |ui| {
                ui.view(slot, move |children| {
                    if !there {
                        return;
                    }
                    let double = Memo::new(move || 2 * entry.get().expect("an entry"));
                    let inner = children.add_slot("inner", Element::container());
                    effect(move |ui| {
                        double.get();
                        ui.view(inner, move |children| {
                            if label {
                                let text = Element::label(move || other.get().to_string());
                                children.add("text", text, |_| {});
                            }
                        });
                    });
                });
            });
        });
    });
    app.frame();
    other.set(1);
    entry.set(None);
    app.frame();
}

#[test]
fn a_memo_of_a_part_about_to_go_is_not_worked_out() {
    memo_of_a_part_about_to_go(true);
    memo_of_a_part_about_to_go(false);
}

/// A builder shares a memo by a signal, and takes it back as it runs again.
#[test]
fn a_memo_that_a_builder_takes_back_is_not_worked_out_before_it() {
    let mut app = App::empty();
    let (entry, other, shared) = app.ui.in_scope(|| {
        (
            Signal::new(Some(1)),
            Signal::new(0),
            Signal::new(None::<Memo<i32>>),
        )
    });
    app.ui.view(app.root, |children| {
        children.live("panel", Element::container(), move |_| {
            let there = entry.with(Option::is_some);
            shared.update(|shared| {
                *shared = there.then(|| Memo::new(move || 2 * entry.get().expect("an entry")));
            });
        });
        let slot = children.add_slot("slot", Element::container());
        effect(move |ui| {
            let double = shared.get().map(|double| double.get());
            ui.view(slot, move |children| {
                let text = Element::label(move || format!("{double:?} {}", other.get()));
                children.add("text", text, |_| {});
            });
        });
    });
    app.frame();
    other.set(1);
    entry.set(None);
    app.frame();
    assert_eq!(app.text("slot/text"), "None 1");
}

/// An effect clears the choice as the entry goes, which builds the outer panel again.
#[test]
fn a_label_about_to_go_waits_though_two_effects_around_went() {
    let mut app = App::empty();
    let (entry, chosen) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(true)));
    app.ui.view(app.root, |children| {
        effect(move |_| {
            if entry.with(Option::is_none) {
                chosen.set(false);
            }
        });
        children.live("outer", Element::container(), move |children| {
            chosen.get();
            let slot = children.add_slot("slot", Element::container());
            effect(move |ui| {
                ui.view(slot, move |children| {
                    children.live("panel", Element::container(), move |children| {
                        let there = entry.with(Option::is_some);
                        let slot = children.add_slot("slot", Element::container());
                        effect(move |ui| {
                            ui.view(slot, move |children| {
                                if there {
                                    let text = move || entry.get().expect("an entry").to_string();
                                    children.add("name", Element::label(text), |_| {});
                                }
                            });
                        });
                    });
                });
            });
        });
    });
    app.frame();
    entry.set(None);
    app.frame();
}

/// A slot that the host built, given again by an effect's view.
#[test]
fn what_the_host_built_waits_for_the_effect_that_gives_its_slot_again() {
    let mut app = App::empty();
    let entry = app.ui.in_scope(|| Signal::new(Some(1)));
    let root = app.root;
    app.ui.build(root, 1, |children| {
        children.add_slot("slot", Element::container());
    });
    let slot = app.id("slot");
    app.ui.build(slot, 1, |children| {
        let text = move || entry.get().expect("an entry").to_string();
        children.add("name", Element::label(text), |_| {});
    });
    app.ui.in_scope(|| {
        effect(move |ui| {
            let there = entry.with(Option::is_some);
            ui.view(root, |children| {
                if there {
                    children.add_slot("slot", Element::container());
                }
            });
        });
    });
    app.frame();
    entry.set(None);
    app.frame();
}

/// A button given first by the outer builder, then by the view of the element that it is in.
#[test]
fn what_a_handler_made_waits_for_the_view_that_gives_its_button_now() {
    let mut app = App::empty();
    let (entry, other, viewed) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(0), Signal::new(false)));
    fn button(children: &mut Children<'_>, entry: Signal<Option<i32>>) {
        let go = Element::button("Go").on_press(move |_| {
            effect(move |_| {
                entry.get().expect("an entry");
            });
        });
        children.add("go", go, |_| {});
    }
    app.ui.view(app.root, |children| {
        children.live("outer", Element::container(), move |children| {
            if viewed.get() {
                effect(move |_| {
                    // Leaves its place among the entry's readers to the last of them.
                    if other.get() == 0 {
                        entry.with(Option::is_some);
                    }
                });
                let part = children.add_slot("part", Element::container());
                effect(move |ui| {
                    let there = entry.with(Option::is_some);
                    ui.view(part, |children| {
                        if there {
                            button(children, entry);
                        }
                    });
                });
            } else {
                children.add("part", Element::container(), |children| {
                    button(children, entry)
                });
            }
        });
    });
    app.frame();
    viewed.set(true);
    app.frame();
    app.press("outer/part/go");
    app.frame();
    other.set(1);
    app.frame();
    entry.set(None);
    app.frame();
}

/// Gives a part of a tree, as `seed` draws it, with more or fewer children as `more` says: labels, live
/// children, and slots that effects view, each reading a signal or a memo.
fn drawn_part(
    children: &mut Children<'_>,
    seed: u64,
    deep: u32,
    path: &str,
    more: u64,
    watched: &Rc<Watched>,
) {
    let mut drawn = Drawn(seed | 1);
    drawn.below(2);
    for key in 0..=(drawn.below(2) + more % 3) {
        let next = drawn.below(u64::MAX);
        let one = usize::try_from(drawn.below(watched.signals.len() as u64)).expect("a few");
        let path = format!("{path}/{key}");
        let watched = Rc::clone(watched);
        match if deep == 0 {
            drawn.below(3)
        } else {
            drawn.below(9)
        } {
            0 | 1 => {
                let text = move || format!("{one}:{}", watched.read(&path, one));
                children.add(key, Element::label(text), |_| {});
            }
            2 => {
                let value = Memo::new(move || watched.read(&path, one));
                let text = move || format!("{one}:{}", value.get());
                children.add(key, Element::label(text), |_| {});
            }
            3 | 4 => {
                children.live(key, Element::container(), move |children| {
                    let half = half_at_times(watched.signals[one], next);
                    let now = watched.builds(&path, one, half);
                    if next % 3 == 1 {
                        // Has what it makes take other places in the graph than at its last run.
                        let _ = Signal::new(0);
                    }
                    drawn_part(children, next, deep - 1, &path, now, &watched);
                });
            }
            _ => {
                let slot = children.add_slot(key, Element::container());
                let page = Page {
                    slot,
                    seed: next,
                    deep: deep - 1,
                    path,
                    one,
                    watched,
                };
                drawn_slot(children, key, drawn.below(4), page);
            }
        }
    }
}

/// Half of `signal`, for what reads it so at times, as `seed` says.
fn half_at_times(signal: Signal<u64>, seed: u64) -> Option<Memo<u64>> {
    (seed % 5 < 2).then(|| Memo::new(move || signal.get() / 2))
}

/// What is viewed in a slot.
#[derive(Clone)]
struct Page {
    slot: ElementId,
    seed: u64,
    deep: u32,
    path: String,
    one: usize,
    watched: Rc<Watched>,
}

impl Page {
    fn view(&self, ui: &mut Ui, seed: u64, more: u64) {
        ui.view(self.slot, |children| {
            drawn_part(children, seed, self.deep, &self.path, more, &self.watched);
        });
    }

    /// A button that opens the page.
    fn button(self) -> Element {
        Element::button("Open").on_press(move |ui| self.view(ui, self.seed, 1))
    }

    /// Makes an effect that views the page.
    fn follow(self) {
        let half = half_at_times(self.watched.signals[self.one], self.seed);
        effect(move |ui| {
            let now = self.watched.builds(&self.path, self.one, half);
            let page = self.clone();
            ui.view(self.slot, move |children| {
                drawn_part(
                    children,
                    page.seed,
                    page.deep,
                    &page.path,
                    now,
                    &page.watched,
                );
                if page.seed % 7 < 2 {
                    // Another page takes its place at times, as after a form.
                    let leaves = page.watched.signals[(page.one + 2) % 4];
                    effect(move |ui| {
                        if leaves.get() % 5 == 4 {
                            page.view(ui, page.seed, now + 1);
                        }
                    });
                }
            });
        });
    }
}

/// Has effects and buttons view `page`, in one of four ways, as `way` says.
fn drawn_slot(children: &mut Children<'_>, key: u64, way: u64, page: Page) {
    if way < 3 && page.seed % 4 == 0 {
        children.add(format!("bar {key}"), page.clone().button(), |_| {});
    }
    match way {
        0 => page.follow(),
        // Its effect goes at times, and what it viewed stays.
        1 => {
            children.live(format!("side {key}"), Element::container(), move |_| {
                if page.watched.signals[(page.one + 1) % 4].get() % 3 == 0 {
                    page.watched.goes(&page.path, page.one);
                } else {
                    page.clone().follow();
                }
            });
        }
        2 => {
            children.add(format!("keeps {key}"), Element::container(), |children| {
                children.once("kept", || page.follow());
            });
        }
        // The page opens in the place of the button that opens it.
        _ => {
            let half = half_at_times(page.watched.signals[page.one], page.seed);
            effect(move |ui| {
                page.watched.builds(&page.path, page.one, half);
                let button = page.clone().button();
                ui.view(page.slot, |children| {
                    children.add("open", button, |_| {});
                });
            });
        }
    }
}

/// The labels below `id`, at `path`, each with the signal that it shows and the text of its value; without
/// those of the parts whose path `leaves_out`.
fn shown_labels(
    ui: &Ui,
    (id, path): (ElementId, String),
    leaves_out: &dyn Fn(&str) -> bool,
    labels: &mut Vec<(usize, String)>,
) {
    if leaves_out(&path) {
        return;
    }
    if let Kind::Label(text) = &ui.element(id).expect("there").kind {
        let (one, shown) = text.split_once(':').expect("its signal");
        labels.push((one.parse().expect("a number"), shown.to_owned()));
    }
    for &child in ui.children(id) {
        let key = ui
            .path(child)
            .expect("there")
            .pop()
            .expect("its key")
            .to_string();
        let path = format!("{path}/{}", key.trim_start_matches('#'));
        shown_labels(ui, (child, path), leaves_out, labels);
    }
}

/// Presses the buttons that lie below `id`.
fn press_all(ui: &mut Ui, id: ElementId) {
    for child in ui.children(id).to_vec() {
        press_all(ui, child);
    }
    if let Kind::Button { .. } = ui.element(id).expect("there").kind {
        ui.act(Action::new(Some(id), ActionKind::Press, Origin::Person));
    }
}

#[test]
fn in_a_tree_of_any_shape_nothing_runs_before_what_is_around_it_and_all_is_up_to_date() {
    let looked = Rc::new(Cell::new(0));
    for seed in 1..=200_u64 {
        let mut app = App::empty();
        let signals = app.ui.in_scope(|| (0..4).map(|_| Signal::new(0)).collect());
        let watched = Rc::new(Watched {
            signals,
            read: RefCell::default(),
        });
        let (given, looked) = (Rc::clone(&watched), Rc::clone(&looked));
        let root = app.root;
        app.ui.view(root, move |children| {
            let seen = Rc::clone(&given);
            if seed % 3 == 0 {
                // Changes a signal as the others settle.
                effect(move |_| {
                    let one = seen.signals[0].get();
                    if one % 2 == 1 {
                        seen.signals[1].set(one);
                    }
                });
            } else {
                effect(finds_all_up_to_date(root, seen, looked));
            }
            let seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            drawn_part(children, seed, 4, "", 1, &given);
        });
        app.ui.settle();
        let mut drawn = Drawn(seed);
        for step in 0..12 {
            if step % 4 == 3 {
                press_all(&mut app.ui, root);
                app.ui.settle();
            }
            for signal in &watched.signals {
                if drawn.below(2) == 0 {
                    signal.set(drawn.below(6));
                }
            }
            app.ui.settle();
            let mut labels = Vec::new();
            shown_labels(&app.ui, (root, String::new()), &|_| false, &mut labels);
            for (one, shown) in labels {
                let now = watched.signals[one].get_untracked().to_string();
                assert_eq!(shown, now, "seed {seed}");
            }
        }
        at_rest(&mut app);
        assert_eq!(app.problems(), [""; 0], "seed {seed}");
    }
    assert!(looked.get() > 1000, "{}", looked.get());
}

/// An effect of the view of `root`, which finds each element up to date, but where what is around the element
/// read what changed: another effect, which comes later, may give it again.
fn finds_all_up_to_date(
    root: ElementId,
    watched: Rc<Watched>,
    looked: Rc<Cell<usize>>,
) -> impl Fn(&mut Ui) {
    let before = RefCell::new(vec![0; 4]);
    move |ui| {
        let now: Vec<u64> = watched.signals.iter().map(|signal| signal.get()).collect();
        let before = before.replace(now.clone());
        let read = watched.read.borrow();
        let changed = |path: &str| {
            read.get(path).is_some_and(|read| {
                // The next one says, at times, whether there is an effect.
                let next = (read.one + 1) % 4;
                read.of(&now) != read.of(&before) || now[next] != before[next]
            })
        };
        let mut labels = Vec::new();
        shown_labels(ui, (root, String::new()), &changed, &mut labels);
        looked.set(looked.get() + labels.len());
        for (one, shown) in labels {
            assert_eq!(shown, now[one].to_string(), "for an effect");
        }
    }
}

/// An effect views the page of an entry in a slot; `opens` says what views the entry's details there since. The
/// entry then goes: whether the effect knows by a memo is `by_memo`.
fn details_opened(opens: Opens, by_memo: bool, live: bool) {
    let mut app = App::empty();
    let (entry, done) = app
        .ui
        .in_scope(|| (Signal::new(Some(1)), Signal::new(false)));
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        let details = move |ui: &mut Ui| {
            ui.view(slot, move |children| {
                let text = move || entry.get().expect("an entry").to_string();
                if live {
                    children.live("name", Element::container(), move |children| {
                        children.add("text", Element::label(text()), |_| {});
                    });
                } else {
                    children.add("name", Element::label(text), |_| {});
                }
            });
        };
        if opens == Opens::Bar {
            children.add("open", Element::button("Details").on_press(details), |_| {});
        }
        let is_there = Memo::new(move || entry.with(Option::is_some));
        effect(move |ui| {
            let there = if by_memo {
                is_there.get()
            } else {
                entry.with(Option::is_some)
            };
            ui.view(slot, move |children| match opens {
                _ if !there => {
                    children.add("none", Element::label("Nothing chosen"), |_| {});
                }
                Opens::Bar => {}
                Opens::Page => {
                    children.add("open", Element::button("Details").on_press(details), |_| {});
                }
                Opens::Effect => effect(move |ui| {
                    if done.get() {
                        details(ui);
                    }
                }),
            });
        });
    });
    app.frame();
    match opens {
        Opens::Bar => app.press("open"),
        Opens::Page => app.press("page/open"),
        Opens::Effect => done.set(true),
    }
    app.frame();
    assert_eq!(
        app.text(if live { "page/name/text" } else { "page/name" }),
        "1"
    );
    entry.set(None);
    app.frame();
    assert_eq!(app.text("page/none"), "Nothing chosen");
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opens {
    /// A button beside the slot.
    Bar,
    /// A button of the page.
    Page,
    /// An effect of the page.
    Effect,
}

#[test]
fn details_opened_in_a_slot_wait_for_the_effect_that_viewed_it_before() {
    for opens in [Opens::Bar, Opens::Page, Opens::Effect] {
        for by_memo in [false, true] {
            for live in [false, true] {
                details_opened(opens, by_memo, live);
            }
        }
    }
}

/// A builder shares a memo, which it takes back as the entry goes; all of it lies in a page whose effect may
/// not have to run.
#[test]
fn a_memo_that_a_builder_of_a_page_takes_back_is_not_worked_out_before_it() {
    let mut app = App::empty();
    let (entry, other, shared) = app.ui.in_scope(|| {
        let shared = Signal::new(None::<Memo<i32>>);
        (Signal::new(Some(1)), Signal::new(0), shared)
    });
    app.ui.view(app.root, |children| {
        let page = children.add_slot("page", Element::container());
        let small = Memo::new(move || other.get() < 10);
        effect(move |ui| {
            small.get();
            ui.view(page, |children| {
                children.live("panel", Element::container(), move |_| {
                    let there = entry.with(Option::is_some);
                    let double = move || 2 * entry.get().expect("an entry");
                    shared.set(there.then(|| Memo::new(double)));
                });
                let slot = children.add_slot("slot", Element::container());
                effect(move |ui| {
                    let double = shared.get().map(|double| double.get());
                    ui.view(slot, move |children| {
                        let text = move || format!("{double:?} {}", other.get());
                        children.add("text", Element::label(text), |_| {});
                    });
                });
            });
        });
    });
    app.frame();
    other.set(1);
    entry.set(None);
    app.frame();
    assert_eq!(app.text("page/slot/text"), "None 1");
}

#[test]
fn a_child_that_becomes_a_slot_lets_go_of_the_children_it_was_given() {
    for live in [false, true] {
        let mut app = App::empty();
        let (as_slot, count) = app.ui.in_scope(|| (Signal::new(false), Signal::new(0)));
        app.ui.view(app.root, |children| {
            children.live("panel", Element::container(), move |children| {
                let part = move |children: &mut Children<'_>| {
                    let double = Memo::new(move || 2 * count.get());
                    let text = move || double.get().to_string();
                    children.add("text", Element::label(text), |_| {});
                };
                if as_slot.get() {
                    children.add_slot("part", Element::container());
                } else if live {
                    children.live("part", Element::container(), part);
                } else {
                    children.add("part", Element::container(), part);
                }
            });
        });
        app.frame();
        assert_eq!(app.text("panel/part/text"), "0");
        as_slot.set(true);
        app.frame();
        count.set(1);
        app.frame();
        let part = app.id("panel/part");
        assert!(app.ui.children(part).is_empty());
    }
}

#[test]
fn another_page_that_uses_the_same_key_gives_its_own_live_child() {
    let mut app = App::empty();
    let settings = app.ui.in_scope(|| Signal::new(false));
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        effect(move |ui| {
            let settings = settings.get();
            ui.view(slot, |children| {
                if settings {
                    children.live("content", Element::container(), |children| {
                        children.add("text", Element::label("Settings"), |_| {});
                    });
                } else {
                    children.live("content", Element::container(), |children| {
                        children.add("text", Element::label("Home"), |_| {});
                    });
                }
            });
        });
    });
    app.frame();
    assert_eq!(app.text("page/content/text"), "Home");
    settings.set(true);
    app.frame();
    assert_eq!(app.text("page/content/text"), "Settings");
    assert_eq!(app.problems(), [""; 0]);
}

/// What a page keeps, in its own element or, `deep`, in a toolbar of its own.
fn page_that_keeps(
    children: &mut Children<'_>,
    deep: bool,
    keeps: impl Fn(&mut Children<'_>) -> String + 'static,
) {
    if !deep {
        let text = keeps(children);
        children.add("text", Element::label(text), |_| {});
        return;
    }
    children.add("toolbar", Element::container(), |children| {
        let text = keeps(children);
        children.add("text", Element::label(text), |_| {});
    });
}

#[test]
fn another_page_that_uses_the_same_key_keeps_nothing_of_the_first() {
    for deep in [false, true] {
        let mut app = App::empty();
        let (settings, value) = app.ui.in_scope(|| (Signal::new(false), Signal::new(0)));
        let ran = Runs::default();
        let runs = ran.clone();
        app.ui.view(app.root, |children| {
            children.live("window", Element::container(), move |children| {
                if settings.get() {
                    children.live("content", Element::container(), move |children| {
                        page_that_keeps(children, deep, |children| {
                            children.once("open", || false).to_string()
                        });
                    });
                    return;
                }
                let runs = runs.clone();
                children.live("content", Element::container(), move |children| {
                    let runs = runs.clone();
                    page_that_keeps(children, deep, move |children| {
                        let runs = runs.clone();
                        children.once("saves", || {
                            effect(move |_| {
                                value.get();
                                runs.ran();
                            });
                        });
                        children.once("open", || 5).to_string()
                    });
                });
            });
        });
        app.frame();
        let text = if deep {
            "window/content/toolbar/text"
        } else {
            "window/content/text"
        };
        assert_eq!((app.text(text), ran.take()), ("5", 1));
        settings.set(true);
        app.frame();
        value.set(1);
        app.frame();
        assert_eq!((app.text(text), ran.take()), ("false", 0));
        assert_eq!(app.problems(), [""; 0]);
    }
}

/// A live child that captured nothing of the view keeps the signals that it made.
#[test]
fn a_view_given_again_keeps_what_a_live_child_that_captured_nothing_made() {
    let mut app = App::empty();
    let again = app.ui.in_scope(|| Signal::new(0));
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        effect(move |ui| {
            again.get();
            ui.view(slot, |children| {
                children.live("card", Element::container(), |children| {
                    let open = Signal::new(false);
                    let button = Element::button("Open").on_press(move |_| open.set(true));
                    children.add("button", button, |_| {});
                    children.add(
                        "text",
                        Element::label(move || open.get().to_string()),
                        |_| {},
                    );
                });
            });
        });
    });
    app.frame();
    app.press("page/card/button");
    app.frame();
    assert_eq!(app.text("page/card/text"), "true");
    again.set(1);
    app.frame();
    assert_eq!(app.text("page/card/text"), "true");
}

/// The page of an album, viewed again for another: its live child reads a signal that the view made, as does
/// the live child of that one.
#[test]
fn a_view_given_again_gives_its_live_children_again() {
    let mut app = App::empty();
    let album = app.ui.in_scope(|| Signal::new(1));
    let filters = Rc::new(RefCell::new(Vec::new()));
    let made = Rc::clone(&filters);
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        effect(move |ui| {
            let album = album.get();
            ui.view(slot, |children| {
                let filter = Signal::new("all");
                made.borrow_mut().push(filter);
                children.live("songs", Element::container(), move |children| {
                    filter.get();
                    children.live("shown", Element::container(), move |children| {
                        let text = format!("{album} {}", filter.get());
                        children.add("text", Element::label(text), |_| {});
                    });
                });
            });
        });
    });
    app.frame();
    assert_eq!(app.text("page/songs/shown/text"), "1 all");
    let shown = app.id("page/songs/shown/text");
    album.set(2);
    app.frame();
    assert_eq!(app.text("page/songs/shown/text"), "2 all");
    assert_eq!(app.id("page/songs/shown/text"), shown, "matched by its key");
    filters.borrow()[1].set("some");
    app.frame();
    assert_eq!(app.text("page/songs/shown/text"), "2 some");
    assert_eq!(app.problems(), [""; 0]);
}

#[test]
fn a_live_list_that_scrolled_and_becomes_a_slot_asks_for_no_more_frames() {
    let mut app = App::empty();
    let live = app.ui.in_scope(|| Signal::new(true));
    app.ui.view(app.root, |children| {
        children.live("page", Element::container(), move |children| {
            let list = Element::list(1000, 20.0).style(list_style);
            if live.get() {
                children.live("list", list, numbers);
            } else {
                children.add_slot("list", list);
            }
        });
    });
    app.frame();
    at_rest(&mut app);
    app.ui.scroll_to(app.id("page/list"), [0.0, 400.0]);
    live.set(false);
    at_rest(&mut app);
}

/// The button is itself the live child that the page viewed by its handler replaces.
#[test]
fn what_a_handler_makes_once_another_page_took_its_place_goes_too() {
    let mut app = App::empty();
    let value = app.ui.in_scope(|| Signal::new(0));
    let ran = Runs::default();
    let runs = ran.clone();
    app.ui.view(app.root, |children| {
        let slot = children.add_slot("page", Element::container());
        let runs = runs.clone();
        effect(move |ui| {
            let runs = runs.clone();
            ui.view(slot, move |children| {
                let button = Element::button("Next").on_press(move |ui| {
                    ui.view(slot, |children| {
                        children.live("card", Element::button("Done"), |_| {});
                    });
                    let runs = runs.clone();
                    effect(move |_| {
                        value.get();
                        runs.ran();
                    });
                });
                children.live("card", button, |children| {
                    children.once("kept", || Signal::new(0));
                });
            });
        });
    });
    app.frame();
    app.press("page/card");
    app.frame();
    ran.take();
    app.ui.view(app.root, |_| {});
    app.frame();
    value.set(1);
    app.frame();
    assert_eq!(ran.take(), 0, "all is gone");
}

#[test]
fn a_shortcut_and_escape_reach_the_program_whatever_handler_holds_the_focus() {
    let mut app = App::empty();
    let fill = [Declaration::new("fullscreen", "Fill the screen", "window")];
    let actions = Actions::new(fill).expect("a set of actions");
    app.ui.set_actions(actions);
    let table = Shortcuts::from_text("keys", "scope global {\n    F11 fullscreen\n}\n");
    app.ui.set_shortcuts(&[table]).expect("a right table");
    let handled = Rc::new(RefCell::new(Vec::new()));
    let given = Rc::clone(&handled);
    app.ui.view(app.root, |children| {
        for (key, element) in [
            ("field", Element::text_field("")),
            ("slider", Element::slider(0.5, 0.0, 1.0, 0.1)),
        ] {
            let given = Rc::clone(&given);
            let element = element.style(small);
            let element = element.on_action(move |_, action| {
                given.borrow_mut().push(action.kind.clone());
            });
            children.add(key, element, |_| {});
        }
    });
    app.frame();
    for (at, code, key) in [
        ("field", KeyCode::F11, NamedKey::F11),
        ("slider", KeyCode::Enter, NamedKey::Enter),
        ("field", KeyCode::Escape, NamedKey::Escape),
    ] {
        app.ui.set_focus(Some(app.id(at)));
        let event = KeyEvent::new(code, Pressed::Named(key), ButtonState::Pressed);
        let time = EventTime::simulated(Instant::ZERO);
        let _ = app.ui.event(Event::new(MAIN, time, Input::Key(&event)));
    }
    app.frame();
    assert_eq!(*handled.borrow(), []);
    let left = app.ui.take_actions();
    let [filled, others @ ..] = &left[..] else {
        panic!("{left:?}")
    };
    assert!(matches!(&filled.kind, ActionKind::Run(call) if call.name() == "fullscreen"));
    let others: Vec<&ActionKind> = others.iter().map(|action| &action.kind).collect();
    let intents = [Intent::Accept, Intent::Cancel].map(ActionKind::Intent);
    assert_eq!(others, intents.iter().collect::<Vec<_>>());
}

/// Pages under one key, `live`, `add` or a slot, whatever comes between those that keep something.
#[test]
fn a_page_after_a_live_one_starts_anew_whatever_way_it_is_given() {
    for between in ["live", "add", "slot"] {
        for last_live in [false, true] {
            let mut app = App::empty();
            let page = app.ui.in_scope(|| Signal::new(0));
            app.ui.view(app.root, |children| {
                children.live("window", Element::container(), move |children| {
                    let content = Element::container();
                    let last = |children: &mut Children<'_>| {
                        let open = children.once("open", || false);
                        children.add("text", Element::label(open.to_string()), |_| {});
                    };
                    match (page.get(), between) {
                        (0, _) => {
                            children.live("content", content, |children| {
                                children.once("open", || 5);
                            });
                        }
                        (1, "live") => {
                            children.live("content", content, |_| {});
                        }
                        (1, "add") => {
                            children.add("content", content, |_| {});
                        }
                        (1, _) => {
                            children.add_slot("content", content);
                        }
                        _ if last_live => {
                            children.live("content", content, last);
                        }
                        _ => {
                            children.add("content", content, last);
                        }
                    }
                });
            });
            for shown in 0..3 {
                page.set(shown);
                app.frame();
            }
            assert_eq!(app.text("window/content/text"), "false");
        }
    }
}
