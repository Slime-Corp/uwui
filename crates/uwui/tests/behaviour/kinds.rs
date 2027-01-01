//! A kind as its crate declares it: its name, and the properties that it has of its own, which sheets and code
//! set.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use uwui::behaviour::{
    Act, ActCx, Behaviour, DrawCx, KindError, KindSpec, Lent, MeaningCx, MeasureCx, Measured,
    MountCx, Properties, Refused, Room, StyleLeaf, World,
};
use uwui::color::Color;
use uwui::style::{LaysOut, StyleBuilder};
use uwui::text::{Fonts, literal};
use uwui::theme::{ACCENT, CANVAS_TEXT, Fallback, Number, StyleSheet, Theme, Token, Tokens};
use uwui::time::{FrameShown, Instant};
use uwui::tree::{Element, Role, RootSettings, Ui};

use super::{App, MAIN};

/// What a dial has of its own.
#[derive(Clone, Copy, Debug, PartialEq, Properties)]
struct DialLook {
    /// How far it turns, in degrees.
    #[property(number, default = 270.0)]
    sweep: f32,
    /// The color of its marks.
    #[property(token = ACCENT)]
    lit: Color,
    /// Its width and height.
    #[property(length, lays_out, default = 30.0)]
    size: f32,
    /// How long its needle takes.
    #[property(default = Duration::from_millis(100))]
    wait: Duration,
    /// What it is drawn on.
    #[property(srgb = 0x102030)]
    r#in: Color,
}

const REST: DialLook = DialLook {
    sweep: 270.0,
    lit: Color::linear(0.2, 0.4, 0.9),
    size: 30.0,
    wait: Duration::from_millis(100),
    r#in: Color::BLACK,
};

static DIAL: KindSpec = KindSpec::new("mixer.dial").press().own::<DialLook>();

/// A widget that keeps what it last read of its look, and how many times it was measured.
#[derive(Clone, Debug, Default)]
struct Dial(Rc<RefCell<(Option<DialLook>, u32)>>);

impl PartialEq for Dial {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Dial {
    fn element(&self) -> Element {
        Element::behaviour(self.clone(), |values| values)
    }

    /// What it was drawn with last, its background aside, which [`REST`] cannot hold.
    fn look(&self) -> DialLook {
        let look = self.0.borrow().0.expect("drawn");
        DialLook {
            r#in: Color::BLACK,
            ..look
        }
    }
}

impl Behaviour for Dial {
    type State = ();
    const KIND: &'static KindSpec = &DIAL;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        self.0.borrow_mut().1 += 1;
        let size = cx.own::<DialLook>().size * cx.scale();
        Measured::new([size, size])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        self.0.borrow_mut().0 = Some(cx.own());
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Slider);
        cx.name(&literal("Gain"));
    }

    fn act(&self, _: &mut Lent<'_, ()>, _: &Act<'_>, cx: &mut ActCx<'_>) -> Result<(), Refused> {
        self.0.borrow_mut().0 = Some(cx.own());
        Ok(())
    }
}

/// Another crate's, which took the same name.
mod other {
    use super::*;

    pub(super) static TWIN: KindSpec =
        KindSpec::new("mixer.dial").reads(&[StyleLeaf::new("control.size")]);

    #[derive(Clone, Debug, PartialEq)]
    pub(super) struct Twin;

    impl Behaviour for Twin {
        type State = ();
        const KIND: &'static KindSpec = &TWIN;

        fn mount(&self, _: &mut MountCx<'_>) {}

        fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}

        fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
    }
}

const THEME: &str = "color {\n    warm \"#ff0000\"\n}\nlength {\n    wide 48\n}\nnumber {\n    half 135\n}\n\
                     duration {\n    slow (ms)400\n}\n";

/// Gives `ui` the sheet `sheet`, with [`THEME`] where it names one of its values.
fn sheets(ui: &mut Ui, sheet: &str) -> Result<(), String> {
    let sheets = [StyleSheet::from_text("app.style.kdl", sheet)];
    let theme = Theme::from_text("app.theme.kdl", THEME);
    let themes = if sheet.contains('$') {
        &[theme][..]
    } else {
        &[]
    };
    ui.set_style(&sheets, themes)
        .map_err(|errors| errors.to_string())
}

