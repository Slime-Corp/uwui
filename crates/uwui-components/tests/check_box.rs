//! The check box: what it draws, against a picture kept as text; what it means; what turns it, and what it
//! tells the program; what a style sheet may set of it.

use uwui::Rect;
use uwui::action::{Action, ActionKind, FieldValue, Origin};
use uwui::color::Color;
use uwui::display::{DisplayList, Primitive};
use uwui::host::{Person, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui::signals::Signal;
use uwui::style::{Align, Dimension, FlexDirection};
use uwui::text::{Fonts, literal};
use uwui::theme::StyleSheet;
use uwui::tree::{Element, ElementAction, ElementId, LayoutDirection, Role, RootSettings, Ui};
use uwui_components::{KINDS, check_box};

const MAIN: TargetId = TargetId::MAIN;

/// An interface whose fonts are the tests', with a root at `scale` laid out in `direction`.
fn interface(scale: f32, direction: LayoutDirection) -> (Ui, ElementId) {
    let mut fonts = Fonts::new();
    for file in ["NotoSans.ttf", "NotoSansHebrew.ttf"] {
        let path = format!("{}/../uwui/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        let font = std::fs::read(path).expect("the tests' font");
        fonts.register(font).expect("a font");
    }
    let mut ui = Ui::new(fonts);
    ui.check_behaviours(true);
    ui.declare_kinds(KINDS).expect("declared once");
    let size = [(400.0 * scale) as u32, (300.0 * scale) as u32];
    ui.set_target_size(MAIN, TargetSize::new(size, scale).expect("a size"));
    let settings = RootSettings::on(MAIN).direction(direction);
    let root = ui.add_root("main", settings, |s| s.direction(FlexDirection::Column));
    (ui, root)
}

/// `element` in the tests' fonts, as wide as its content up to 90 logical pixels.
fn narrow(element: Element) -> Element {
    element.style(|s| {
        s.align_self(Some(Align::Start))
            .max_width(Dimension::Pixels(90.0))
            .fonts(vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()])
    })
}

/// Shows a check box, labelled `Shadows` and unchecked, in an interface of its own.
fn shown() -> (Ui, ElementId, ElementId) {
    let (mut ui, root) = interface(1.0, LayoutDirection::LeftToRight);
    let check = give(&mut ui, root, 0, check_box(literal("Shadows"), false));
    (ui, root, check)
}

/// Builds `root` for the time `revision`, with `element` alone, then draws a frame.
fn give(ui: &mut Ui, root: ElementId, revision: u64, element: Element) -> ElementId {
    let mut id = None;
    ui.build(root, revision, |children| {
        id = Some(children.add("check", narrow(element), |_| {}));
    });
    ui.frame(MAIN);
    id.expect("built")
}

/// What `list` draws, a line for each primitive.
fn picture(list: &DisplayList) -> Vec<String> {
    let color = |color: Color| format!("#{:02X?}", color.to_srgb8());
    list.items()
        .map(|item| {
            let drawn = match item.primitive {
                Primitive::Box(boxed) => format!(
                    "box {} radius {:.2} {}",
                    place(boxed.rect),
                    boxed.radii[0],
                    color(boxed.fill)
                ),
                Primitive::Text(text) => {
                    let drawn = text.layout.drawn_box();
                    let [x, y] = text.origin;
                    let rect = Rect::new(x + drawn.x, y + drawn.y, drawn.width, drawn.height);
                    format!(
                        "text {:?} of {:.2} on {} lines {} {}",
                        text.layout.text(),
                        text.layout.style().size,
                        text.layout.lines().count(),
                        place(rect),
                        color(text.color)
                    )
                }
                other => format!("{other:?}"),
            };
            match item.clip {
                Some(clip) => format!("{drawn} in {}", place(clip)),
                None => drawn,
            }
        })
        .collect()
}

fn place(rect: Rect) -> String {
    let Rect {
        x,
        y,
        width,
        height,
        ..
    } = rect;
    format!("{width:.2} by {height:.2} at {x:.2}, {y:.2}")
}

/// A sheet that gives every element a font of icons, whose tick is a cross.
const ICONS: &str = "icons { select; icons font=\"Noto Sans\" tick=\"x\"; }\n";

#[test]
fn a_check_box_draws_what_its_picture_keeps() {
    let mut drawn = String::new();
    for scale in [1.0, 1.5] {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            for (label, checked, icons) in [
                ("Shadows of the trees", false, false),
                ("Shadows of the trees", true, false),
                ("Shadows of the trees", true, true),
                ("צל של העצים", true, false),
                ("", false, false),
            ] {
                let (mut ui, root) = interface(scale, direction);
                let sheet = if icons { ICONS } else { "" };
                ui.set_style(&[StyleSheet::from_text("icons", sheet)], &[])
                    .expect("a sheet");
                let check = give(&mut ui, root, 0, check_box(literal(label), checked));
                let rect = place(ui.rect(check).expect("shown"));
                let turned = if checked { "checked" } else { "unchecked" };
                let with = if icons { ", with icons" } else { "" };
                drawn += &format!("{label:?} {turned}{with}, {direction:?} at {scale}: {rect}\n");
                for line in picture(&ui.frame(MAIN).0) {
                    drawn += &format!("  {line}\n");
                }
            }
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reference/check_box.txt");
    if std::env::var_os("SLIME_UPDATE_REFERENCE_IMAGES").is_some() {
        std::fs::write(path, &drawn).expect("the picture is written");
        return;
    }
    let kept = std::fs::read_to_string(path).expect("the picture is read");
    for (number, (line, want)) in drawn.lines().zip(kept.lines()).enumerate() {
        assert_eq!(line, want, "line {} of {path}", number + 1);
    }
    assert_eq!(drawn.lines().count(), kept.lines().count(), "{path}");
}

#[test]
fn a_sheet_sets_of_a_check_box_what_it_draws_and_nothing_else() {
    // What a check box draws, checked then not, once `rule` styles it.
    let drawn = |rule: &str| {
        [true, false].map(|checked| {
            let (mut ui, root) = interface(1.0, LayoutDirection::LeftToRight);
            let sheets = [ICONS, rule].map(|text| StyleSheet::from_text("sheet", text));
            ui.set_style(&sheets, &[]).expect("a sheet");
            give(&mut ui, root, 0, check_box(literal("Shadows"), checked));
            picture(&ui.frame(MAIN).0)
        })
    };
    let before = drawn("");
    for set in [
        "text color=\"#FF4040\"",
        "text { style size=20; }",
        "text { style weight=700; }",
        "text selection=\"#CC3355\"",
        "control size=28",
        "control radius=5",
        "control track=\"#66FF99\"",
        "control fill=\"#FF8800\"",
        "control mark=\"#00CCFF\"",
        "icons font=\"Noto Sans Hebrew\"",
        "icons tick=\"+\"",
        "icons down=\"+\"",
        "icons right=\"+\"",
        "icons left=\"+\"",
        "icons search=\"+\"",
        "icons clear=\"+\"",
        "icons minimize=\"+\"",
        "icons maximize=\"+\"",
        "icons restore=\"+\"",
        "icons close=\"+\"",
    ] {
        let changes = drawn(&format!("any {{ select; {set}; }}\n")) != before;
        let (mut ui, _) = interface(1.0, LayoutDirection::LeftToRight);
        let named = format!("named {{ select kind=CheckBox; {set}; }}\n");
        let taken = ui.set_style(&[StyleSheet::from_text("named", &named)], &[]);
        assert_eq!(taken.is_ok(), changes, "{set}: {taken:?}");
    }
}

/// Its box is cut where the element has no room for it, and nowhere else.
#[test]
fn a_check_box_smaller_than_its_box_draws_nothing_past_it() {
    let (mut ui, root) = interface(1.0, LayoutDirection::LeftToRight);
    let cuts = |ui: &mut Ui, revision, element| {
        let id = give(ui, root, revision, element);
        let (list, _) = ui.frame(MAIN);
        let boxes = list
            .items()
            .filter(|item| matches!(item.primitive, Primitive::Box(_)));
        let cuts: Vec<_> = boxes.map(|item| item.clip).collect();
        (cuts, ui.rect(id).expect("laid out"))
    };
    let (cut, _) = cuts(&mut ui, 0, check_box(literal("Shadows"), true));
    assert!(
        !cut.is_empty() && cut.iter().all(Option::is_none),
        "{cut:?}"
    );
    for (at, [width, height]) in [[6.0, 6.0], [60.0, 6.0], [6.0, 60.0]]
        .into_iter()
        .enumerate()
    {
        let small = check_box(literal("Shadows"), true).style(|s| {
            s.width(Dimension::Pixels(width))
                .height(Dimension::Pixels(height))
        });
        let (cut, rect) = cuts(&mut ui, 1 + at as u64, small);
        assert_eq!((rect.width, rect.height), (width, height));
        assert!(
            !cut.is_empty() && cut.iter().all(|clip| *clip == Some(rect)),
            "{cut:?}"
        );
    }
}

/// A press of a named key.
fn named(key: NamedKey) -> KeyEvent {
    KeyEvent::new(KeyCode::Unidentified, Key::Named(key), ButtonState::Pressed)
}

/// A press and a release of the primary button on `id`.
fn click(ui: &mut Ui, id: ElementId) {
    let rect = ui.rect(id).expect("shown");
    ui.pointer_moved(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
    ui.pointer_button(MouseButton::Left, ButtonState::Released);
}

/// The values that the program was told since it last read.
fn told(ui: &mut Ui) -> Vec<ActionKind> {
    ui.take_actions()
        .into_iter()
        .map(|action| action.kind)
        .filter(|kind| matches!(kind, ActionKind::Changed(_) | ActionKind::Committed(_)))
        .collect()
}

/// What tells the program that a check box was turned.
fn turned(checked: bool) -> [ActionKind; 2] {
    let value = FieldValue::Checked(checked);
    [
        ActionKind::Changed(value.clone()),
        ActionKind::Committed(value),
    ]
}

#[test]
fn a_check_box_toggles_by_the_pointer_the_keys_and_an_agent() {
    let (mut ui, _, check) = shown();
    // Its meaning: a check box, named by its label, which takes a press, the focus.
    let meaning = ui.meaning_of(check).expect("it means something");
    assert_eq!(meaning.role, Role::CheckBox);
    assert_eq!(meaning.name, "Shadows");
    assert_eq!(
        meaning.actions,
        [ElementAction::Press, ElementAction::Focus]
    );
    assert!(!meaning.state.checked);
    click(&mut ui, check);
    assert_eq!(told(&mut ui), turned(true));
    assert!(ui.state(check).expect("a check box").checked);
    assert_eq!(ui.focus(), Some(check));
    // The focus that a press gave leaves Space to the program: nothing is toggled.
    assert!(!ui.key(&named(NamedKey::Space)));
    assert!(told(&mut ui).is_empty());
    // Space while the keys gave it the focus, as Enter: toggled back.
    ui.set_focus(Some(check));
    ui.key(&named(NamedKey::Space));
    assert_eq!(told(&mut ui), turned(false));
    // An agent's press.
    let press = Action::new(Some(check), ActionKind::Press, Origin::Agent(1));
    ui.act(press);
    assert_eq!(told(&mut ui), turned(true));
    // A press let go away from it toggles nothing.
    ui.pointer_moved(5.0, 10.0);
    ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
    ui.pointer_moved(300.0, 200.0);
    ui.pointer_button(MouseButton::Left, ButtonState::Released);
    assert!(told(&mut ui).is_empty());
    // Nor one while it is disabled.
    let mut state = ui.state(check).expect("a check box");
    state.disabled = true;
    ui.set_state(check, state);
    click(&mut ui, check);
    assert!(told(&mut ui).is_empty());
}

#[test]
fn a_check_box_keeps_what_the_user_toggled_until_the_program_changes_it() {
    let (mut ui, root, check) = shown();
    click(&mut ui, check);
    told(&mut ui);
    // Built again with the program's state of before: the user's toggle stays.
    give(&mut ui, root, 1, check_box(literal("Shadows"), false));
    assert!(ui.state(check).expect("a check box").checked);
    // The program's state changes: it replaces the user's, and tells no action.
    give(&mut ui, root, 2, check_box(literal("Shadows"), true));
    give(&mut ui, root, 3, check_box(literal("Shadows"), false));
    assert!(!ui.state(check).expect("a check box").checked);
    assert!(told(&mut ui).is_empty());
}

#[test]
fn a_check_box_that_the_program_unchecks_by_its_state_shows_it_and_turns_from_there() {
    let (mut ui, _, check) = shown();
    let unchecked = picture(&ui.frame(MAIN).0);
    click(&mut ui, check);
    // The program refuses what the person did: given unchecked again, as it was, the box would stay checked.
    let state = ui.state(check).expect("a check box");
    ui.set_state(check, state.checked(false).hovered(false).pressed(false));
    assert_eq!(picture(&ui.frame(MAIN).0), unchecked);
    told(&mut ui);
    click(&mut ui, check);
    assert_eq!(told(&mut ui), turned(true));
}

#[test]
fn a_check_box_follows_the_signals_of_its_label_and_its_state() {
    let (mut ui, root) = interface(1.0, LayoutDirection::LeftToRight);
    let (label, on) = ui.in_scope(|| (Signal::new("one"), Signal::new(false)));
    let mut check = None;
    ui.view(root, |children| {
        let followed = check_box(move || literal(label.get()), move || on.get());
        check = Some(children.add("check", narrow(followed), |_| {}));
    });
    let check = check.expect("built");
    ui.frame(MAIN);
    label.set("two");
    on.set(true);
    let shown = picture(&ui.frame(MAIN).0);
    assert!(
        shown.iter().any(|line| line.contains("\"two\"")),
        "{shown:?}"
    );
    let meaning = ui.meaning_of(check).expect("it means something");
    assert_eq!(meaning.name, "two");
    assert!(meaning.state.checked);
}
