//! The whole text of the errors that whoever writes a program on uwui meets the most: where, what is
//! wrong, then what to write instead, which a person or an agent follows as it stands. A change of one
//! is a change made on purpose. And when one that the program runs on with is told, and goes.

use std::cell::Cell;

use uwui::action::{Action, ActionKind, Origin};
use uwui::behaviour::{Behaviour, DrawCx, KindSpec, LaidCx, Lent, MeaningCx, MountCx};
use uwui::color::Color;
use uwui::declaration::{Actions, Call, Declaration, Parameter};
use uwui::display::Primitive;
use uwui::dock::{self, Dock, Layout, Node, Reading};
use uwui::host::{Event, Input, TargetId, TargetSize, WindowFrame};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, NamedKey};
use uwui::shortcuts::Shortcuts;
use uwui::signals::Signal;
use uwui::style::Dimension;
use uwui::text::{Fonts, literal};
use uwui::theme::{Fallback, Length, StyleSheet, Theme, Token, Tokens};
use uwui::time::{EventTime, Instant};
use uwui::tree::{Children, Element, Notification, NotificationKind, Role, RootSettings, Ui};

const THEME: &str = "color {\n    primary \"#4C8DFF\"\n}\nlength {\n    space 8\n}\n";

/// What refuses `sheet`, over a theme that is right.
fn of_a_sheet(sheet: &str) -> String {
    Ui::new(Fonts::new())
        .set_style(
            &[StyleSheet::from_text("app.style.kdl", sheet)],
            &[Theme::from_text("app.theme.kdl", THEME)],
        )
        .expect_err(sheet)
        .to_string()
}

/// What refuses `theme`.
fn of_a_theme(theme: &str) -> String {
    Ui::new(Fonts::new())
        .set_style(&[], &[Theme::from_text("app.theme.kdl", theme)])
        .expect_err(theme)
        .to_string()
}

/// What refuses `table`, in a program that declares the actions `save` and `quit`.
fn of_a_table(table: &str) -> String {
    let mut ui = Ui::new(Fonts::new());
    let declared = [
        Declaration::new("save", "Save", "file"),
        Declaration::new("quit", "Quit", "file"),
    ];
    ui.set_actions(Actions::new(declared).expect("a set of actions"));
    ui.set_shortcuts(&[Shortcuts::from_text("app.keys.kdl", table)])
        .expect_err(table)
        .to_string()
}

#[test]
fn a_style_sheet_s() {
    let cases = [
        (
            "add {\n    paint background=$primry\n}\n",
            "app.style.kdl:2:11: no theme gives `primry`, a color\n  \
             fix: write `$primary`, or give `primry` a value in a theme's block `color`",
        ),
        (
            "add {\n    paint background=$space\n}\n",
            "app.style.kdl:2:11: `$space` is a length, where a color goes\n  \
             fix: name a color of the themes, or write one",
        ),
        (
            "add {\n    paint background=blue\n}\n",
            "app.style.kdl:2:11: `blue` is not a color\n  \
             fix: write `\"#rrggbb\"`, the name of a color of the themes, `$name`, or a function, \
             `\"mix($a, $b, 20%)\"`",
        ),
        (
            "add {\n    select kind=Buton\n}\n",
            "app.style.kdl:2:12: `Buton` is not one of the names that go here\n  \
             fix: write `Button`; what goes here is one of ",
        ),
        (
            "add {\n    layout padding=4\n}\n",
            "app.style.kdl:2:12: `padding` is a child node, not a property\n  \
             fix: write `padding …` in the block, between `{` and `}`",
        ),
        (
            "add {\n    transition duration=120\n}\n",
            "app.style.kdl:2:16: the duration `120` without its unit\n  \
             fix: write `(ms)` before it for milliseconds, or `(s)` for seconds",
        ),
        (
            "add {\n    select kind=Label\n    control fill=\"#FFFFFF\"\n}\n",
            "app.style.kdl:3:13: a `Label` never reads `control.fill`, which its rule sets\n  \
             fix: leave it out, or select a kind that reads it",
        ),
        (
            "add {\n    select kind=Button {\n        states Hovered\n    }\n    layout {\n        size 20 20\n    }\n}\n",
            "app.style.kdl:6:9: a rule for the state `Hovered` sets `layout.size`, which lays the element out: \
             one that shrinks under the pointer would leave it and come back without end\n  \
             fix: set it in a rule that names neither `Hovered` nor `Pressed`",
        ),
        (
            "add {\n    layout wrap=true\n}\n",
            "app.style.kdl:2:17: the keyword `true` without its `#`\n  \
             fix: write `#true`, or `\"true\"` for a text",
        ),
        (
            "add {\n    paint opacity=1\n",
            "app.style.kdl:3:1: the block opened at line 1, column 5 is not closed\n  \
             fix: write `}` where it ends",
        ),
    ];
    for (sheet, text) in cases {
        let told = of_a_sheet(sheet);
        // A list of every kind changes with each new one: its beginning is held.
        let held = told.get(..text.len()).unwrap_or(&told);
        assert_eq!(held, text, "{sheet}\n{told}");
        assert!(text.ends_with(' ') || told == text, "{sheet}\n{told}");
    }
}

