//! Which calls are made again: those that read what changed, and no other.

use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx,
    LayOut, Lent, MeaningCx, MeasureCx, Measured, MountCx, Properties, Refused, Room, World,
};
use uwui::color::Color;
use uwui::host::{Person as _, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui::preferences::Preferences;
use uwui::signals::Signal as Held;
use uwui::style::{Dimension, StyleBuilder};
use uwui::text::{TextBounds, literal};
use uwui::theme::{self, Fallback, Length, StyleSheet, Theme, Tokens};
use uwui::tree::{Element, LayoutDirection, Role, RootSettings};

use super::{App, Log, MAIN};

/// Something that a call reads.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fact {
    TextStyle,
    TextLook,
    Control,
    Icons,
    Own,
    Scale,
    Direction,
    Focused,
    FocusVisible,
    Hovered,
    Pressed,
    Disabled,
    Checked,
    Box,
    Signal,
    Token,
    LessMotion,
    Nothing,
}

use Fact::*;

const FACTS: [Fact; 18] = [
    TextStyle,
    TextLook,
    Control,
    Icons,
    Own,
    Scale,
    Direction,
    Focused,
    FocusVisible,
    Hovered,
    Pressed,
    Disabled,
    Checked,
    Box,
    Signal,
    Token,
    LessMotion,
    Nothing,
];

/// The calls that the interface makes again by itself.
const CALLS: [&str; 4] = ["measure", "laid_out", "draw", "meaning"];

/// A widget whose call `call` reads `fact`, the others nothing.
#[derive(Clone, Debug, PartialEq)]
struct Probe {
    log: Log,
    call: &'static str,
    fact: Fact,
    signal: Held<u32>,
    /// What the program describes.
    described: u32,
}

const GLOW: theme::Token<Color> = theme::Token::new("tried_glow", Fallback::Srgb(0x10_20_30));
const GAP: theme::Token<Length> = theme::Token::new("tried_gap", Fallback::Value(3.0));
const TOKENS: Tokens = Tokens::new(&[&GLOW, &GAP]);

static PROBE: KindSpec = KindSpec::new("tried.probe").press().own::<ProbeLook>();

#[derive(Properties)]
struct ProbeLook {
    #[property(number, default = 0.0)]
    turn: f32,
}

impl Probe {
    fn read(&self, call: &'static str, cx: &mut impl World) {
        self.log.note(call);
        if call != self.call {
            return;
        }
        match self.fact {
            TextStyle => drop(cx.text_style().clone()),
            TextLook => drop(cx.text_look().clone()),
            Control => drop(cx.control()),
            Icons => drop(cx.icons().clone()),
            Own => drop(cx.own::<ProbeLook>().turn),
            Scale => drop(cx.scale()),
            Direction => drop(cx.right_to_left()),
            Focused => drop(cx.focused()),
            FocusVisible => drop(cx.focus_visible()),
            Hovered => drop(cx.hovered()),
            Pressed => drop(cx.pressed()),
            Disabled => drop(cx.disabled()),
            Checked => drop(cx.checked()),
            Signal => drop(self.signal.get()),
            Token => drop(cx.token(&GLOW)),
            LessMotion => drop(cx.reduced_motion()),
            Box | Nothing => {}
        }
    }

    fn read_boxed(&self, call: &'static str, cx: &mut impl Boxed) {
        self.read(call, cx);
        if call == self.call && self.fact == Box {
            cx.size();
        }
    }
}

impl Behaviour for Probe {
    type State = u32;
    const KIND: &'static KindSpec = &PROBE;

    fn mount(&self, _: &mut MountCx<'_>) -> u32 {
        0
    }

    fn given(&self, state: &mut Lent<'_, u32>, _: &mut GivenCx<'_>) {
        // Read, never written.
        let _: u32 = **state;
        self.log.note("given");
    }

    fn measure(&self, _: &u32, _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        self.read("measure", cx);
        Measured::new([10.0, 10.0])
    }

    fn laid_out(&self, _: &mut Lent<'_, u32>, cx: &mut LaidCx<'_>) {
        self.read_boxed("laid_out", cx);
    }

    fn draw(&self, _: &u32, cx: &mut DrawCx<'_>) {
        self.read_boxed("draw", cx);
        cx.fill(uwui::Rect::new(0.0, 0.0, 5.0, 5.0), 0.0, Color::WHITE);
    }

