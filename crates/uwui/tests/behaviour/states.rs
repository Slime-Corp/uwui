//! The states that a kind has of its own, beside those that every element may be in.

use uwui::behaviour::{
    Act, ActCx, Behaviour, DrawCx, GivenCx, KindSpec, Lent, MeaningCx, MountCx, Refused, StyleLeaf,
    World,
};
use uwui::text::literal;
use uwui::theme::{ACCENT, StyleSheet};
use uwui::tree::{Children, Element, Role};

use super::{App, Log};

static METER: KindSpec = KindSpec::new("mixer.meter")
    .press()
    .states(&["loud", "clipped"])
    .reads(&[StyleLeaf::color("control.fill", ACCENT)]);

/// A meter that is loud past 6, which a press marks as clipped.
#[derive(Clone, Debug, PartialEq)]
struct Meter {
    level: u32,
    log: Log,
}

impl Meter {
    fn element(level: u32, log: &Log) -> Element {
        let log = log.clone();
        Element::behaviour(Self { level, log }, |values| values)
    }
}

impl Behaviour for Meter {
    type State = ();
    const KIND: &'static KindSpec = &METER;

    fn mount(&self, cx: &mut MountCx<'_>) {
        cx.set_state("loud", self.level > 6);
    }

    fn given(&self, _: &mut Lent<'_, ()>, cx: &mut GivenCx<'_>) {
        cx.set_state("loud", self.level > 6);
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let [r, g, b, _] = cx.control().fill.to_srgb().map(|channel| channel.round());
        self.log.note(format!("{r}{g}{b}"));
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Label);
        let clipped = cx.state("clipped");
        cx.name(&literal(if clipped { "Clipped" } else { "Level" }));
    }

    fn act(&self, _: &mut Lent<'_, ()>, _: &Act<'_>, cx: &mut ActCx<'_>) -> Result<(), Refused> {
        let clipped = cx.state("clipped");
        cx.set_state("clipped", !clipped);
        Ok(())
    }
}

const SHEET: &str = "rest {\n    select kind=mixer.meter\n    control fill=\"#0000ff\"\n}\n\
                     loud {\n    select kind=mixer.meter { states loud; }\n    control fill=\"#00ff00\"\n}\n\
                     both {\n    select kind=mixer.meter { states loud clipped Disabled; }\n    \
                     control fill=\"#ff0000\"\n}\n";

fn styled(app: &mut App, sheet: &str) -> Result<(), String> {
    app.ui.declare_kinds(&[&METER]).expect("one meter");
    app.ui
        .set_style(&[StyleSheet::from_text("app.style.kdl", sheet)], &[])
        .map_err(|errors| errors.to_string())
}

#[test]
fn a_rule_selects_by_the_states_that_a_widget_says() {
    let mut app = App::empty();
    styled(&mut app, SHEET).expect("a sheet");
    let log = Log::default();
    // The check of what is kept draws beside each frame.
    app.ui.check_behaviours(false);
    app.give(Meter::element(3, &log));
    app.frame();
    assert_eq!(log.take(), ["001"]);
    app.give(Meter::element(9, &log));
    app.frame();
    assert_eq!(log.take(), ["010"]);
    let widget = app.widget();
    let press = uwui::action::ActionKind::Press;
    let person = uwui::action::Origin::Person;
    app.ui
        .act(uwui::action::Action::new(Some(widget), press, person));
    app.frame();
    assert_eq!(log.take(), ["010"; 0], "clipped alone, no rule names");
    let mut state = app.ui.state(widget).expect("there");
    state.disabled = true;
    app.ui.set_state(widget, state);
    app.frame();
    assert_eq!(log.take(), ["100"]);
    // What the program sets leaves them as they are, and so does another description that says the same.
    app.ui
        .set_state(widget, uwui::tree::ElementState::default());
    app.give(Meter::element(8, &log));
    app.frame();
    assert_eq!(log.take(), ["010"]);
    app.ui
        .set_state(widget, uwui::tree::ElementState::default().disabled(true));
    app.give(Meter::element(2, &log));
    app.frame();
    assert_eq!(log.take(), ["001"]);
}

#[test]
fn a_call_that_read_a_state_of_its_own_is_made_again_once_it_changes() {
    let mut app = App::of(Meter::element(3, &Log::default()));
    let widget = app.widget();
    let name = |app: &App| app.ui.meaning_of(widget).expect("a meaning").name.clone();
    assert_eq!(name(&app), "Level");
    let press = uwui::action::ActionKind::Press;
    let person = uwui::action::Origin::Person;
    app.ui
        .act(uwui::action::Action::new(Some(widget), press, person));
    app.frame();
    assert_eq!(name(&app), "Clipped");
}

#[test]
fn a_state_that_its_kind_has_not_is_refused_at_its_line() {
    let cases = [
        (
            "a {\n    select kind=mixer.meter { states lod; }\n}\n",
            "app.style.kdl:2:38: `lod` is not one of the names that go here\n  \
             fix: write `loud`; what goes here is one of `Hovered`, `Pressed`, `Disabled`, `Focused`, \
             `FocusVisible`, `Checked`, `Expanded`, `Selected`, `loud`, `clipped`",
        ),
        (
            "a {\n    select { states loud; }\n}\n",
            "app.style.kdl:2:21: `loud` would be a state that a kind has of its own, and this rule names no \
             kind\n  \
             fix: name the one that has it, `select kind=…`",
        ),
        (
            "a {\n    select kind=mixer.metre { states loud; }\n}\n",
            "app.style.kdl:2:12: no crate declares the kind `mixer.metre`\n  \
             fix: write `mixer.meter`, or give the kinds of its crate to `Ui::declare_kinds`, or to the look \
             of the host, before the sheet",
        ),
    ];
    let mut app = App::empty();
    for (sheet, text) in cases {
        assert_eq!(styled(&mut app, sheet).expect_err(sheet), text, "{sheet}");
    }
}

#[test]
fn a_widget_that_names_a_state_that_its_kind_has_not_is_stopped() {
    #[derive(Clone, Debug, PartialEq)]
    struct Wrong;
    impl Behaviour for Wrong {
        type State = ();
        const KIND: &'static KindSpec = &METER;
        fn mount(&self, cx: &mut MountCx<'_>) {
            cx.set_state("lod", true);
        }
        fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
        fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
    }
    let of_it = || {
        App::viewed(|children: &mut Children<'_>| {
            children.add("widget", Element::behaviour(Wrong, |values| values), |_| {});
        })
    };
    let stopped = std::panic::catch_unwind(of_it)
        .err()
        .expect("no such state");
    let said = stopped.downcast_ref::<String>().expect("a text");
    assert!(said.contains("`mixer.meter` has no state `lod`"), "{said}");
}
