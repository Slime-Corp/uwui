//! What the program gives a widget: values, closures, live values, another description, a style sheet.

use uwui::behaviour::{
    Behaviour, Boxed, DrawCx, GivenCx, KindSpec, LayOut, Lent, MeaningCx, MeasureCx, Measured,
    MountCx, Room, StyleLeaf, World,
};
use uwui::color::Color;
use uwui::live::LiveValue;
use uwui::signals::{Given, Signal};
use uwui::text::{Fonts, TextBounds, literal};
use uwui::theme::{ACCENT, CANVAS_TEXT, StyleSheet};
use uwui::tree::{Element, Role, Ui};

use super::{App, Log, MAIN};

/// A meter with its name, which counts how many times the program gave it anything.
#[derive(Clone, Debug, Default, PartialEq)]
struct Meter {
    log: Log,
    name: String,
    share: f32,
    /// What it last heard, over its share.
    heard: Option<f32>,
}

static METER: KindSpec = KindSpec::new("tried.meter").reads(&[
    StyleLeaf::color("text", CANVAS_TEXT),
    StyleLeaf::color("control.fill", ACCENT),
]);

#[track_caller]
fn meter<N, S>(log: &Log, name: impl Given<String, N>, share: impl Given<f32, S>) -> Element {
    let meter = Meter {
        log: log.clone(),
        ..Meter::default()
    };
    Element::behaviour(meter, |values| {
        values
            .give(name, |meter, name| meter.name = name)
            .give(share, |meter, share| meter.share = share)
    })
    .style(|s| s.fonts(vec!["Noto Sans".to_owned()]))
}

impl Behaviour for Meter {
    type State = u32;
    const KIND: &'static KindSpec = &METER;

    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        self.log
            .note(format!("mounted {:?} {}", self.name, self.share));
        0
    }

    fn given(&self, times: &mut Lent<'_, u32>, _: &mut GivenCx<'_>) {
        **times += 1;
        self.log
            .note(format!("given {:?} {}", self.name, self.share));
    }

    fn measure(&self, _: &u32, _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let layout = cx.lay_out_own(&literal(self.name.clone()), TextBounds::default());
        Measured::new([layout.width() + 50.0, layout.height()])
    }

    fn draw(&self, _: &u32, cx: &mut DrawCx<'_>) {
        let (mut content, fill) = (cx.content(), cx.control().fill);
        content.width *= self.heard.unwrap_or(self.share);
        cx.fill(content, 0.0, fill);
    }

    fn meaning(&self, times: &u32, cx: &mut MeaningCx<'_>) {
        cx.role(Role::ProgressIndicator);
        cx.name(&literal(self.name.clone()));
        cx.value(&literal(format!(
            "{} {times}",
            self.heard.unwrap_or(self.share)
        )));
    }
}

fn read(app: &App) -> (String, String) {
    let meaning = app.ui.meaning_of(app.widget()).expect("a meter");
    (meaning.name, meaning.value.expect("a value"))
}

#[test]
fn a_value_that_a_closure_gives_follows_the_signals_that_it_reads() {
    let log = Log::default();
    let mut app = App::empty();
    let (name, share) = app
        .ui
        .in_scope(|| (Signal::new("CPU".to_owned()), Signal::new(0.25)));
    let root = app.root;
    app.ui.view(root, |children| {
        let widget = meter(&log, move || name.get(), move || share.get());
        children.add("widget", widget, |_| {});
    });
    app.frame();
    assert_eq!(read(&app), ("CPU".to_owned(), "0.25 0".to_owned()));
    share.set(0.5);
    app.frame();
    assert_eq!(read(&app), ("CPU".to_owned(), "0.5 1".to_owned()));
    name.set("GPU".to_owned());
    app.frame();
    assert_eq!(read(&app), ("GPU".to_owned(), "0.5 2".to_owned()));
    assert!(app.problems().is_empty(), "{:?}", app.problems());
}

#[test]
fn a_live_value_is_read_as_the_widget_is_drawn() {
    let (log, live) = (Log::default(), LiveValue::new(0.1));
    let mut app = App::viewed(|children| {
        let meter = Meter {
            log: log.clone(),
            ..Meter::default()
        };
        let widget = Element::behaviour(meter, |values| {
            values.give(live.clone(), |meter, heard| meter.heard = heard)
        });
        children.add("widget", widget, |_| {});
    });
    assert_eq!(read(&app).1, "0.1 0");
    live.set(0.9);
    assert!(app.ui.needs_frame(MAIN));
    app.frame();
    assert_eq!(read(&app).1, "0.9 1");
}

#[test]
fn a_widget_keeps_its_state_until_another_takes_its_place() {
    let log = Log::default();
    let mut app = App::of(meter(&log, "One", 0.1));
    app.give(meter(&log, "Two", 0.2));
    app.give(meter(&log, "Two", 0.2));
    app.frame();
    assert_eq!(read(&app).1, "0.2 2");
    assert_eq!(
        log.take(),
        [
            "mounted \"One\" 0.1",
            "given \"Two\" 0.2",
            "given \"Two\" 0.2"
        ]
    );
    let before = app.widget();
    app.give(super::input::knob(&log));
    app.frame();
    assert_ne!(app.widget(), before, "another widget, another element");
    app.give(meter(&log, "Two", 0.2));
    app.frame();
    assert_eq!(log.take(), ["unmounted", "mounted \"Two\" 0.2"]);
}