    fn meaning(&self, _: &u32, cx: &mut MeaningCx<'_>) {
        self.read("meaning", cx);
        cx.role(Role::Button);
    }

    fn act(
        &self,
        state: &mut Lent<'_, u32>,
        _: &Act<'_>,
        _: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        **state += 1;
        Ok(())
    }
}

/// Something that happens to a widget, and what changes by it.
type Happens = (&'static str, fn(&mut App, &Probe), &'static [Fact]);

fn style(app: &mut App, probe: &Probe, write: impl FnOnce(StyleBuilder) -> StyleBuilder) {
    app.give(widget(probe).style(write));
}

fn widget(probe: &Probe) -> Element {
    // Of one width, so that no change of the others lays it out in another room.
    Element::behaviour(probe.clone(), |values| values).style(|s| {
        let sized = s.width(Dimension::Pixels(50.0));
        sized.height(Dimension::Pixels(40.0)).shrink(0.0)
    })
}

const HAPPENS: [Happens; 17] = [
    (
        "another size of text",
        |app, probe| style(app, probe, |s| s.font_size(20.0)),
        &[TextStyle, TextLook],
    ),
    (
        "another color of text",
        |app, probe| style(app, probe, |s| s.text_color(Color::BLACK)),
        &[TextLook],
    ),
    (
        "another control",
        |app, probe| style(app, probe, |s| s.control_size(33.0)),
        &[Control],
    ),
    (
        "other icons",
        |app, _| {
            let sheet =
                StyleSheet::from_text("icons", "everything { select; icons tick=\"x\"; }\n");
            app.ui.set_style(&[sheet], &[]).expect("a sheet");
        },
        &[Icons],
    ),
    (
        "a property of its own",
        |app, probe| style(app, probe, |s| s.own(ProbeLook::TURN, 7.0)),
        &[Own],
    ),
    (
        "another direction",
        |app, _| {
            let settings = RootSettings::on(MAIN).direction(LayoutDirection::RightToLeft);
            app.ui.set_root(app.root, settings);
        },
        &[Direction],
    ),
    (
        "the focus",
        |app, _| {
            let widget = app.widget();
            app.ui.set_focus(Some(widget));
        },
        &[Focused, FocusVisible],
    ),
    (
        "the pointer over it",
        |app, _| app.ui.pointer_moved(5.0, 5.0),
        &[Hovered],
    ),
    (
        "disabled",
        |app, _| {
            let widget = app.widget();
            let mut state = app.ui.state(widget).expect("there");
            state.disabled = true;
            app.ui.set_state(widget, state);
        },
        &[Disabled],
    ),
    (
        "checked",
        |app, _| {
            let widget = app.widget();
            let state = app.ui.state(widget).expect("there");
            app.ui.set_state(widget, state.checked(true));
        },
        &[Checked],
    ),
    (
        "a wider box",
        |app, probe| style(app, probe, |s| s.width(Dimension::Pixels(80.0))),
        &[Box],
    ),
    (
        "a theme that gives its token another value",
        |app, _| themed(app, "color {\n    tried_glow \"#ff0000\"\n}\n"),
        &[Token],
    ),
    (
        "a theme that gives another token another value",
        |app, _| themed(app, "length {\n    tried_gap 9\n}\n"),
        &[],
    ),
    (
        "less motion asked for",
        |app, _| {
            app.ui
                .set_preferences(Preferences::default().reduced_motion(true));
        },
        &[LessMotion],
    ),
    ("another signal", |_, probe| probe.signal.set(7), &[Signal]),
    (
        "a press",
        |app, _| {
            app.ui.pointer_moved(5.0, 5.0);
            app.ui
                .pointer_button(MouseButton::Left, ButtonState::Pressed);
        },
        &[Hovered, Pressed, Focused],
    ),
    (
        "another scale",
        |app, _| {
            let size = TargetSize::new([800, 600], 2.0).expect("a size");
            app.ui.set_target_size(MAIN, size);
        },
        &[Scale, Box],
    ),
];