/// An interface that knows the dial, styled by `sheet`.
fn styled(sheet: &str) -> App {
    let mut app = App::empty();
    app.ui.declare_kinds(&[&DIAL]).expect("declared once");
    sheets(&mut app.ui, sheet).expect("a sheet that reads");
    app
}

fn red() -> Color {
    Color::srgb8(255, 0, 0)
}

#[test]
fn a_sheet_sets_the_properties_of_a_kind_of_another_crate() {
    let dial = Dial::default();
    let mut app = styled("");
    app.give(dial.element());
    app.frame();
    // At rest: `lit` is the accent, which the themes lack here.
    assert_eq!(dial.look(), REST);
    assert_eq!(
        dial.0.borrow().0.expect("drawn").r#in,
        Color::srgb8(0x10, 0x20, 0x30)
    );
    let sheet = "turned {\n    select kind=mixer.dial\n    own sweep=$half lit=$warm size=$wide wait=(s)0.25\n}\n\
                 later {\n    select kind=mixer.dial key=widget\n    own sweep=90 in=\"#ffffff\"\n}\n\
                 another {\n    select kind=mixer.dial key=elsewhere\n    own sweep=1\n}\n";
    sheets(&mut app.ui, sheet).expect("a sheet that reads");
    app.frame();
    let look = DialLook {
        sweep: 90.0,
        lit: red(),
        size: 48.0,
        wait: Duration::from_millis(250),
        ..REST
    };
    assert_eq!(dial.look(), look);
    assert_eq!(
        dial.0.borrow().0.expect("drawn").r#in,
        Color::srgb8(255, 255, 255)
    );
    // It was laid out again, at the size that it is measured with.
    assert_eq!(app.ui.rect(app.widget()).expect("laid out").width, 48.0);
    // The rules gone, its own values are back.
    sheets(&mut app.ui, "").expect("a sheet that reads");
    app.frame();
    assert_eq!(dial.look(), REST);
    assert_eq!(app.ui.rect(app.widget()).expect("laid out").width, 30.0);
    assert!(app.problems().is_empty(), "{:?}", app.problems());
}

#[test]
fn code_sets_a_property_for_one_element_and_for_its_states() {
    const HALF: Token<Number> = Token::new("half", Fallback::Value(1.0));
    let mut app = styled("");
    app.ui
        .declare_tokens(&Tokens::new(&[&HALF]))
        .expect("declared once");
    let sheet = "a {\n    select kind=mixer.dial\n    own size=20 sweep=$half\n}\n\
                 b {\n    select kind=mixer.dial\n    own sweep=20\n}\n";
    sheets(&mut app.ui, sheet).expect("a sheet that reads");
    let (one, other) = (Dial::default(), Dial::default());
    app.ui.build(app.root, 1, |children| {
        let written = |s: StyleBuilder| {
            s.own(DialLook::SWEEP, HALF)
                .hover(|s| s.own(DialLook::LIT, Color::WHITE))
                .checked(|s| s.own(DialLook::SIZE, 60.0))
        };
        children.add("one", one.element().style(written), |_| {});
        children.add("other", other.element(), |_| {});
    });
    app.frame();
    let of_the_sheet = DialLook {
        sweep: 20.0,
        size: 20.0,
        ..REST
    };
    assert_eq!(
        one.look(),
        DialLook {
            sweep: 135.0,
            ..of_the_sheet
        }
    );
    assert_eq!(other.look(), of_the_sheet);
    use uwui::host::Person as _;
    app.ui.pointer_moved(5.0, 5.0);
    let id = app.id("one");
    let state = app.ui.state(id).expect("there").checked(true);
    app.ui.set_state(id, state);
    app.frame();
    app.frame();
    let look = one.look();
    assert_eq!((look.lit, look.size), (Color::WHITE, 60.0));
    assert_eq!(app.ui.rect(id).expect("laid out").width, 60.0);
    assert_eq!(other.look(), of_the_sheet);
}