#[test]
fn a_theme_s() {
    let cases = [
        (
            "colour {\n}\n",
            "app.theme.kdl:1:1: `colour` is no group of a theme\n  \
             fix: write `color`; what goes here is one of `color`, `length`, `duration`, `number`, \
             `text`",
        ),
        (
            "color {\n    primary \"#4C8DF\"\n}\n",
            "app.theme.kdl:2:13: `primary`: `#4C8DF` is not a color\n  \
             fix: write six hexadecimal digits after the `#`, `#rrggbb`, or eight, `#rrggbbaa`",
        ),
        (
            "color {\n    hover \"lighten($primary)\"\n}\n",
            "app.theme.kdl:2:11: `hover`: `lighten` takes a color and a share of lightness\n  \
             fix: write `lighten($a, 0.08)`",
        ),
    ];
    for (theme, text) in cases {
        assert_eq!(of_a_theme(theme), text, "{theme}");
    }
}

#[test]
fn a_table_of_shortcuts_s() {
    let cases = [
        (
            "scope global {\n    Primary+S saev\n}\n",
            "app.keys.kdl:2:5: the chord `Primary+S` gives nothing: the program declares no action \
             `saev`\n  \
             fix: write `save`, or declare `saev` with `Ui::set_actions`",
        ),
        (
            "scope global {\n    Control+S save\n}\n",
            "app.keys.kdl:2:5: `Control` is not a modifier\n  \
             fix: write `Ctrl`; what goes here is one of `Primary`, `Ctrl`, `Alt`, `Shift`, `Super`",
        ),
        (
            "Primary+S save\n",
            "app.keys.kdl:1:1: `Primary+S` is not a scope, which is all that a table holds\n  \
             fix: write the chords in the block of a scope, \
             `scope global { Primary+Z edit.undo; }`",
        ),
        (
            "scope global {\n    Meta save\n}\n",
            "app.keys.kdl:2:5: `Meta` ends with a modifier, `Meta`, which is held with a key\n  \
             fix: write one of `Primary`, `Ctrl`, `Alt`, `Shift`, `Super`; a key goes after it, \
             `Ctrl+Z`",
        ),
        (
            "scope global {\n    \"Primary+;\" save now\n}\n",
            "app.keys.kdl:2:22: the chord `Primary+;` names one command, and \"now\" is written after \
             it\n  \
             fix: write `\"Primary+;\" save`",
        ),
        (
            "scope \"a list\" 2 {\n    Primary+S save\n}\n",
            "app.keys.kdl:1:16: a scope takes its name alone, not `2`\n  \
             fix: write `scope \"a list\"`",
        ),
    ];
    for (table, text) in cases {
        assert_eq!(of_a_table(table), text, "{table}");
    }
}

#[test]
fn a_layout_s() {
    let told = dock::read(
        "app.layout.kdl",
        "version 1\nTabs {\n    panels files\n}\n",
        Reading::Strict,
    )
    .expect_err("a stack without its panel shown")
    .to_string();
    assert_eq!(
        told,
        "app.layout.kdl:2:1: `Tabs` lacks `chosen`, the place of the panel shown\n  \
         fix: write `chosen=0` after its name"
    );
}