/// A probe whose call `call` reads `fact`, and the interface that shows it, all of its calls made, and none
/// left to make.
fn shown(call: &'static str, fact: Fact) -> (App, Probe) {
    let mut app = App::empty();
    app.ui.declare_tokens(&TOKENS).expect("new names");
    let probe = app.ui.in_scope(|| Probe {
        log: Log::default(),
        call,
        fact,
        signal: Held::new(0),
        described: 0,
    });
    app.give(widget(&probe));
    app.frame();
    app.frame();
    app.ui.meaning_of(app.widget());
    probe.log.take();
    (app, probe)
}

/// The calls made again once `happens` did, the interface drawn and read.
fn made_again(app: &mut App, probe: &Probe, happens: impl FnOnce(&mut App, &Probe)) -> Vec<String> {
    // Not made beside, to be compared: these are not made again.
    app.ui.check_behaviours(false);
    happens(app, probe);
    app.frame();
    app.ui.meaning_of(app.widget());
    let mut made = probe.log.take();
    made.retain(|call| call != "given");
    // A measure, once for each room that it was asked in.
    made.dedup();
    app.ui.check_behaviours(true);
    app.frame();
    app.ui.meaning_of(app.widget());
    probe.log.take();
    made
}

#[test]
fn a_call_is_made_again_once_what_it_read_changed_and_no_other_is() {
    for call in CALLS {
        for fact in FACTS {
            if fact == Box && !["laid_out", "draw"].contains(&call) {
                // Neither has a box to read.
                continue;
            }
            for (what, happens, changes) in HAPPENS {
                let (mut app, probe) = shown(call, fact);
                let made = made_again(&mut app, &probe, happens);
                let expected = changes.contains(&fact);
                // Wider, or at another scale, it is measured in another room.
                let another_room = ["a wider box", "another scale"].contains(&what);
                let again: Vec<&str> = made
                    .iter()
                    .map(String::as_str)
                    .filter(|&made| {
                        !(made == "measure" && another_room && (call != "measure" || !expected))
                    })
                    .collect();
                if expected {
                    assert_eq!(again, [call], "`{call}` reads {fact:?}: {what}");
                } else {
                    assert!(
                        again.is_empty(),
                        "`{call}` reads {fact:?}: {what} made {again:?}"
                    );
                }
            }
        }
    }
}

/// Gives the interface the theme `text`, and no sheet.
fn themed(app: &mut App, text: &str) {
    let theme = Theme::from_text("tried.theme.kdl", text);
    app.ui.set_style(&[], &[theme]).expect("a theme");
}

#[test]
fn a_token_read_that_no_list_declared_is_told_where_it_is_read() {
    let mut app = App::empty();
    let probe = |call| Probe {
        log: Log::default(),
        call,
        fact: Token,
        signal: Held::new(0),
        described: 0,
    };
    for call in CALLS {
        let widget = app.ui.in_scope(|| widget(&probe(call)));
        app.give(widget);
        app.frame();
        app.ui.meaning_of(app.widget());
        app.frame();
    }
    let told: Vec<String> = app.ui.problems().map(ToString::to_string).collect();
    let [told] = &told[..] else {
        panic!("one token, told once: {told:?}");
    };
    // Whose path Windows writes with other bars.
    assert!(told.contains("reads.rs:"), "{told}");
    assert!(
        told.contains("no list declares the token `tried_glow`, a color: its fallback is taken"),
        "{told}"
    );
}

#[test]
fn a_font_registered_makes_every_call_again() {
    // Which text lacked it, no call can tell: it would show nothing for ever.
    let (mut app, probe) = shown("draw", Nothing);
    let mut made = made_again(&mut app, &probe, |app, _| {
        let path = format!(
            "{}/tests/fonts/NotoSansHebrew.ttf",
            env!("CARGO_MANIFEST_DIR")
        );
        let font = std::fs::read(path).expect("the tests' font");
        app.ui.fonts_mut().register(font).expect("a font");
    });
    made.sort();
    assert_eq!(made, ["draw", "laid_out", "meaning", "measure"]);
    let made = made_again(&mut app, &probe, |_, _| {});
    assert!(made.is_empty(), "{made:?}");
}