#[test]
fn a_color_of_its_own_moves_over_the_transition_and_a_number_changes_at_once() {
    let resting = "a {\n    select kind=mixer.dial\n    transition duration=(s)0.2 easing=Linear\n    \
                   own lit=\"#000000\"\n}\n";
    let checked = "b {\n    select kind=mixer.dial { states Checked; }\n    \
                   own lit=\"#ffffff\" sweep=10\n}\n";
    let mut app = styled(&format!("{resting}{checked}"));
    let dials: [Dial; 2] = Default::default();
    app.ui.build(app.root, 1, |children| {
        for (dial, key) in dials.iter().zip(["one", "two"]) {
            children.add(key, dial.element(), |_| {});
        }
    });
    app.frame();
    for key in ["one", "two"] {
        let id = app.id(key);
        let state = app.ui.state(id).expect("there").checked(true);
        app.ui.set_state(id, state);
    }
    assert!(app.frame().animating);
    assert_eq!(
        (dials[0].look().lit, dials[0].look().sweep),
        (Color::BLACK, 10.0)
    );
    let at = |ui: &mut Ui, millis| {
        let at = Instant::ZERO + Duration::from_millis(millis);
        ui.set_frame_shown(MAIN, FrameShown::simulated(at));
    };
    at(&mut app.ui, 100);
    app.frame();
    for dial in &dials {
        let grey = dial.look().lit.to_srgb()[0];
        assert!((grey - 0.5).abs() < 1e-3, "{grey}");
    }
    at(&mut app.ui, 250);
    assert!(!app.frame().animating);
    assert_eq!(dials[1].look().lit, Color::srgb8(255, 255, 255));
}

#[test]
fn two_that_go_to_one_color_from_two_show_each_its_own_way() {
    let sheet = "a {\n    select kind=mixer.dial\n    transition duration=(s)0.2 easing=Linear\n    \
                 own lit=\"#000000\"\n}\n";
    let mut app = styled(sheet);
    let dials: [Dial; 2] = Default::default();
    let give = |app: &mut App, lit: [Option<Color>; 2]| {
        app.built += 1;
        app.ui.build(app.root, app.built, |children| {
            for ((dial, key), lit) in dials.iter().zip(["one", "two"]).zip(lit) {
                let set = |s: StyleBuilder| match lit {
                    Some(lit) => s.own(DialLook::LIT, lit),
                    None => s,
                };
                children.add(key, dial.element().style(set), |_| {});
            }
        });
        app.frame();
    };
    give(&mut app, [Some(red()), Some(Color::srgb8(0, 0, 255))]);
    give(&mut app, [None, None]);
    let at = Instant::ZERO + Duration::from_millis(100);
    app.ui.set_frame_shown(MAIN, FrameShown::simulated(at));
    app.frame();
    let [one, two] = [0, 1].map(|at: usize| dials[at].look().lit.to_srgb());
    assert!(one[0] > 0.1 && one[2] == 0.0, "{one:?}");
    assert!(two[2] > 0.1 && two[0] == 0.0, "{two:?}");
}