/// What is wrong in `ui`, that it runs on with, as its log tells it.
fn problems(ui: &Ui) -> Vec<String> {
    ui.problems().map(ToString::to_string).collect()
}

/// An interface that shows `element` in a window, its font named by a sheet as `family`.
fn shown(fonts: Fonts, family: &str, element: Element) -> Ui {
    let mut ui = Ui::new(fonts);
    // As the fix of a text without a font writes it.
    let sheet = format!("everything {{ select; text {{ style {{ fonts {family}; }}; }}; }}");
    ui.set_style(&[StyleSheet::from_text("app.style.kdl", &sheet)], &[])
        .expect("a sheet that reads");
    let size = TargetSize::new([400, 300], 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    ui.build(root, 0, |children| {
        children.add("element", element, |_| {});
    });
    ui.frame(TargetId::MAIN);
    ui
}

fn press_f5(ui: &mut Ui) {
    let pressed = KeyEvent::new(
        KeyCode::Unidentified,
        Key::Named(NamedKey::F5),
        ButtonState::Pressed,
    );
    let now = EventTime::simulated(Instant::ZERO);
    let _ = ui.event(Event::new(TargetId::MAIN, now, Input::Key(&pressed)));
    ui.frame(TargetId::MAIN);
}

fn geist() -> Fonts {
    let mut fonts = Fonts::new();
    fonts
        .register(include_bytes!("look/Geist.ttf"))
        .expect("a font that reads");
    fonts
}

const ROW_GAP: Token<Length> = Token::new("row_gap", Fallback::Value(7.0));

#[test]
fn a_token_s_that_the_program_runs_on_with() {
    let place = (file!(), line!() + 1, 37);
    let label = Element::label("a").style(|s| s.padding(ROW_GAP));
    let (file, line, column) = place;
    assert_eq!(
        problems(&shown(geist(), "Geist", label)),
        [format!(
            "{file}:{line}:{column}: no list declares the token `row_gap`, a length: its fallback is \
             taken\n  \
             fix: add it to the list of tokens that the program gives to `Ui::declare_tokens`"
        )]
    );

    let mut ui = Ui::new(geist());
    ui.declare_tokens(&Tokens::new(&[&ROW_GAP]))
        .expect("a name of its own");
    ui.set_style(&[], &[Theme::from_text("app.theme.kdl", THEME)])
        .expect("a theme that reads");
    let told = problems(&ui);
    let of_the_gap = told.iter().find(|told| told.contains("row_gap"));
    assert_eq!(
        of_the_gap.map(String::as_str),
        Some(
            "app.theme.kdl:4:1: no theme gives the token `row_gap`, a length: its fallback is taken\n  \
             fix: give `row_gap` a value in the block `length`"
        ),
        "{told:#?}"
    );
}

#[test]
fn a_text_s_that_no_font_draws() {
    assert_eq!(
        problems(&shown(Fonts::new(), "Geist", Element::label("a"))),
        [
            "the text of a `Label` shows nothing: there is no font of `Geist`\n  \
             fix: register a font with `Fonts::register`, and name its family in a rule of a style \
             sheet, `everything { select; text { style { fonts Family; }; }; }`"
        ]
    );
    assert_eq!(
        problems(&shown(geist(), "Giest", Element::label("a"))),
        [
            "the text of a `Label` shows nothing: there is no font of `Giest`\n  \
             fix: name the family of a font registered: write `Geist`"
        ]
    );
    let mut mono = Fonts::new();
    mono.register(include_bytes!("look/GeistMono.ttf"))
        .expect("a font that reads");
    assert_eq!(
        problems(&shown(mono, "Geist", Element::label("a"))),
        [
            "the text of a `Label` shows nothing: there is no font of `Geist`\n  \
             fix: name the family of a font registered: write `\"Geist Mono\"`"
        ]
    );
}

/// A size that is not a number, written in code: the text is drawn in the size that every text has first, and the
/// interface rests, a long text too, whose paragraphs wait to be seen.
#[test]
fn a_number_of_a_text_that_is_not_finite() {
    // Of paragraphs of one to nine lines, whose heights no estimate finds.
    let long: String = (0..1000)
        .map(|index| "illicit ".repeat(index * 7 % 90) + "\n")
        .collect();
    for text in ["a", long.as_str()] {
        let (file, line, column) = (file!(), line!() + 1, 42);
        let label = Element::label(text).style(|s| s.font_size(f32::NAN));
        let ui = shown(geist(), "Geist", label);
        assert_eq!(
            problems(&ui),
            [format!(
                "{file}:{line}:{column}: the size of a text is NaN: 14 takes its place\n  \
                 fix: give `font_size` a finite number"
            )]
        );
        assert!(!ui.needs_frame(TargetId::MAIN));
        let label = ui.element_by_path("main/element").expect("the label");
        assert!(ui.rect(label).is_some_and(|rect| rect.height > 10.0));
    }
}

#[test]
fn a_font_registered_after_a_frame_draws_what_lacked_it() {
    for text in ["a".to_owned(), "a letter\n".repeat(1_000)] {
        let mut ui = shown(Fonts::new(), "Geist", Element::label(text.as_str()));
        assert_eq!(problems(&ui).len(), 1);
        ui.fonts_mut()
            .register(include_bytes!("look/Geist.ttf"))
            .expect("a font that reads");
        assert!(ui.needs_frame(TargetId::MAIN), "to draw it");
        let (list, _) = ui.frame(TargetId::MAIN);
        assert!(!ui.needs_frame(TargetId::MAIN));
        assert_eq!(problems(&ui), [""; 0]);
        let label = ui.element_by_path("main/element").expect("the label");
        let rect = ui.rect(label).expect("laid out");
        assert!(rect.width > 0.0 && rect.height > 0.0, "{rect:?}");
        let drawn = list.items().any(|item| match item.primitive {
            Primitive::Text(text) => text.layout.runs().next().is_some(),
            _ => false,
        });
        assert!(drawn, "no glyph of {} letters", text.len());
    }
}

#[test]
fn a_reader_is_told_of_a_field_whose_font_came() {
    let field = Element::text_field("Milk").style(|s| {
        s.width(Dimension::Pixels(200.0))
            .height(Dimension::Pixels(30.0))
    });
    let mut ui = shown(Fonts::new(), "Geist", field);
    let reader = ui
        .add_meaning_reader(TargetId::MAIN)
        .expect("room for a reader");
    ui.take_meaning_changes(reader, false).expect("its own");
    ui.fonts_mut()
        .register(include_bytes!("look/Geist.ttf"))
        .expect("a font that reads");
    ui.frame(TargetId::MAIN);
    let told = ui.take_meaning_changes(reader, false).expect("its own");
    assert!(
        told.nodes.iter().any(|node| node.text.is_some()),
        "{told:?}"
    );
}

#[test]
fn a_button_without_a_text_lacks_no_font_until_it_has_one() {
    let mut ui = shown(Fonts::new(), "Geist", Element::button(""));
    assert_eq!(problems(&ui), [""; 0]);
    let root = ui.element_by_path("main").expect("the root");
    ui.build(root, 1, |children| {
        children.add("element", Element::button("Add"), |_| {});
    });
    ui.frame(TargetId::MAIN);
    let told = problems(&ui);
    assert!(
        told.len() == 1 && told[0].starts_with("the text of a `Button` shows nothing"),
        "{told:#?}"
    );
}

#[test]
fn a_token_s_that_another_theme_lacks_is_told_there() {
    let mut ui = Ui::new(geist());
    ui.declare_tokens(&Tokens::new(&[&ROW_GAP]))
        .expect("a name of its own");
    for (name, text) in [
        ("first.theme.kdl", "length {\n    space 8\n}\n".to_owned()),
        ("second.theme.kdl", format!("\n\n{THEME}")),
    ] {
        ui.set_style(&[], &[Theme::from_text(name, &text)])
            .expect("a theme that reads");
        let told = problems(&ui);
        let gap = told.iter().find(|told| told.contains("row_gap"));
        assert!(gap.is_some_and(|gap| gap.starts_with(name)), "{told:#?}");
    }
}

#[test]
fn a_shortcut_s_whose_action_is_gone() {
    let mut ui = shown(geist(), "Geist", Element::label("a"));
    let save = [Declaration::new("save", "Save", "file")];
    ui.set_actions(Actions::new(save).expect("a set of actions"));
    let table = "scope global {\n    F5 save\n}\n";
    ui.set_shortcuts(&[Shortcuts::from_text("app.keys.kdl", table)])
        .expect("a table that reads");
    let quit = [Declaration::new("store", "Store", "file")];
    ui.set_actions(Actions::new(quit).expect("a set of actions"));
    press_f5(&mut ui);
    assert_eq!(
        problems(&ui),
        [
            "a shortcut runs `save`, an action that the program does not declare\n  \
             fix: declare `save` with `Ui::set_actions`"
        ]
    );
    // Another table mends it too.
    let table = "scope global {\n    F5 store\n}\n";
    ui.set_shortcuts(&[Shortcuts::from_text("app.keys.kdl", table)])
        .expect("a table that reads");
    press_f5(&mut ui);
    assert_eq!(problems(&ui), [""; 0]);
}

#[test]
fn a_shortcut_s_whose_action_takes_parameters_now() {
    let mut ui = shown(geist(), "Geist", Element::label("a"));
    let save = Declaration::new("save", "Save", "file");
    ui.set_actions(Actions::new([save.clone()]).expect("a set of actions"));
    let table = "scope global {\n    F5 save\n}\n";
    ui.set_shortcuts(&[Shortcuts::from_text("app.keys.kdl", table)])
        .expect("a table that reads");
    let to = save.clone().takes(Parameter::path("to", "Where"));
    ui.set_actions(Actions::new([to]).expect("a set of actions"));
    press_f5(&mut ui);
    assert_eq!(
        problems(&ui),
        ["a shortcut runs `save`, which takes parameters now\n  \
             fix: name an action without parameters: a chord gives none"]
    );
    // Declared again as it was, it runs, and nothing is wrong any more.
    ui.set_actions(Actions::new([save]).expect("a set of actions"));
    press_f5(&mut ui);
    assert_eq!(problems(&ui), [""; 0]);
}

/// Only a debug build looks for it.
#[cfg(debug_assertions)]
#[test]
fn a_hover_s_that_never_comes() {
    let red = Color::linear(1.0, 0.0, 0.0);
    let line = line!() + 1;
    let label = Element::label("a").style(|s| s.hover(|s| s.background(red)));
    assert_eq!(
        problems(&shown(geist(), "Geist", label)),
        [format!(
            "{}:{line}:37: a style for the state `Hovered` of a `Label`, which the pointer never \
             reaches\n  \
             fix: write it on an element that takes the pointer, as a button, or choose the style as \
             the element is built",
            file!()
        )]
    );
}

fn saves() -> Actions {
    Actions::new([Declaration::new("save", "Save", "file")]).expect("a set of actions")
}

fn save() -> Call {
    saves().bare_call("save").expect("declared")
}

/// What the interface tells of `view`, run once, its place left to the caller but for its line.
fn of_a_view(view: impl FnOnce(&mut Children<'_>)) -> Vec<(u32, String)> {
    let mut ui = Ui::new(Fonts::new());
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    ui.set_actions(saves());
    ui.view(root, view);
    ui.settle();
    ui.problems()
        .map(|problem| {
            let place = problem.place.as_ref().expect("in the code");
            assert_eq!(place.file, file!());
            (
                place.line,
                format!("{}\n  fix: {}", problem.message, problem.fix),
            )
        })
        .collect()
}

#[test]
fn a_signal_read_where_nothing_runs_again_s() {
    let (mut line, mut made) = (0, String::new());
    let told = of_a_view(|children| {
        let count = Signal::new(0);
        made = format!("{count:?}").replace("Signal made at ", "");
        line = line!() + 1;
        let text = count.get().to_string();
        children.add("count", Element::label(text), |_| {});
    });
    let text = format!(
        "the signal made at {made} is read by a builder that does not run again as it changes\n  \
         fix: give a closure where the value goes, `move || signal.get()`; add children that depend on \
         it by `Children::live`; or read it within `signals::untracked`, for its value as it is \
         now"
    );
    assert_eq!(told, [(line, text)]);
}

#[test]
fn a_value_that_a_later_builder_captured_s() {
    let mut line = 0;
    let told = of_a_view(|children| {
        let count = Signal::new(0);
        count.set(1);
        line = line!() + 4;
        let outer = move |children: &mut Children<'_>| {
            let shown = count.get();
            count.set(2);
            children.live("inner", Element::container(), move |children| {
                children.add("count", Element::label(shown.to_string()), |_| {});
            });
        };
        children.live("outer", Element::container(), outer);
    });
    let text = "the builder of `inner` captured a value that changed: the first builder given stays, \
                and this one would build `count` otherwise\n  \
                fix: read the value from a signal within the builder, or put the value in the child's \
                key";
    let expected = [(line, text.to_owned())];
    assert_eq!(told, &expected[..usize::from(cfg!(debug_assertions))]);
}

#[test]
fn a_press_that_never_comes_s() {
    let mut line = 0;
    let told = of_a_view(|children| {
        line = line!() + 1;
        let row = Element::label("Open").on_press(|_| {});
        children.add("row", row, |_| {});
        let button = Element::button("Save").runs(save()).on_press(|_| {});
        children.add("save", button, |_| {});
        children.add("right", Element::button("Close").on_press(|_| {}), |_| {});
    });
    let texts = [
        "a `Label` gives no press: this closure never runs\n  \
         fix: take what it gives by `on_action`, or make it an `Element::button`",
        "a press here runs the action that `runs` names, never this closure\n  \
         fix: keep one of the two: `runs` for an action that agents, shortcuts and the palette run too",
    ];
    assert_eq!(
        told,
        [(line, texts[0].to_owned()), (line + 2, texts[1].to_owned())]
    );
}

#[test]
fn what_a_view_asks_of_a_list_or_of_tabs_s() {
    let mut line = 0;
    let told = of_a_view(|children| {
        children.add("list", Element::list(9, 20.0), |children| {
            line = line!() + 1;
            children.rows();
        });
        let bar = children.add("bar", Element::tab_bar(0), |_| {});
        children.chosen(bar);
    });
    let text = |asked: &str| {
        format!(
            "a view, which runs once, asks {asked}: it never shows another\n  \
             fix: ask it in the builder of a `Children::live`, which runs again as it changes"
        )
    };
    let expected = [
        (line, text("which rows a list shows")),
        (line + 3, text("which tab is chosen")),
    ];
    assert_eq!(told, expected);
}

/// What the classes of `element` tell, beside a rule of the class `panel` and one of what lies in a `side`.
fn of_classes(element: Element) -> (Ui, Vec<String>) {
    of_classes_in(Ui::new(geist()), element)
}

/// The same, in `ui`.
fn of_classes_in(mut ui: Ui, element: Element) -> (Ui, Vec<String>) {
    let sheet = "everything { select; text { style { fonts Geist; }; }; }
        panel { select { classes panel; }; }
        in_side { select { inside class=side; }; }";
    ui.set_style(&[StyleSheet::from_text("app.style.kdl", sheet)], &[])
        .expect("a sheet that reads");
    let size = TargetSize::new([400, 300], 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    ui.build(root, 0, |children| {
        children.add("element", element, |_| {});
    });
    ui.frame(TargetId::MAIN);
    let told = problems(&ui);
    (ui, told)
}

#[test]
fn a_class_s_that_nothing_names() {
    if !cfg!(debug_assertions) {
        // Only a debug build tells it.
        return;
    }
    let named = Element::container().class("panel").class("side");
    assert_eq!(of_classes(named).1, [""; 0]);
    assert_eq!(of_classes(Element::container().class("$mine")).1, [""; 0]);

    let (file, line) = (file!(), line!() + 1);
    let element = Element::container().class("panle");
    let (mut ui, told) = of_classes(element);
    assert_eq!(
        told,
        [format!(
            "{file}:{line}:40: nothing names the class `panle`: no rule of a style sheet, no scope of the \
             shortcuts\n  \
             fix: write `panel`, or select it in a rule, `select {{ classes panle; }}`, or leave it out; one \
             that the program alone reads starts with a `$`"
        )]
    );
    // A scope of the shortcuts names it, until another table does not.
    let save = [Declaration::new("save", "Save", "file")];
    ui.set_actions(Actions::new(save).expect("a set of actions"));
    let table = "scope panle {\n    F5 save\n}\n";
    ui.set_shortcuts(&[Shortcuts::from_text("app.keys.kdl", table)])
        .expect("a table that reads");
    assert_eq!(problems(&ui), [""; 0]);
    ui.set_shortcuts(&[]).expect("no table");
    assert_eq!(problems(&ui), told);
    // And another sheet.
    let sheet = "panle {\n    select { classes panle; }\n}\n";
    ui.set_style(&[StyleSheet::from_text("app.style.kdl", sheet)], &[])
        .expect("a sheet that reads");
    ui.frame(TargetId::MAIN);
    assert_eq!(problems(&ui), [""; 0]);
}

#[test]
fn a_class_s_that_a_signal_gives() {
    if !cfg!(debug_assertions) {
        return;
    }
    let ui = Ui::new(geist());
    let chosen = ui.in_scope(|| Signal::new(false));
    let line = line!() + 1;
    let element = Element::container().class_if("chosn", move || chosen.get());
    let (mut ui, told) = of_classes_in(ui, element);
    assert_eq!(told, [""; 0]);
    chosen.set(true);
    ui.frame(TargetId::MAIN);
    let told = problems(&ui);
    assert!(
        told.len() == 1 && told[0].starts_with(&format!("{}:{line}:", file!())),
        "{told:#?}"
    );
}

#[test]
fn no_class_of_what_uwui_shows_itself_is_told() {
    let (mut ui, _) = of_classes(Element::button("Save").tooltip("Writes the file"));
    ui.notify(Notification::new(NotificationKind::Warning, "Saved"));
    ui.set_window_frame(TargetId::MAIN, Some(WindowFrame::new("App")));
    ui.open_shortcut_sheet("Shortcuts");
    ui.frame(TargetId::MAIN);
    ui.open_palette("Search");
    ui.frame(TargetId::MAIN);
    assert_eq!(problems(&ui), [""; 0]);
}

#[test]
fn no_class_of_a_dock_s_nor_of_a_picker_s_is_told() {
    let well = Element::color_well(Color::WHITE).style(|s| {
        s.width(Dimension::Pixels(40.0))
            .height(Dimension::Pixels(20.0))
    });
    let (mut ui, _) = of_classes(well);
    // The bar of a window that is not the active one.
    let mut frame = WindowFrame::new("App");
    frame.active = false;
    ui.set_window_frame(TargetId::MAIN, Some(frame));
    let docked = ui.add_root("docked", RootSettings::on(TargetId::MAIN), |s| s);
    let nodes = [Node::tabs(&["history", "console"]), Node::tabs(&["files"])];
    let split = Node::split(true, nodes.map(|node| (1.0, node)).into());
    let mut dock = Dock::new(Layout::new(split));
    dock.build(&mut ui, docked, &|panel| panel.to_uppercase());
    ui.frame(TargetId::MAIN);
    let well = ui.element_by_path("main/element").expect("built");
    ui.act(Action::new(Some(well), ActionKind::Press, Origin::Person));
    ui.frame(TargetId::MAIN);
    assert!(ui.state(well).expect("there").expanded, "its picker shows");
    assert_eq!(problems(&ui), [""; 0]);
}

/// A widget whose state is the title that it was first given, which it means.
#[derive(Clone, Debug, PartialEq)]
struct Titled<const KEEPS: bool> {
    title: String,
}

static TITLED: KindSpec = KindSpec::new("tried.titled");

impl<const KEEPS: bool> Behaviour for Titled<KEEPS> {
    type State = String;
    const KIND: &'static KindSpec = &TITLED;

    fn mount(&self, _: &mut MountCx<'_>) -> String {
        self.title.clone()
    }

    fn draw(&self, _: &String, _: &mut DrawCx<'_>) {}

    fn meaning(&self, first: &String, cx: &mut MeaningCx<'_>) {
        let shown = if KEEPS { first } else { &self.title };
        cx.role(Role::Label);
        cx.name(&literal(shown.clone()));
    }
}

thread_local! {
    /// How many states of [`Numbered`] were made, and how many of the signals that it makes there are.
    static NUMBERS: Cell<[i32; 2]> = const { Cell::new([0; 2]) };
}

/// What a signal holds, counted while it is there.
struct Counted;

impl Counted {
    fn new() -> Self {
        NUMBERS.set([NUMBERS.get()[0], NUMBERS.get()[1] + 1]);
        Self
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        NUMBERS.set([NUMBERS.get()[0], NUMBERS.get()[1] - 1]);
    }
}

/// A widget whose state is a number of its own, which it means beside the title given. It makes a signal at each
/// box that it is told.
#[derive(Clone, Debug, PartialEq)]
struct Numbered(String);

static NUMBERED: KindSpec = KindSpec::new("tried.numbered");

impl Behaviour for Numbered {
    type State = i32;
    const KIND: &'static KindSpec = &NUMBERED;

    fn mount(&self, _: &mut MountCx<'_>) -> i32 {
        let [made, live] = NUMBERS.get();
        NUMBERS.set([made + 1, live]);
        made
    }

    fn laid_out(&self, _: &mut Lent<'_, i32>, _: &mut LaidCx<'_>) {
        let _ = Signal::new(Counted::new());
    }

    fn draw(&self, _: &i32, _: &mut DrawCx<'_>) {}

    fn meaning(&self, number: &i32, cx: &mut MeaningCx<'_>) {
        cx.role(Role::Label);
        cx.name(&literal(format!("{} {number}", self.0)));
    }
}

#[test]
fn a_widget_that_numbers_its_states_is_not_told_and_keeps_nothing_of_the_check() {
    let live = [false, true].map(|check| {
        let mut ui = Ui::new(geist());
        ui.check_behaviours(check);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        for revision in 0..5 {
            ui.build(root, revision, |children| {
                let widget = Element::behaviour(Numbered(revision.to_string()), |values| values);
                children.add("numbered", widget, |_| {});
            });
            ui.frame(TargetId::MAIN);
        }
        assert_eq!(problems(&ui), [""; 0]);
        // What the last check left goes.
        ui.settle();
        NUMBERS.get()[1]
    });
    assert!(live[0] > 0 && live[0] == live[1], "{live:?}");
    assert!(NUMBERS.get()[0] > 6, "the check made some of its own");
}

/// What a widget tells as it is given one title, then another.
fn given_titles<const KEEPS: bool>(titles: [&str; 2]) -> Vec<String> {
    let mut ui = Ui::new(geist());
    ui.check_behaviours(true);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    for (revision, title) in titles.into_iter().enumerate() {
        ui.build(root, revision as u64, |children| {
            let title = title.to_owned();
            let titled = Element::behaviour(Titled::<KEEPS> { title }, |values| values);
            children.add("titled", titled, |_| {});
        });
        ui.frame(TargetId::MAIN);
    }
    problems(&ui)
}

#[test]
fn a_widget_s_that_ignores_each_new_description() {
    assert_eq!(given_titles::<false>(["Red", "Blue"]), [""; 0]);
    assert_eq!(given_titles::<true>(["Red", "Red"]), [""; 0]);
    let told = given_titles::<true>(["Red", "Blue"]);
    let [told] = &told[..] else {
        panic!("one: {told:#?}");
    };
    assert!(told.starts_with(file!()), "{told}");
    let text = "a `tried.titled` shows what its first description gave: its state is made of that one, and \
                nothing takes the next\n  \
                fix: write `given`, which puts in the state what the description changes, or read it from \
                `self` as it is drawn; write `given` empty where the first alone counts";
    assert!(told.ends_with(text), "{told}");
}
