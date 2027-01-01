//! What draws a widget replaced from another crate than its own: a check box, a fader and a chooser drawn by a
//! look's pieces, with no line of theirs changed.

mod look;
mod widgets;

use uwui::Rect;
use uwui::action::{ActionKind, FieldValue};
use uwui::color::Color;
use uwui::display::{BoxPrimitive, Primitive};
use uwui::host::{Person as _, TargetId, TargetSize};
use uwui::input::{ButtonState, MouseButton};
use uwui::preferences::{ColorScheme, Contrast, Preferences};
use uwui::signals::Signal;
use uwui::style::{Align, Dimension, FlexDirection, Sides};
use uwui::text::literal;
use uwui::theme::{Look, StyleSheet};
use uwui::tree::{Children, Element, ElementId, LayoutDirection, RootSettings, Ui};
use uwui_components::check_box;
use uwui_testing::{Kit, Way};

const MAIN: TargetId = TargetId::MAIN;

/// An interface in `look`, that holds what `view` gives, drawn.
fn shown(look: Look, direction: LayoutDirection, view: impl FnOnce(&mut Children<'_>)) -> Ui {
    let mut ui = Ui::in_look(look).expect("a look that reads");
    ui.check_behaviours(true);
    ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
    let settings = RootSettings::on(MAIN).direction(direction);
    let root = ui.add_root("main", settings, |s| {
        s.direction(FlexDirection::Column).padding(Sides::all(20.0))
    });
    ui.view(root, view);
    settle(&mut ui);
    let problems: Vec<_> = ui.problems().collect();
    assert!(problems.is_empty(), "{problems:?}");
    ui
}

fn settle(ui: &mut Ui) {
    for _ in 0..8 {
        if !ui.needs_frame(MAIN) {
            return;
        }
        ui.frame(MAIN);
    }
    panic!("it never rests");
}

/// As it is, at the start of its line.
fn alone(element: Element) -> Element {
    element.style(|s| s.align_self(Some(Align::Start)))
}

fn boxes(ui: &mut Ui) -> Vec<BoxPrimitive> {
    settle(ui);
    let (list, _) = ui.frame(MAIN);
    let boxes = list.items().filter_map(|item| match item.primitive {
        Primitive::Box(drawn) => Some(*drawn),
        _ => None,
    });
    boxes.collect()
}

/// The box of the element of `path` below the root.
fn place(ui: &Ui, path: &str) -> Rect {
    ui.rect(at(ui, path)).expect("shown")
}

fn at(ui: &Ui, path: &str) -> ElementId {
    let path = format!("main/{path}");
    ui.element_by_path(&path)
        .unwrap_or_else(|| panic!("no `{path}`"))
}

/// `rect` as it is drawn, its edges on whole pixels.
fn snapped(rect: Rect) -> Rect {
    let (x, y) = (rect.x.round(), rect.y.round());
    let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
    Rect::new(x, y, right.round() - x, bottom.round() - y)
}

fn press(ui: &mut Ui, path: &str) {
    let rect = place(ui, path);
    ui.pointer_moved(rect.x + rect.width / 2.0, rect.y + 2.0);
    ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
    ui.pointer_button(MouseButton::Left, ButtonState::Released);
    ui.take_actions();
}

fn color(text: &str) -> Color {
    let byte = |at| u8::from_str_radix(&text[at..at + 2], 16).expect("a color");
    Color::srgb8(byte(1), byte(3), byte(5))
}

const LTR: LayoutDirection = LayoutDirection::LeftToRight;
const RTL: LayoutDirection = LayoutDirection::RightToLeft;

#[test]
fn a_fader_is_drawn_by_the_pieces_of_a_look() {
    let fader = |children: &mut Children<'_>| {
        children.add("fader", alone(widgets::fader(0.5)), |_| {});
    };
    // By its own crate: its rail, its filled part, its knob.
    let plain = boxes(&mut shown(Look::new().kinds(widgets::KINDS), LTR, fader));
    assert_eq!(plain.len(), 3);
    let mut ui = shown(look::look(), LTR, fader);
    let drawn = boxes(&mut ui);
    // The rail and the knob where the widget says, the dot of the look on it, no filled part, and the halo, which
    // no rule paints yet.
    assert_eq!(drawn.len(), 3, "{drawn:?}");
    assert_eq!(
        (drawn[0].rect, drawn[1].rect),
        (plain[0].rect, plain[2].rect)
    );
    let knob = drawn[1].rect;
    let dot = Rect::new(knob.x + 4.0, knob.y + 3.0, 4.0, 6.0);
    assert_eq!((drawn[2].rect, drawn[2].fill), (dot, color("#ff0000")));
    // Held, the halo lies under the knob and past it: a state of the widget's own, and no code of the look's.
    ui.pointer_moved(knob.x + 6.0, knob.y + 6.0);
    ui.pointer_button(MouseButton::Left, ButtonState::Pressed);
    let held = boxes(&mut ui);
    assert_eq!(held.len(), 4, "{held:?}");
    let halo = Rect::new(knob.x - 6.0, knob.y - 6.0, 24.0, 24.0);
    assert_eq!((held[1].rect, held[1].radii), (halo, [12.0; 4]));
    // It follows the knob, which the person drags.
    ui.pointer_moved(knob.x + 36.0, knob.y);
    let dragged = boxes(&mut ui);
    assert_eq!(dragged[1].rect.x, held[1].rect.x + 30.0);
    assert_eq!(dragged[2].rect.x, knob.x + 30.0);
    ui.pointer_button(MouseButton::Left, ButtonState::Released);
    assert_eq!(boxes(&mut ui).len(), 3);
}