#[test]
fn what_a_sheet_writes_wrongly_of_a_kind_is_refused_at_its_line() {
    let cases = [
        (
            "a {\n    select kind=mixer.dail\n    own sweep=1\n}\n",
            "app.style.kdl:2:12: no crate declares the kind `mixer.dail`\n  \
             fix: write `mixer.dial`, or give the kinds of its crate to `Ui::declare_kinds`, or to the look \
             of the host, before the sheet",
        ),
        (
            "a {\n    select { inside kind=synth.wheel; }\n}\n",
            "app.style.kdl:2:21: no crate declares the kind `synth.wheel`\n  \
             fix: give the kinds of its crate to `Ui::declare_kinds`, or to the look of the host, before the \
             sheet",
        ),
        (
            "a {\n    select kind=mixer.dial\n    own swep=1\n}\n",
            "app.style.kdl:3:9: `own` holds no `swep`\n  \
             fix: write `sweep`; what goes here is one of `sweep`, `lit`, `size`, `wait`, `in`",
        ),
        (
            "a {\n    select kind=mixer.dial\n    own lit=$wide\n}\n",
            "app.style.kdl:3:9: `$wide` is a length, where a color goes\n  \
             fix: name a color of the themes, or write one",
        ),
        (
            "a {\n    select kind=mixer.dial\n    own wait=120\n}\n",
            "app.style.kdl:3:9: the duration `120` without its unit\n  \
             fix: write `(ms)` before it for milliseconds, or `(s)` for seconds",
        ),
        (
            "a {\n    select kind=mixer.dial\n    own size=1 size=2\n}\n",
            "app.style.kdl:3:16: `size`, in `own`, is given twice, first at line 3\n  \
             fix: keep one of the two",
        ),
        (
            "a {\n    select kind=Slider\n    own sweep=1\n}\n",
            "app.style.kdl:3:5: a `Slider` has no property of its own\n  \
             fix: leave `own` out, or select the kind that has them",
        ),
        (
            "a {\n    select { classes dials; }\n    own sweep=1\n}\n",
            "app.style.kdl:3:5: `own` sets the properties that a kind has of its own, and this rule names no \
             kind\n  \
             fix: name the one that has them, `select kind=…`",
        ),
        (
            "a {\n    select kind=mixer.dial\n    control size=1\n}\n",
            "app.style.kdl:3:13: a `mixer.dial` never reads `control.size`, which its rule sets\n  \
             fix: leave it out, or select a kind that reads it",
        ),
        (
            "a {\n    select kind=mixer.dial { states Hovered; }\n    own lit=\"#ffffff\" size=40\n}\n",
            "app.style.kdl:3:23: a rule for the state `Hovered` sets `own.size`, which lays the element out: one \
             that shrinks under the pointer would leave it and come back without end\n  \
             fix: set it in a rule that names neither `Hovered` nor `Pressed`",
        ),
    ];
    let mut app = styled("");
    for (sheet, text) in cases {
        assert_eq!(
            sheets(&mut app.ui, sheet).expect_err(sheet),
            text,
            "{sheet}"
        );
    }
    // One of a value that no time holds, and one that is no number of a sheet.
    for wrong in [
        "wait=(s)1e30",
        "sweep=(px)3",
        "sweep=#nan",
        "wait=(ms)-1",
        "lit=red",
    ] {
        let sheet = format!("a {{\n    select kind=mixer.dial\n    own {wrong}\n}}\n");
        let refused = sheets(&mut app.ui, &sheet).expect_err(wrong);
        assert!(refused.starts_with("app.style.kdl:3:9: "), "{refused}");
    }
}

#[test]
fn two_kinds_of_one_name_are_refused_at_the_start() {
    let mut ui = Ui::new(Fonts::new());
    static KNOB: KindSpec = KindSpec::new("mixer.knob");
    let refused = ui
        .declare_kinds(&[&KNOB, &DIAL, &other::TWIN])
        .expect_err("two dials");
    assert!(matches!(
        refused,
        KindError::DeclaredTwice {
            name: "mixer.dial",
            ..
        }
    ));
    let told = refused.to_string();
    let place = format!("{}:", file!());
    assert!(told.starts_with(&place), "{told}");
    assert_eq!(told.matches(&place).count(), 2, "{told}");
    assert!(
        told.contains("the kind `mixer.dial` is declared already"),
        "{told}"
    );
    // None of the list is.
    let knob = "a {\n    select kind=mixer.knob\n}\n";
    assert!(sheets(&mut ui, knob).is_err());
    // Two made of one constant, which its place alone does not tell apart.
    const COPIED: KindSpec = KindSpec::new("mixer.copied");
    static PLAIN: KindSpec = COPIED;
    static PRESSED: KindSpec = COPIED.press();
    static SIZED: KindSpec = COPIED.reads(&[StyleLeaf::new("control.size")]);
    static WITH_ITS_OWN: KindSpec = COPIED.own::<DialLook>();
    for other in [&PRESSED, &SIZED, &WITH_ITS_OWN] {
        ui.declare_kinds(&[&PLAIN, other]).expect_err("two");
    }
    ui.declare_kinds(&[&DIAL, &DIAL]).expect("one kind");
    ui.declare_kinds(&[&DIAL]).expect("the same again");
    ui.declare_kinds(&[&other::TWIN]).expect_err("another");
}

