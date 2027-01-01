//! The texts of a widget, a message with a number among them, as the application's locale changes.

use uwui::behaviour::{
    Behaviour, DrawCx, KindSpec, LayOut, MeaningCx, MeasureCx, Measured, MountCx, Room, World,
};
use uwui::color::Color;
use uwui::display::Primitive;
use uwui::message;
use uwui::text::{Locale, Text, TextBounds};
use uwui::tree::{Element, Role, Ui, ValueRange};

use super::{App, Log, MAIN};

/// A gain in decibels, which writes down its calls.
#[derive(Clone, Debug, PartialEq)]
struct Gain {
    log: Log,
    gain: f64,
}

static GAIN: KindSpec = KindSpec::new("tried.gain");

impl Gain {
    fn text(&self) -> Text {
        message!("gain", "{gain} dB", gain = self.gain)
    }
}

impl Behaviour for Gain {
    type State = ();
    const KIND: &'static KindSpec = &GAIN;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        self.log.note("measure");
        let layout = cx.lay_out_own(&self.text(), TextBounds::default());
        Measured::new([layout.width(), layout.height()])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        self.log.note(format!("draw in {}", cx.locale()));
        let layout = cx.lay_out_own(&self.text(), TextBounds::default());
        cx.text([0.0, 0.0], layout, Color::WHITE);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.name(&self.text());
        cx.number(self.gain);
        cx.range(ValueRange::new(-60.0, 6.0, 0.5));
    }
}

fn locale(tag: &str) -> Locale {
    Locale::new(tag).expect("a tag")
}

/// The texts that `ui` draws.
fn drawn(ui: &mut Ui) -> Vec<String> {
    let (list, _) = ui.frame(MAIN);
    let texts = list.items().filter_map(|item| match item.primitive {
        Primitive::Text(text) => Some(text.layout.text().to_owned()),
        _ => None,
    });
    texts.collect()
}

#[test]
fn a_widget_writes_its_texts_again_once_the_locale_changes_and_never_before() {
    let log = Log::default();
    let gain = Gain {
        log: log.clone(),
        gain: -1.5,
    };
    let fonts = |element: Element| element.style(|s| s.fonts(vec!["Noto Sans".to_owned()]));
    let mut app = App::of(fonts(Element::behaviour(gain, |values| values)));
    // Whose calls are made again to check them, and would be written down.
    app.ui.check_behaviours(false);
    let meant = |app: &App| {
        let meaning = app.ui.meaning_of(app.widget()).expect("it means something");
        (meaning.name, meaning.value, meaning.number)
    };
    assert_eq!(drawn(&mut app.ui), ["-1.5 dB"]);
    let value = |text: &str| Some(text.to_owned());
    assert_eq!(
        meant(&app),
        ("-1.5 dB".to_owned(), value("-1.5"), Some(-1.5))
    );
    let reader = app.ui.add_meaning_reader(MAIN).expect("a reader");
    app.ui.take_meaning_changes(reader, true);
    log.take();

    app.ui.set_locale(Locale::default());
    app.frame();
    assert!(log.take().is_empty(), "the same locale");

    app.ui.set_locale(locale("fr-FR"));
    assert_eq!(app.ui.locale(), &locale("fr_fr"));
    assert_eq!(drawn(&mut app.ui), ["-1,5 dB"]);
    let calls = log.take();
    assert!(calls.contains(&"measure".to_owned()), "{calls:?}");
    assert!(calls.contains(&"draw in fr-FR".to_owned()), "{calls:?}");
    assert_eq!(
        meant(&app),
        ("-1,5 dB".to_owned(), value("-1,5"), Some(-1.5))
    );
    let changes = app
        .ui
        .take_meaning_changes(reader, false)
        .expect("a reader");
    let names = changes.nodes.iter().map(|node| node.meaning.name.as_str());
    assert!(
        names.into_iter().any(|name| name == "-1,5 dB"),
        "{changes:?}"
    );

    // Longer in the language of tests, it takes more room.
    let before = app.ui.rect(app.widget()).expect("laid out").width;
    app.ui.set_locale(locale("en-XA"));
    assert_eq!(drawn(&mut app.ui), ["[\u{2060}-1.5 dB one two\u{2060}]"]);
    assert!(app.ui.rect(app.widget()).expect("laid out").width >= before);
}
