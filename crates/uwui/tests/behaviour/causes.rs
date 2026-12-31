//! Because of whom a widget does what a frame has it do.

use std::cell::RefCell;
use std::rc::Rc;

use uwui::action::Origin;
use uwui::behaviour::{
    Behaviour, Boxed, DrawCx, KindSpec, LaidCx, Lent, MeaningCx, MeasureCx, Measured, MountCx, Room,
};
use uwui::signals::{Signal, cause, effect};
use uwui::tree::{Element, LayoutDirection, RootSettings};

use super::{AGENT, App, MAIN};

/// A widget as tall as the width that it was last told, which it tells once it is so tall: what changes its
/// width reaches the program a frame later.
#[derive(Clone, Debug, PartialEq)]
struct Rows {
    wide: Signal<u32>,
    tall: Signal<u32>,
}

static ROWS: KindSpec = KindSpec::new("Rows");

impl Behaviour for Rows {
    type State = u32;
    const KIND: &'static KindSpec = &ROWS;

    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        0
    }

    fn measure(&self, width: &u32, _: Room, _: &mut MeasureCx<'_>) -> Measured {
        Measured::new([self.wide.get() as f32, *width as f32])
    }

    fn laid_out(&self, width: &mut Lent<'_, u32>, cx: &mut LaidCx<'_>) {
        let [wide, tall] = cx.size().map(|side| side as u32);
        if **width != wide {
            **width = wide;
        }
        self.tall.set(tall);
    }

    fn draw(&self, _: &u32, _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &u32, _: &mut MeaningCx<'_>) {}
}

#[test]
fn what_a_widget_does_of_its_box_frames_later_comes_of_who_changed_it() {
    let mut app = App::empty();
    let told: Rc<RefCell<Vec<(u32, Origin)>>> = Rc::default();
    let rows = app.ui.in_scope(|| {
        let (wide, tall) = (Signal::new(10), Signal::new(0));
        let told = Rc::clone(&told);
        effect(move |_| told.borrow_mut().push((tall.get(), cause())));
        Rows { wide, tall }
    });
    let start = |s: uwui::style::StyleBuilder| s.align_self(Some(uwui::style::Align::Start));
    let element = Element::behaviour(rows.clone(), |values| values).style(start);
    app.ui.as_origin(Origin::Program, |ui| {
        ui.view(app.root, |children| {
            children.add("rows", element, |_| {});
        });
    });
    let settle = |app: &mut App| {
        for _ in 0..4 {
            app.frame();
        }
        assert!(!app.ui.needs_frame(MAIN), "it rests");
        told.take()
    };
    settle(&mut app);
    for (wide, by) in [(20, AGENT), (30, Origin::Program), (40, AGENT)] {
        app.ui.as_origin(by, |_| rows.wide.set(wide));
        assert_eq!(settle(&mut app), [(wide, by)]);
    }
}

/// A widget that tells how often it was told its box, by what the direction makes of it.
#[derive(Clone, Debug, PartialEq)]
struct Turns(Signal<u32>);

static TURNS: KindSpec = KindSpec::new("Turns");

impl Behaviour for Turns {
    type State = ();
    const KIND: &'static KindSpec = &TURNS;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn laid_out(&self, _: &mut Lent<'_, ()>, cx: &mut LaidCx<'_>) {
        use uwui::behaviour::World as _;
        self.0.set(u32::from(cx.right_to_left()));
    }

    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}

    fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
}

#[test]
fn a_root_that_an_agent_turns_has_its_widgets_told_because_of_the_agent() {
    let mut app = App::empty();
    let told: Rc<RefCell<Vec<(u32, Origin)>>> = Rc::default();
    let turns = app.ui.in_scope(|| {
        let turns = Signal::new(0);
        let told = Rc::clone(&told);
        effect(move |_| told.borrow_mut().push((turns.get(), cause())));
        turns
    });
    app.give(Element::behaviour(Turns(turns), |values| values));
    app.frame();
    told.take();
    let settings = RootSettings::on(MAIN).direction(LayoutDirection::RightToLeft);
    app.ui
        .as_origin(AGENT, |ui| ui.set_root(app.root, settings));
    app.frame();
    app.frame();
    assert_eq!(told.take(), [(1, AGENT)]);
}