#[test]
fn a_kind_takes_no_name_of_the_cores_nor_one_without_its_crates_prefix() {
    for name in [
        "mixer.knob",
        "m3e.FAB",
        "uwui-extra.color_wheel",
        "CheckBox",
    ] {
        assert_eq!(KindSpec::new(name).name(), name);
    }
    for name in [
        "Button",
        "Slider",
        "Knob",
        "",
        ".",
        "mixer.",
        ".knob",
        "a.b.c",
        "mixer.1st",
        "mix er.a",
        "é.a",
        "mixer/knob",
        "$a.b",
    ] {
        assert!(catch_unwind(|| KindSpec::new(name)).is_err(), "{name}");
    }
}

#[test]
fn a_kind_that_nobody_declared_is_reached_by_no_sheet_even_once_it_shows() {
    let mut app = App::of(other::Twin.into_element());
    let sheet = "a {\n    select kind=mixer.dial\n}\n";
    assert!(sheets(&mut app.ui, sheet).is_err());
    // The other of its name is: a rule reaches that one alone, and the program is told.
    app.ui.declare_kinds(&[&DIAL]).expect("one alone declared");
    let sheet = "a {\n    select kind=mixer.dial\n    paint opacity=0.5\n}\n";
    sheets(&mut app.ui, sheet).expect("a sheet that reads");
    app.frame();
    let opacity = app.ui.style(app.widget()).expect("a style").paint.opacity;
    assert_eq!(opacity, 1.0);
    let problems = app.problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("the kind `mixer.dial` has the name of the one at"),
        "{problems:?}"
    );
}

impl other::Twin {
    fn into_element(self) -> Element {
        Element::behaviour(self, |values| values)
    }
}

#[test]
fn what_code_sets_and_the_element_lacks_is_told_and_so_is_a_token_that_no_list_declares() {
    let mut app = styled("");
    let set = |s: StyleBuilder| s.own(DialLook::SWEEP, 1.0);
    let line = line!() + 1;
    app.give(Element::container().style(set));
    app.frame();
    assert_eq!(
        app.problems(),
        [format!(
            "{}:{line}:35: a `Container` has no property `sweep` of its own, which its style sets\n  \
             fix: set it on an element of the kind that has it, or leave it out",
            file!()
        )]
    );

    const GLOW: Token<Color> = Token::new("synth_glow", Fallback::Srgb(0x112233));
    #[derive(Properties)]
    struct WheelLook {
        #[property(token = GLOW)]
        glow: Color,
    }
    static WHEEL: KindSpec = KindSpec::new("synth.wheel").own::<WheelLook>();
    #[derive(Clone, Debug, PartialEq)]
    struct Wheel;
    impl Behaviour for Wheel {
        type State = ();
        const KIND: &'static KindSpec = &WHEEL;
        fn mount(&self, _: &mut MountCx<'_>) {}
        fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
            assert_eq!(cx.own::<WheelLook>().glow, Color::srgb8(0x11, 0x22, 0x33));
        }
        fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
    }
    let wheel = || Element::behaviour(Wheel, |values| values);
    let problems = App::of(wheel()).problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("no list declares the token `synth_glow`, a color"),
        "{problems:?}"
    );
    let mut app = App::empty();
    app.ui
        .declare_tokens(&Tokens::new(&[&GLOW]))
        .expect("declared once");
    app.give(wheel());
    app.frame();
    assert!(app.problems().is_empty(), "{:?}", app.problems());
    // The dial's first property leaves the wheel's first as it is, which the wheel asserts as it is drawn.
    app.give(wheel().style(set));
    app.frame();
    let problems = app.problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("a `synth.wheel` has no property `sweep` of its own"),
        "{problems:?}"
    );
}