#[test]
fn elements_made_of_one_description_each_change_their_own() {
    let (log, asked) = (Log::default(), std::cell::Cell::new(0.0));
    let element = meter(&log, "One", move || asked.replace(asked.get() + 1.0));
    let shared = element.clone();
    let mut app = App::viewed(|children| {
        children.add("widget", element, |_| {});
        children.add("other", shared, |_| {});
    });
    app.frame();
    let share = |path: &str| {
        let element = app.ui.element(app.id(path)).expect("there");
        let uwui::tree::Kind::Behaviour(behaviour) = &element.kind else {
            panic!("a behaviour");
        };
        behaviour.description::<Meter>().expect("a meter").share
    };
    assert_eq!((share("widget"), share("other")), (0.0, 1.0));
}

/// The errors that `sheet` gives an interface that knows the meter, or not.
fn styled(declared: bool, sheet: &str) -> Result<App, String> {
    let mut app = App::empty();
    if declared {
        app.ui.declare_kinds(&[&METER]).expect("declared once");
        app.ui.declare_kinds(&[&METER]).expect("declared once");
    }
    let sheet = StyleSheet::from_text("look.style.kdl", sheet);
    app.ui
        .set_style(&[sheet], &[])
        .map_err(|errors| errors.to_string())?;
    app.give(meter(&Log::default(), "CPU", 1.0));
    app.frame();
    Ok(app)
}

const SELECTED: &str = "meter {\n    select kind=tried.meter\n    control fill=\"#ff0000\"\n}\n";

#[test]
fn a_sheet_names_a_kind_declared_and_sets_what_it_reads() {
    let app = styled(true, SELECTED).expect("a sheet");
    let style = app.ui.style(app.widget()).expect("a style");
    assert_eq!(style.control.fill, Color::srgb(1.0, 0.0, 0.0));
    let refused = styled(false, SELECTED).err().expect("an unknown kind");
    assert!(refused.contains("look.style.kdl:2"), "{refused}");
    assert!(
        refused.contains("no crate declares the kind `tried.meter`"),
        "{refused}"
    );
    // The size of a control, which it never reads.
    let unread = SELECTED.replace("fill=\"#ff0000\"", "size=3");
    let refused = styled(true, &unread).err().expect("a leaf never read");
    assert!(refused.contains("look.style.kdl:3"), "{refused}");
    // One declared later is named by the sheets given from then on.
    let mut app = styled(false, "").expect("a sheet");
    app.ui.declare_kinds(&[&METER]).expect("declared once");
    assert!(
        app.ui
            .set_style(&[StyleSheet::from_text("look", SELECTED)], &[])
            .is_ok()
    );
}

#[test]
fn a_widget_starts_from_the_roles_that_its_kind_names() {
    let app = App::of(meter(&Log::default(), "CPU", 1.0));
    let style = app.ui.style(app.widget()).expect("a style");
    // The fallbacks of `ACCENT` and `CANVAS_TEXT`.
    assert_eq!(style.control.fill, Color::linear(0.2, 0.4, 0.9));
    assert_eq!(style.text.color, Color::linear(1.0, 1.0, 1.0));
}

#[test]
fn a_text_without_a_font_is_told_of_a_widget_that_writes_one() {
    let problems = |name: &str| {
        let mut ui = Ui::new(Fonts::new());
        let size = uwui::host::TargetSize::new([400, 300], 1.0).expect("a size");
        ui.set_target_size(MAIN, size);
        let root = ui.add_root("main", uwui::tree::RootSettings::on(MAIN), |s| s);
        let style = |s: uwui::style::StyleBuilder| s.fonts(vec!["Nowhere".to_owned()]);
        let widget = meter(&Log::default(), name, 1.0).style(style);
        ui.build(root, 1, |children| {
            children.add("widget", widget, |_| {});
        });
        ui.frame(MAIN);
        ui.problems().map(ToString::to_string).collect::<Vec<_>>()
    };
    assert!(problems("").is_empty(), "it writes nothing");
    let told = problems("CPU");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].contains("the text of a `tried.meter` shows nothing"),
        "{told:?}"
    );
}

/// One whose state reads a signal as it is made, which nothing makes again.
#[derive(Clone, Debug, PartialEq)]
struct Stuck(Signal<u32>);

static STUCK: KindSpec = KindSpec::new("tried.stuck");

impl Behaviour for Stuck {
    type State = u32;
    const KIND: &'static KindSpec = &STUCK;

    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        self.0.get()
    }

    fn draw(&self, _: &u32, _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &u32, _: &mut MeaningCx<'_>) {}
}

#[test]
fn a_signal_read_as_the_state_is_made_is_told() {
    let mut app = App::empty();
    let signal = app.ui.in_scope(|| Signal::new(1));
    app.give(Element::behaviour(Stuck(signal), |values| values));
    app.frame();
    let problems = app.problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("does not run again as it changes"),
        "{problems:?}"
    );
}