#[test]
fn what_the_program_describes_and_what_the_widget_writes_make_every_call_again() {
    let (mut app, probe) = shown("draw", Nothing);
    let described = Probe {
        described: 1,
        ..probe.clone()
    };
    let mut made = made_again(&mut app, &probe, |app, _| app.give(widget(&described)));
    made.sort();
    assert_eq!(made, ["draw", "laid_out", "meaning", "measure"]);
    // The same given again: `given` is made, which reads the state and writes nothing.
    let made = made_again(&mut app, &probe, |app, _| app.give(widget(&described)));
    assert!(made.is_empty(), "{made:?}");
    let mut made = made_again(&mut app, &probe, |app, _| {
        let press = uwui::action::ActionKind::Press;
        let person = uwui::action::Origin::Person;
        app.ui
            .act(uwui::action::Action::new(Some(app.widget()), press, person));
    });
    made.sort();
    assert_eq!(made, ["draw", "laid_out", "meaning", "measure"]);
}

#[test]
fn a_widget_that_only_moves_is_not_drawn_again() {
    let (mut app, probe) = shown("draw", Box);
    let before = app.ui.rect(app.widget()).expect("laid out");
    let padded = |app: &mut App, probe: &Probe| {
        style(app, probe, |s| s.margin(20.0));
    };
    let made = made_again(&mut app, &probe, padded);
    assert!(made.is_empty(), "{made:?}");
    let after = app.ui.rect(app.widget()).expect("laid out");
    assert_eq!((after.x, after.y), (before.x + 20.0, before.y + 20.0));
    // What it draws moved with it, and answers the pointer there.
    let (list, _) = app.ui.frame(MAIN);
    let drawn = format!("{:?}", list.items().next().expect("a square").primitive);
    assert!(drawn.contains("x: 20.0, y: 20.0"), "{drawn}");
}

#[test]
fn a_measure_that_gives_the_same_lays_nothing_out() {
    let (mut app, probe) = shown("measure", Signal);
    probe.log.take();
    app.ui.check_behaviours(false);
    probe.signal.set(1);
    let stats = app.frame();
    assert!(probe.log.take().contains(&"measure".to_owned()));
    assert_eq!((stats.layouts, stats.painted), (0, 0));
}

/// A widget that draws its text, whose length a signal gives, and one that reads one of two signals.
#[derive(Clone, Debug, PartialEq)]
struct Text {
    log: Log,
    first: Held<bool>,
    texts: [Held<String>; 2],
}

static TEXT: KindSpec = KindSpec::new("tried.text");

impl Text {
    fn text(&self) -> String {
        self.texts[usize::from(!self.first.get())].get()
    }
}

impl Behaviour for Text {
    type State = ();
    const KIND: &'static KindSpec = &TEXT;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn measure(&self, (): &(), _: Room, cx: &mut MeasureCx<'_>) -> Measured {
        let layout = cx.lay_out_own(&literal(self.text()), TextBounds::default());
        Measured::new([layout.width(), layout.height()])
    }

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        self.log.note("draw");
        let layout = cx.lay_out_own(&literal(self.text()), TextBounds::default());
        cx.text([0.0, 0.0], layout, Color::WHITE);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Label);
        cx.name(&literal(self.text()));
    }
}

#[test]
fn a_call_follows_the_signals_that_it_read_last_and_no_other() {
    let mut app = App::empty();
    let text = app.ui.in_scope(|| Text {
        log: Log::default(),
        first: Held::new(true),
        texts: ["one", "a longer one"].map(|text| Held::new(text.to_owned())),
    });
    let fonts = |s: StyleBuilder| {
        s.fonts(vec!["Noto Sans".to_owned()])
            .align_self(Some(uwui::style::Align::Start))
    };
    app.give(Element::behaviour(text.clone(), |values| values).style(fonts));
    app.frame();
    app.ui.check_behaviours(false);
    text.log.take();
    let width = |app: &App| app.ui.rect(app.widget()).expect("laid out").width;
    let name = |app: &App| app.ui.meaning_of(app.widget()).expect("a label").name;
    let short = width(&app);
    assert_eq!(name(&app), "one");
    // The one that it did not read.
    text.texts[1].set("another".to_owned());
    assert!(!app.ui.needs_frame(MAIN));
    app.frame();
    assert!(text.log.take().is_empty());
    text.first.set(false);
    assert!(app.ui.needs_frame(MAIN));
    app.frame();
    assert_eq!(
        (text.log.take().len(), name(&app)),
        (1, "another".to_owned())
    );
    assert!(width(&app) > short, "it is laid out again");
    // The one that it no longer reads.
    text.texts[0].set("gone".to_owned());
    app.frame();
    assert!(text.log.take().is_empty());
    text.texts[1].set("read".to_owned());
    app.frame();
    assert_eq!((text.log.take().len(), name(&app)), (1, "read".to_owned()));
    // Once it went, nothing follows them.
    app.give(Element::container());
    app.frame();
    text.texts[1].set("nobody's".to_owned());
    text.first.set(true);
    assert!(!app.ui.needs_frame(MAIN));
}