#[test]
fn what_is_wrong_is_told_of_each_element_that_shares_its_style_with_one_before() {
    const GLOW: Token<Color> = Token::new("synth_glow", Fallback::Token(&CANVAS_TEXT));
    static LED: KindSpec = KindSpec::new("synth.led").reads(&[StyleLeaf::color("text", GLOW)]);
    #[derive(Clone, Debug, PartialEq)]
    struct Led;
    impl Behaviour for Led {
        type State = ();
        const KIND: &'static KindSpec = &LED;
        fn mount(&self, _: &mut MountCx<'_>) {}
        fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
        fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
    }
    // The defaults of a label and of the LED are alike.
    let app = App::viewed(|children| {
        children.add("label", Element::label(""), |_| {});
        children.add("led", Element::behaviour(Led, |values| values), |_| {});
    });
    let problems = app.problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("the token `synth_glow`"),
        "{problems:?}"
    );
    // Told once more in a person's root, of which an agent is told nothing.
    let mut app = App::of(Element::behaviour(Led, |values| values));
    assert_eq!(app.problems().len(), 1, "{:?}", app.problems());
    let root = app
        .ui
        .add_root("asked", RootSettings::on(MAIN).person(), |s| s);
    app.ui.view(root, |children| {
        children.add("led", Element::behaviour(Led, |values| values), |_| {});
    });
    app.frame();
    assert_eq!(app.problems().len(), 2, "{:?}", app.problems());

    let app = App::viewed(|children| {
        let one = Element::container().style(|s| s.own(DialLook::SWEEP, 1.0));
        let other = Element::container().style(|s| s.own(DialLook::SWEEP, 1.0));
        children.add("one", one, |_| {});
        children.add("other", other, |_| {});
    });
    assert_eq!(app.problems().len(), 2, "{:?}", app.problems());
}

#[test]
fn a_widget_measured_with_a_property_that_is_not_marked_fails_its_test() {
    #[derive(Properties)]
    struct BarLook {
        #[property(length, default = 100.0)]
        side: f32,
        #[property(length, lays_out, default = 10.0)]
        height: f32,
    }
    static BAR: KindSpec = KindSpec::new("mixer.bar").press().own::<BarLook>();
    #[derive(Clone, Debug, PartialEq)]
    struct Bar;
    impl Behaviour for Bar {
        type State = ();
        const KIND: &'static KindSpec = &BAR;
        fn mount(&self, _: &mut MountCx<'_>) {}
        fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
            let look = cx.own::<BarLook>();
            Measured::new([look.side, look.height])
        }
        fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}
        fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
    }
    let bar = |set: fn(StyleBuilder) -> StyleBuilder| {
        catch_unwind(AssertUnwindSafe(|| {
            App::of(Element::behaviour(Bar, |values| values).style(set));
        }))
    };
    bar(|s| s.own(BarLook::HEIGHT, 20.0)).expect("the one marked moves the box");
    // The hover is never there: what it writes is enough.
    let others: [fn(StyleBuilder) -> StyleBuilder; 3] = [
        |s| s.own(BarLook::SIDE, 20.0),
        |s| s.press(|s| s.own(BarLook::SIDE, 20.0)),
        |s| {
            s.hover(|s| s.own(BarLook::SIDE, 20.0))
                .press(|s| s.own(BarLook::SIDE, 100.0))
        },
    ];
    for other in others {
        let panicked = bar(other).expect_err("the other may not");
        let said = panicked.downcast_ref::<String>().expect("a text");
        assert!(
            said.contains("that is not marked `lays_out`") && said.contains("\n  fix: mark it"),
            "{said}"
        );
    }
}

#[test]
fn a_widget_finds_its_properties_before_the_first_frame_and_no_others() {
    let dial = Dial::default();
    let mut app = styled("");
    app.give(dial.element());
    let press = uwui::action::ActionKind::Press;
    let person = uwui::action::Origin::Person;
    let press = uwui::action::Action::new(Some(app.widget()), press, person);
    app.ui.act(press);
    assert_eq!(dial.look(), REST);

    #[derive(Clone, Debug, PartialEq)]
    struct Lost;
    static LOST: KindSpec = KindSpec::new("mixer.lost");
    impl Behaviour for Lost {
        type State = ();
        const KIND: &'static KindSpec = &LOST;
        fn mount(&self, _: &mut MountCx<'_>) {}
        fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
            cx.own::<DialLook>();
        }
        fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
    }
    let lost = || App::of(Element::behaviour(Lost, |values| values));
    let panicked = catch_unwind(AssertUnwindSafe(lost)).err().expect("no such");
    let said = panicked.downcast_ref::<String>().expect("a text");
    assert!(said.contains("which its kind does not name"), "{said}");
}

