//! Signals: what follows a value runs again as it changes, and nothing else; what makes a signal takes it
//! along as it goes; and what compiles and would stay silent is told.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::input::{ButtonState, Key as Pressed, KeyCode, KeyEvent};
use uwui::signals::{Memo, Signal, SignalList, effect};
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