#[test]
fn a_widget_hidden_is_not_called_and_shows_what_changed_meanwhile() {
    let (mut app, probe) = shown("draw", Signal);
    let hidden = |s: StyleBuilder| s.display(uwui::style::Display::None);
    app.give(widget(&probe).style(hidden));
    app.frame();
    probe.log.take();
    probe.signal.set(3);
    app.frame();
    assert!(!probe.log.take().contains(&"draw".to_owned()));
    app.give(widget(&probe));
    app.frame();
    assert!(probe.log.take().contains(&"draw".to_owned()));
}

#[test]
fn a_widget_that_lies_in_one_hidden_is_told_no_box() {
    let (mut app, probe) = shown("draw", Nothing);
    let held = |shows: bool| {
        Element::container().style(move |s| {
            s.display(if shows {
                uwui::style::Display::Flex
            } else {
                uwui::style::Display::None
            })
        })
    };
    let build = |app: &mut App, shows, revision| {
        probe.log.take();
        app.ui.build(app.root, revision, |children| {
            children.add("held", held(shows), |children| {
                children.add("widget", widget(&probe), |_| {});
            });
        });
        app.frame();
        let mut calls = probe.log.take();
        calls.retain(|call| call == "laid_out" || call == "draw");
        // The check makes each again.
        calls.dedup();
        calls
    };
    assert!(build(&mut app, false, 100).is_empty());
    assert_eq!(build(&mut app, true, 101), ["laid_out", "draw"]);
}

/// A widget whose name tells the direction, as wide as what holds it.
#[derive(Clone, Debug, PartialEq)]
struct Told;

static TOLD: KindSpec = KindSpec::new("tried.told");

impl Behaviour for Told {
    type State = ();
    const KIND: &'static KindSpec = &TOLD;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), _: &mut DrawCx<'_>) {}

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(Role::Label);
        let name = if cx.right_to_left() { "right" } else { "left" };
        cx.name(&literal(name));
    }
}

#[test]
fn a_reader_is_told_of_a_name_that_follows_the_direction() {
    // As wide as its root, it lies at the same place in either direction.
    let wide = |s: StyleBuilder| {
        s.width(Dimension::Pixels(400.0))
            .height(Dimension::Pixels(20.0))
    };
    let mut app = App::of(Element::behaviour(Told, |values| values).style(wide));
    // Else the check would ask what it means, and find that it changed.
    app.ui.check_behaviours(false);
    let reader = app.ui.add_meaning_reader(MAIN).expect("a reader");
    app.ui.take_meaning_changes(reader, false);
    app.frame();
    app.ui.take_meaning_changes(reader, false);
    let settings = RootSettings::on(MAIN).direction(LayoutDirection::RightToLeft);
    app.ui.set_root(app.root, settings);
    app.frame();
    let changes = app.ui.take_meaning_changes(reader, false).expect("changes");
    let named = changes
        .nodes
        .iter()
        .any(|node| node.meaning.name == "right");
    assert!(named, "{changes:?}");
}

/// A widget that draws what a cell holds, which nothing tells of.
#[derive(Clone, Debug)]
struct Sly(std::rc::Rc<std::cell::Cell<f32>>);

impl PartialEq for Sly {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

static SLY: KindSpec = KindSpec::new("tried.sly");

impl Behaviour for Sly {
    type State = ();
    const KIND: &'static KindSpec = &SLY;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        cx.fill(
            uwui::Rect::new(0.0, 0.0, self.0.get(), 5.0),
            0.0,
            Color::WHITE,
        );
    }

    fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
}