#[test]
fn a_chooser_and_its_options_are_drawn_by_the_pieces_of_a_look() {
    let chosen = std::cell::Cell::new(None);
    let mut ui = shown(look::look(), LTR, |children| {
        let place = Signal::new(0);
        chosen.set(Some(place));
        widgets::chooser(children, "color", &["Red", "Turquoise"], place);
    });
    let chosen = chosen.get().expect("built");
    let (frame, pill) = {
        let drawn = boxes(&mut ui);
        assert_eq!(
            drawn.len(),
            3,
            "the frame, the pill, the chevron: {drawn:?}"
        );
        assert_eq!(drawn[0].rect, place(&ui, "color"));
        (drawn[0], drawn[1])
    };
    let slot = place(&ui, "color/chosen");
    let around = |slot: Rect| Rect::new(slot.x - 4.0, slot.y, slot.width + 8.0, slot.height);
    assert_eq!(pill.rect, snapped(around(slot)));
    // Open, the bar shows, and each option is a widget that the look draws too: the chosen one's mark, and
    // a line under each.
    press(&mut ui, "color");
    let open = boxes(&mut ui);
    assert_eq!(open.len(), 7, "{open:?}");
    assert_eq!((open[1].rect.width, open[1].fill), (3.0, color("#ff0000")));
    assert_eq!(open[1].rect.x, frame.rect.x, "at the start");
    let red = place(&ui, "color/options/Red");
    assert_eq!((open[5].rect.width, open[5].rect.height), (red.width, 1.0));
    assert_eq!(open[5].rect.y, (red.y + red.height - 1.0).round());
    // Under the pointer the line alone grows: a piece of the look's own lays nothing out.
    ui.pointer_moved(red.x + 2.0, red.y + 2.0);
    assert_eq!(boxes(&mut ui)[5].rect.height, 2.0);
    assert_eq!(place(&ui, "color/options/Red"), red);
    // Another chosen, wider: the pill follows what the program put in the slot.
    press(&mut ui, "color/options/Turquoise");
    let wider = boxes(&mut ui);
    assert_eq!(chosen.get_untracked(), 1);
    let slot = place(&ui, "color/chosen");
    assert!(slot.width > pill.rect.width);
    assert_eq!(wider[2].rect, snapped(around(slot)));
}

#[test]
fn a_check_box_is_drawn_by_the_pieces_of_a_look() {
    let check = |children: &mut Children<'_>| {
        children.add("check", alone(check_box(literal("Loop"), false)), |_| {});
    };
    let mut ui = shown(look::look(), LTR, check);
    let off = boxes(&mut ui);
    assert_eq!(off.len(), 2, "a ring under the box: {off:?}");
    let square = off[1].rect;
    let ring = Rect::new(
        square.x - 2.0,
        square.y - 2.0,
        square.width + 4.0,
        square.height + 4.0,
    );
    assert_eq!((off[0].rect, off[0].border), (ring, color("#ff0000")));
    // The box is not cut, so that what a look lays around it shows whole.
    let (list, _) = ui.frame(MAIN);
    let mut cuts = list.items().filter_map(|item| match item.primitive {
        Primitive::Box(_) => Some(item.clip),
        _ => None,
    });
    assert!(cuts.all(|cut| cut.is_none()));
    let text = |ui: &mut Ui| {
        let (list, _) = ui.frame(MAIN);
        let texts = list.items().filter_map(|item| match item.primitive {
            Primitive::Text(text) => Some(text.color),
            _ => None,
        });
        texts.collect::<Vec<_>>()
    };
    assert_eq!(text(&mut ui), [color("#ff0000")]);
    press(&mut ui, "check");
    let on = boxes(&mut ui);
    assert_eq!(on.len(), 3, "and the tick: {on:?}");
    assert_eq!(on[0].border, color("#303030"));
}

