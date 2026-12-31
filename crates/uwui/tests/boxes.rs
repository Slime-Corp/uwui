//! The number that a host reads to refuse a press which was on its way as what it would land on moved:
//! what moves it, and what does not (`docs/rules/yuna-failures.md`).

use std::time::Duration;

use uwui::color::Color;
use uwui::host::{Event, Input, TargetId, TargetSize};
use uwui::input::Pointer;
use uwui::style::{Dimension, FlexDirection, StyleBuilder};
use uwui::text::Fonts;
use uwui::theme::StyleSheet;
use uwui::time::{EventTime, FrameShown, Instant};
use uwui::tree::{Along, Element, ElementId, Layer, Place, RootSettings, Side, Ui};

const MAIN: TargetId = TargetId::MAIN;

fn sized(s: StyleBuilder, height: f32) -> StyleBuilder {
    s.width(Dimension::Pixels(200.0))
        .height(Dimension::Pixels(height))
        .shrink(0.0)
}

struct Shown {
    ui: Ui,
    root: ElementId,
    built: u64,
    last: u64,
}

impl Shown {
    /// An interface that shows [`Shown::build`]'s, `above` 10 and no second button.
    fn new() -> Self {
        let path = format!("{}/tests/fonts/NotoSans.ttf", env!("CARGO_MANIFEST_DIR"));
        let mut fonts = Fonts::new();
        fonts
            .register(std::fs::read(path).expect("the tests' font"))
            .expect("a font");
        let mut ui = Ui::new(fonts);
        let sheet = "everything { select; text { style { fonts \"Noto Sans\"; }; }; }";
        ui.set_style(&[StyleSheet::from_text("test.style.kdl", sheet)], &[])
            .expect("a sheet that reads");
        ui.set_target_size(MAIN, TargetSize::new([400, 300], 1.0).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| {
            s.direction(FlexDirection::Column)
        });
        let (built, last) = (0, 0);
        let mut shown = Self {
            ui,
            root,
            built,
            last,
        };
        shown.build(10.0, false, Color::WHITE);
        shown.moved("first shown");
        shown
    }

    /// A gap `above`, a box that scrolls, whose content is a button and a tall box of `color`, and a second
    /// button.
    fn build(&mut self, above: f32, second: bool, color: Color) {
        self.built += 1;
        self.ui.build(self.root, self.built, |children| {
            children.add(
                "gap",
                Element::container().style(|s| sized(s, above)),
                |_| {},
            );
            let scroll =
                Element::scroll().style(|s| sized(s, 100.0).direction(FlexDirection::Column));
            children.add("scroll", scroll, |rows| {
                let allow = Element::button("").tooltip("Lets it in");
                rows.add("allow", allow.style(|s| sized(s, 30.0)), |_| {});
                let tall = Element::container().style(|s| sized(s, 200.0).background(color));
                rows.add("tall", tall, |_| {});
            });
            if second {
                let deny = Element::button("").style(|s| sized(s, 30.0));
                children.add("deny", deny, |_| {});
            }
        });
    }

    fn id(&self, path: &str) -> ElementId {
        self.ui.element_by_path(path).expect("there")
    }

    fn frame(&mut self) -> u64 {
        self.ui.frame(MAIN);
        self.ui.boxes_shown(MAIN)
    }

    /// The next frame moves the number, and the one after does not.
    #[track_caller]
    fn moved(&mut self, how: &str) {
        let now = self.frame();
        assert_ne!(now, self.last, "{how}");
        self.last = now;
        self.stays(how);
    }

    #[track_caller]
    fn stays(&mut self, how: &str) {
        assert_eq!(self.frame(), self.last, "{how}: nothing more moved");
    }
}

#[test]
fn every_move_of_a_box_that_takes_a_press_is_told() {
    let mut shown = Shown::new();
    shown.build(11.0, false, Color::WHITE);
    shown.moved("pushed by a pixel");
    shown.build(11.0, true, Color::WHITE);
    shown.moved("another comes");
    let scroll = shown.id("main/scroll");
    shown.ui.scroll_to(scroll, [0.0, 5.0]);
    shown.moved("scrolled");
    let allow = shown.id("main/scroll/allow");
    let mut state = shown.ui.state(allow).expect("there");
    state.disabled = true;
    shown.ui.set_state(allow, state);
    shown.moved("disabled");
    state.disabled = false;
    shown.ui.set_state(allow, state);
    shown.moved("enabled");
    shown.build(11.0, false, Color::WHITE);
    shown.moved("one goes");
}

#[test]
fn what_comes_over_a_box_that_takes_a_press_is_told_and_as_it_goes() {
    let mut shown = Shown::new();
    let over = shown.ui.add_root("over", RootSettings::on(MAIN), |s| s);
    shown.moved("a root over it");
    shown.ui.remove(over);
    shown.moved("the root gone");
    let allow = shown.id("main/scroll/allow");
    let layer = Layer::new(Place::Beside {
        element: allow,
        side: Side::Below,
        along: Along::Start,
    });
    let layer = shown.ui.open_layer("menu", layer, |s| sized(s, 50.0));
    shown.moved("a layer over it");
    shown.ui.remove(layer);
    shown.moved("the layer gone");
}

#[test]
fn what_only_draws_moves_nothing() {
    let mut shown = Shown::new();
    shown.build(10.0, false, Color::BLACK);
    shown.stays("another color beside");
    // The pointer rests on it, then its tooltip shows, which lets a press through.
    let start = Instant::from_nanos(1_000_000_000);
    shown.ui.set_frame_shown(MAIN, FrameShown::simulated(start));
    let pointer = Input::PointerMoved {
        pointer: Pointer::MOUSE,
        x: 20.0,
        y: 20.0,
    };
    let _ = shown
        .ui
        .event(Event::new(MAIN, EventTime::simulated(start), pointer));
    shown.stays("hovered");
    let later = start + Duration::from_millis(700);
    shown.ui.set_frame_shown(MAIN, FrameShown::simulated(later));
    shown.stays("its tooltip");
    let tooltip = shown.ui.rect(shown.id("tooltip/tooltip"));
    assert!(tooltip.is_some_and(|rect| rect.height > 0.0), "it shows");
}