#[test]
#[should_panic(expected = "draws something else once asked again")]
fn a_widget_that_reads_what_tells_nothing_is_found_by_the_check() {
    let cell = std::rc::Rc::new(std::cell::Cell::new(1.0));
    let mut app = App::of(Element::behaviour(
        Sly(std::rc::Rc::clone(&cell)),
        |values| values,
    ));
    cell.set(2.0);
    app.frame();
}

/// A widget that keeps the width of its box, that grows by a signal in the least room alone, and that means
/// something by another.
#[derive(Clone, Debug, PartialEq)]
struct Shy {
    log: Log,
    least: Held<f32>,
    means: Held<bool>,
}

static SHY: KindSpec = KindSpec::new("tried.shy").sets_value();

impl Behaviour for Shy {
    /// The width of its box, and the text that it was given.
    type State = (f32, String);
    const KIND: &'static KindSpec = &SHY;

    fn mount(&self, _: &mut MountCx<'_>) -> (f32, String) {
        (0.0, String::new())
    }

    fn measure(&self, _: &(f32, String), room: Room, _: &mut MeasureCx<'_>) -> Measured {
        let width = match room {
            Room::Width(width) => width,
            Room::Least => self.least.get(),
            _ => 1000.0,
        };
        Measured::new([width, 10.0])
    }

    fn laid_out(&self, state: &mut Lent<'_, (f32, String)>, cx: &mut LaidCx<'_>) {
        self.log.note("laid_out");
        state.0 = cx.size()[0];
    }

    fn draw(&self, (width, _): &(f32, String), cx: &mut DrawCx<'_>) {
        cx.fill(uwui::Rect::new(0.0, 0.0, *width, 5.0), 0.0, Color::WHITE);
    }

    fn meaning(&self, (_, text): &(f32, String), cx: &mut MeaningCx<'_>) {
        if self.means.get() {
            cx.role(Role::Label);
            cx.name(&literal(text.clone()));
        }
    }

    fn act(
        &self,
        state: &mut Lent<'_, (f32, String)>,
        act: &Act<'_>,
        _: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let Act::SetValue(text) = act else {
            return Err(Refused::Unknown);
        };
        state.1 = (*text).to_owned();
        Ok(())
    }
}

fn shy() -> (App, Shy) {
    let mut app = App::empty();
    let shy = app.ui.in_scope(|| Shy {
        log: Log::default(),
        least: Held::new(30.0),
        means: Held::new(true),
    });
    app.give(Element::behaviour(shy.clone(), |values| values));
    app.frame();
    app.frame();
    (app, shy)
}

#[test]
fn a_widget_that_keeps_its_box_is_told_it_once() {
    let (mut app, shy) = shy();
    assert_eq!(shy.log.take(), ["laid_out"]);
    assert!(!app.ui.needs_frame(MAIN), "it rests");
    // Something else changed.
    app.ui.pointer_moved(5.0, 5.0);
    app.frame();
    assert!(shy.log.take().is_empty());
}

#[test]
fn a_measure_given_up_for_others_is_still_counted_on_by_the_layout() {
    let (mut app, shy) = shy();
    let widen = |app: &mut App, width: u32| {
        let size = TargetSize::new([width, 300], 1.0).expect("a size");
        app.ui.set_target_size(MAIN, size);
        app.frame();
    };
    // No narrower than its least room.
    widen(&mut app, 20);
    assert_eq!(app.ui.rect(app.widget()).expect("laid out").width, 30.0);
    for width in 1..10 {
        widen(&mut app, 100 * width);
    }
    shy.least.set(60.0);
    app.frame();
    widen(&mut app, 20);
    assert_eq!(app.ui.rect(app.widget()).expect("laid out").width, 60.0);
}

#[test]
fn what_a_widget_means_is_told_to_who_reads_it() {
    let (mut app, shy) = shy();
    let reader = app.ui.add_meaning_reader(MAIN).expect("a reader");
    let changes = |app: &mut App| {
        app.ui
            .take_meaning_changes(reader, false)
            .expect("a reader")
    };
    changes(&mut app);
    let widget = app.widget();
    // Before any frame: a reader asks when it will.
    assert!(app.ui.set_value(widget, "now"));
    assert!(app.ui.needs_frame(MAIN));
    let told = changes(&mut app).nodes;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].meaning.name, "now");
    app.frame();
    // It means nothing any more, then something again: what it lies in has it no more, then has it.
    for (means, expected) in [(false, 0), (true, 1)] {
        shy.means.set(means);
        app.frame();
        let told = changes(&mut app);
        assert_eq!(
            told.top.map(|top| top.len()),
            Some(expected),
            "means {means}"
        );
    }
}