/// A generator of numbers that repeats from its seed: xorshift.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

/// What sets a property: its number, a value of a few.
type Set = Option<u8>;

/// A rule, or what code writes in one state: what it sets of `sweep` and of `size`.
#[derive(Clone, Copy, Debug)]
struct Written {
    /// None, checked, disabled.
    state: u8,
    sets: [Set; 2],
}

fn random(numbers: &mut Numbers, state: u8) -> Written {
    let mut set = || (numbers.below(2) == 0).then(|| numbers.below(5) as u8);
    Written {
        state,
        sets: [set(), set()],
    }
}

/// The value of each property, at rest where nothing sets it, by the mask order as `docs/rules/styles.md` words
/// it, each property followed alone.
fn model(rules: &[Written], code: &[Written; 3], holds: [bool; 3]) -> [f32; 2] {
    [0, 1].map(|property| {
        let mut value = [270.0, 30.0][property];
        let mut of_rules = rules.iter().filter(|rule| holds[usize::from(rule.state)]);
        let last = of_rules.rfind(|rule| rule.sets[property].is_some());
        if let Some(rule) = last {
            value = f32::from(rule.sets[property].expect("set"));
        }
        let by_a_state = last.is_some_and(|rule| rule.state != 0);
        for written in code {
            let masked = written.state == 0 && by_a_state;
            if let Some(set) = written.sets[property]
                && holds[usize::from(written.state)]
                && !masked
            {
                value = f32::from(set);
            }
        }
        value
    })
}

fn write<S: LaysOut>(mut s: StyleBuilder<S>, written: Written) -> StyleBuilder<S> {
    let [sweep, size] = written.sets;
    if let Some(sweep) = sweep {
        s = s.own(DialLook::SWEEP, f32::from(sweep));
    }
    if let Some(size) = size {
        s = s.own(DialLook::SIZE, f32::from(size));
    }
    s
}

#[test]
fn random_rules_and_code_set_the_properties_as_the_mask_order_says() {
    let mut numbers = Numbers(0x2545_f491_4f6c_dd1d);
    let (mut app, dial) = (styled(""), Dial::default());
    for case in 0..600 {
        let rules: Vec<Written> = (0..numbers.below(5))
            .map(|_| {
                let state = numbers.below(3) as u8;
                random(&mut numbers, state)
            })
            .collect();
        let code = [0, 1, 2].map(|state| random(&mut numbers, state));
        let mut sheet = String::new();
        for (at, rule) in rules.iter().enumerate() {
            let state =
                ["", " { states Checked; }", " { states Disabled; }"][usize::from(rule.state)];
            sheet += &format!("r{at} {{\n    select kind=mixer.dial{state}\n    own");
            for (name, set) in ["sweep", "size"].iter().zip(rule.sets) {
                sheet += &set.map_or_else(String::new, |set| format!(" {name}={set}"));
            }
            sheet += "\n}\n";
        }
        sheets(&mut app.ui, &sheet).unwrap_or_else(|why| panic!("{sheet}\n{why}"));
        app.give(dial.element().style(|s| {
            write(s, code[0])
                .checked(|s| write(s, code[1]))
                .disabled(|s| write(s, code[2]))
        }));
        let holds = [true, numbers.below(2) == 0, numbers.below(2) == 0];
        let id = app.widget();
        let mut state = app.ui.state(id).expect("there").checked(holds[1]);
        state.disabled = holds[2];
        app.ui.set_state(id, state);
        app.frame();
        let wanted = model(&rules, &code, holds);
        let look = dial.look();
        let given = [look.sweep, look.size];
        assert_eq!(given, wanted, "case {case}: {rules:?} {code:?} {holds:?}");
    }
}