#[test]
fn pieces_are_mirrored_from_right_to_left() {
    let view = |children: &mut Children<'_>| {
        widgets::chooser(children, "color", &["Red"], Signal::new(0));
    };
    let mut ui = shown(look::look(), RTL, view);
    press(&mut ui, "color");
    let frame = place(&ui, "color");
    let bar = boxes(&mut ui)[1].rect;
    assert_eq!(bar.x + bar.width, frame.x + frame.width, "at the start");
}

#[test]
fn a_look_follows_what_the_person_prefers() {
    let fader = |children: &mut Children<'_>| {
        children.add("fader", alone(widgets::fader(0.5)), |_| {});
    };
    let mut ui = shown(look::look(), LTR, fader);
    let dot = |ui: &mut Ui, preferences: Preferences| {
        ui.set_preferences(preferences);
        boxes(ui)[2].fill
    };
    let none = Preferences::default;
    let light = || none().color_scheme(ColorScheme::Light);
    let more = |preferences: Preferences| preferences.contrast(Contrast::More);
    assert_eq!(
        dot(&mut ui, none()),
        color("#ff0000"),
        "the first that it gives"
    );
    assert_eq!(dot(&mut ui, light()), color("#0000ff"));
    assert_eq!(
        dot(&mut ui, more(light())),
        color("#0000ff"),
        "it has no more"
    );
    assert_eq!(dot(&mut ui, more(none())), color("#ffff00"));
    let dark = none().color_scheme(ColorScheme::Dark);
    assert_eq!(dot(&mut ui, dark), color("#ff0000"));
    // The program's own style lies over the look's, whatever the scheme, and the look stays under it.
    let own = "dot { select kind=mixer.fader part=dot; paint background=\"#00ff00\"; }";
    ui.set_style(&[StyleSheet::from_text("own", own)], &[])
        .expect("a sheet");
    assert_eq!(dot(&mut ui, light()), color("#00ff00"));
    ui.set_style(&[], &[]).expect("no sheet");
    assert_eq!(boxes(&mut ui)[2].fill, color("#0000ff"));
}

#[test]
fn a_look_takes_the_place_of_another_and_the_widgets_keep_what_they_hold() {
    let view = |children: &mut Children<'_>| {
        children.add("check", alone(check_box(literal("Loop"), false)), |_| {});
    };
    let mut ui = shown(look::look(), LTR, view);
    press(&mut ui, "check");
    assert_eq!(boxes(&mut ui).len(), 3);
    ui.set_look(Look::new()).expect("a look");
    let plain = boxes(&mut ui);
    assert_eq!(plain.len(), 2, "its crate's own box and tick: {plain:?}");
    // One that does not read leaves the one before.
    let broken = look::look().sheet(StyleSheet::from_text("broken", "a {"));
    assert!(ui.set_look(broken).is_err());
    assert_eq!(boxes(&mut ui), plain);
    ui.set_look(look::look()).expect("a look");
    assert_eq!(boxes(&mut ui).len(), 3);
}

/// Each keeps an agent out of what is the person's, and lets its interface go whole when it panics, drawn by
/// another crate or not.
#[test]
fn each_is_sound_as_the_look_draws_it() {
    let sized = |element: Element| {
        element.style(|s| {
            s.width(Dimension::Pixels(120.0))
                .height(Dimension::Pixels(24.0))
                .shrink(0.0)
        })
    };
    let interface = || Ui::in_look(look::look()).expect("a look that reads");
    type Made = fn() -> Element;
    let widgets: [(&str, Made, Way); 4] = [
        ("0.7", || widgets::fader(0.5), Way::AgentValue),
        ("1", widgets::head, Way::AgentPress),
        ("1", || widgets::option("Red", false), Way::AgentPress),
        ("1", || check_box(literal("Loop"), false), Way::AgentPress),
    ];
    std::thread::scope(|threads| {
        for (value, made, by) in widgets {
            threads.spawn(move || {
                let tried = Kit::new(interface, || sized(made())).value(value).run();
                let answered = tried.iter().find(|each| each.way == by).expect("tried");
                let told = |kind: &ActionKind| {
                    matches!(
                        kind,
                        ActionKind::Changed(FieldValue::Number(_) | FieldValue::Checked(_))
                            | ActionKind::Committed(_)
                    )
                };
                let mut kinds = answered.told.iter().map(|action| &action.kind);
                assert!(kinds.any(told), "{:?}", answered.told);
            });
        }
    });
}