/// A mark at the place that a signal says, as what plays under a song.
#[derive(Clone, Debug, PartialEq)]
struct Indicator(Held<f32>);

static INDICATOR: KindSpec = KindSpec::new("tried.indicator");

impl Behaviour for Indicator {
    type State = ();
    const KIND: &'static KindSpec = &INDICATOR;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let mark = uwui::Rect::new(self.0.get(), 0.0, 2.0, 10.0);
        cx.fill(mark, 0.0, Color::WHITE);
    }

    fn meaning(&self, (): &(), _: &mut MeaningCx<'_>) {}
}

#[test]
fn an_indicator_that_moves_draws_one_element_and_sends_what_shows() {
    let sized = |s: StyleBuilder| {
        s.width(Dimension::Pixels(100.0))
            .height(Dimension::Pixels(10.0))
            .shrink(0.0)
    };
    let mut app = App::empty();
    let at = app.ui.in_scope(|| Held::new(0.0));
    app.ui.view(app.root, |children| {
        let indicator = Element::behaviour(Indicator(at), |values| values);
        children.add("indicator", indicator.style(sized), |_| {});
        let panel = Element::scroll().style(|s| {
            s.direction(uwui::style::FlexDirection::Column)
                .width(Dimension::Pixels(100.0))
                .height(Dimension::Pixels(100.0))
        });
        children.add("panel", panel, |rows| {
            for row in 0..200_u64 {
                let row_of = Element::container().style(|s| sized(s).background(Color::BLACK));
                rows.add(row, row_of, |_| {});
            }
        });
    });
    app.frame();
    app.frame();
    for place in [1.0, 2.0, 3.0] {
        at.set(place);
        let (list, stats) = app.ui.frame(MAIN);
        assert_eq!((stats.painted, stats.layouts, stats.styled), (1, 0, 0));
        let items: Vec<_> = list.items().collect();
        assert!(items.len() < 20, "{} items sent of 200 rows", items.len());
        let mark = |item: &uwui::display::DisplayItem<'_>| match &item.primitive {
            uwui::display::Primitive::Box(drawn) if drawn.rect.width == 2.0 => Some(drawn.rect.x),
            _ => None,
        };
        let marks: Vec<f32> = items.iter().filter_map(mark).collect();
        assert_eq!(marks, [place]);
    }
}

/// A widget that takes a signal's value as it is told its box, and tells it as a key goes down.
#[derive(Clone, Debug, PartialEq)]
struct Settles(Held<f32>);

static SETTLES: KindSpec = KindSpec::new("tried.settles").focus();

impl Behaviour for Settles {
    type State = f32;
    const KIND: &'static KindSpec = &SETTLES;

    fn mount(&self, _: &mut MountCx<'_>) -> f32 {
        0.0
    }

    fn laid_out(&self, held: &mut Lent<'_, f32>, _: &mut LaidCx<'_>) {
        **held = self.0.get();
    }

    fn draw(&self, _: &f32, _: &mut DrawCx<'_>) {}

    fn meaning(&self, _: &f32, _: &mut MeaningCx<'_>) {}

    fn input(&self, held: &mut Lent<'_, f32>, _: &Event<'_>, cx: &mut InputCx<'_>) -> Handled {
        cx.changed(FieldValue::Number(f64::from(**held)));
        Handled::Yes
    }
}

#[test]
fn an_input_finds_a_state_that_followed_a_signal_without_a_frame_between() {
    let mut app = App::empty();
    let signal = app.ui.in_scope(|| Held::new(1.0));
    app.give(Element::behaviour(Settles(signal), |values| values));
    app.frame();
    app.ui.set_focus(Some(app.widget()));
    signal.set(2.0);
    // As a host does between two events.
    app.ui.settle();
    app.ui.key(&KeyEvent::new(
        KeyCode::Unidentified,
        Key::Named(NamedKey::ArrowUp),
        ButtonState::Pressed,
    ));
    assert_eq!(app.told(), ["changed 2 by Person"]);
}
