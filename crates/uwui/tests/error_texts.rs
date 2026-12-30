//! The whole text of the errors that whoever writes a program on uwui meets the most: where, what is
//! wrong, then what to write instead, which a person or an agent follows as it stands. A change of one
//! is a change made on purpose. And when one that the program runs on with is told, and goes.

use uwui::color::Color;
use uwui::declaration::{Actions, Declaration, Parameter};
use uwui::dock::{self, Reading};
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, NamedKey};
use uwui::shortcuts::Shortcuts;
use uwui::style::Dimension;
use uwui::text::Fonts;
use uwui::theme::{Fallback, Length, StyleSheet, Theme, Token, Tokens};
use uwui::time::{EventTime, Instant};
use uwui::tree::{Element, RootSettings, Ui};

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

#[test]
fn a_font_registered_after_a_frame_draws_what_lacked_it() {
    let mut ui = shown(Fonts::new(), "Geist", Element::label("a"));
    assert_eq!(problems(&ui).len(), 1);
    ui.fonts_mut()
        .register(include_bytes!("look/Geist.ttf"))
        .expect("a font that reads");
    assert!(ui.needs_frame(TargetId::MAIN), "to draw it");
    ui.frame(TargetId::MAIN);
    assert!(!ui.needs_frame(TargetId::MAIN));
    assert_eq!(problems(&ui), [""; 0]);
    let label = ui.element_by_path("main/element").expect("the label");
    let rect = ui.rect(label).expect("laid out");
    assert!(rect.width > 0.0 && rect.height > 0.0, "{rect:?}");
}

#[test]
fn fonts_given_in_place_of_the_others_draw_what_lacked_them() {
    let mut ui = shown(Fonts::new(), "Geist", Element::label("a"));
    *ui.fonts_mut() = geist();
    assert!(ui.needs_frame(TargetId::MAIN));
    ui.frame(TargetId::MAIN);
    assert_eq!(problems(&ui), [""; 0]);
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
    *ui.fonts_mut() = geist();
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
