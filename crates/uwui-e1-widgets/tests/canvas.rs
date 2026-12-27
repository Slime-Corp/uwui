//! A timeline whose clips are elements, and a knob, written out of uwui: what a screen reader and an
//! agent reach of them, what a sheet sets of them, and a clip dragged while its box moves.

use std::rc::Rc;
use std::task::Waker;

use slime_color::LinearColor;
use slime_input::{ButtonState, MouseButton};
use uwui::Rect;
use uwui::action::{ActionKind, FieldValue, Origin};
use uwui::behaviour::{Behaviour, Boxed, DrawCx, KindSpec, MeaningCx, MountCx, World};
use uwui::display::Primitive;
use uwui::host::{Person, TargetId, TargetSize};
use uwui::signals::{self, Signal, Signals};
use uwui::style::{Dimension, FlexDirection, StyleBuilder};
use uwui::text::Fonts;
use uwui::theme::{StyleSheet, Theme};
use uwui::time::Instant;
use uwui::tree::{Element, ElementAction, ElementId, Key, RootSettings, Ui, ValueRange};
use uwui_accesskit::ScreenReaderTree;
use uwui_accesskit::accesskit::{
    Action as AccessAction, ActionData, ActionRequest, Node, NodeId, Role, TreeId, TreeUpdate,
};
use uwui_agent::interface::{Action as AgentAction, Request};
use uwui_agent::page::Page;
use uwui_e1_widgets::knob::{self, Knob};
use uwui_e1_widgets::timeline::{self, Clip, Placed, Timeline};

const MAIN: TargetId = TargetId::MAIN;
const AGENT: Origin = Origin::Agent(7);
/// How wide a beat is, and how tall a track, in logical pixels.
const BEAT: f32 = 20.0;
const TRACK: f32 = 30.0;

/// A song: its clips, four beats each, eight a track.
struct App {
    ui: Ui,
    root: ElementId,
    clips: Vec<Placed>,
    revision: u64,
}

impl App {
    fn new() -> Self {
        let mut ui = Ui::new(Fonts::new());
        ui.check_frames(true);
        ui.declare_kinds(&timeline::kinds()).expect("two names");
        ui.declare_kinds(&[knob::kind()]).expect("another");
        // Declared again, by another crate that uses it: once.
        ui.declare_kinds(&[knob::kind()]).expect("the same");
        ui.set_target_size(MAIN, TargetSize::new([600, 400], 1.0).expect("a size"));
        let root = ui.add_root("main", RootSettings::on(MAIN), |s| s);
        let clips = (0..80).map(|at| Placed {
            key: Key::from(format!("c{at}")),
            track: at / 8,
            start: f64::from(at % 8) * 10.0,
            // The last one is long, so that those before it in time may end before the view.
            length: if at == 79 { 12.0 } else { 4.0 },
        });
        let mut app = Self {
            ui,
            root,
            clips: clips.collect(),
            revision: 0,
        };
        app.changed();
        app
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.frames();
    }

    fn build(&mut self) {
        let clips: Rc<[Placed]> = self.clips.iter().cloned().collect();
        self.ui.build(self.root, self.revision, |children| {
            let knob = Knob {
                name: "Gain".to_owned(),
                value: 5.0,
                range: ValueRange {
                    min: 0.0,
                    max: 10.0,
                    step: 1.0,
                },
            };
            children.add("knob", Element::from(knob), |_| {});
            let song = Timeline {
                name: "Song".to_owned(),
                clips: Rc::clone(&clips),
                tracks: 10,
                track: TRACK,
                beat: BEAT,
            };
            let song = Element::from(song).style(|s| {
                s.width(Dimension::Pixels(400.0))
                    .height(Dimension::Pixels(150.0))
                    .shrink(0.0)
            });
            children.add("song", song, |rows| {
                for key in rows.wanted() {
                    let Some(placed) = clips.iter().find(|clip| clip.key == key) else {
                        continue;
                    };
                    let clip = Clip {
                        name: format!("Clip {key}"),
                        start: placed.start,
                        length: placed.length,
                        beat: BEAT,
                    };
                    rows.add(key, Element::from(clip), |_| {});
                }
            });
        });
    }

    fn frames(&mut self) {
        for _ in 0..4 {
            self.build();
            self.ui.frame(MAIN);
            if !self.ui.needs_frame(MAIN) {
                return;
            }
        }
        panic!("it settles");
    }

    fn id(&self, path: &str) -> ElementId {
        let path = format!("main/{path}");
        self.ui.element_by_path(&path).expect("there")
    }

    fn rect(&self, path: &str) -> Rect {
        self.ui.rect(self.id(path)).expect("laid out")
    }

    /// The program moves the clips that it is told to; gives who asked, and where to.
    fn listens(&mut self) -> Vec<(String, Origin, f64)> {
        let mut told = Vec::new();
        for action in self.ui.take_actions() {
            let (ActionKind::Changed(value) | ActionKind::Committed(value)) = &action.kind else {
                continue;
            };
            let (Some(element), FieldValue::Number(start)) = (action.element, value) else {
                continue;
            };
            let key = self.ui.path(element).expect("there").pop().expect("a key");
            let clip = self.clips.iter_mut().find(|clip| clip.key == key);
            clip.expect("a clip").start = *start;
            told.push((key.to_string(), action.origin, *start));
        }
        self.revision += 1;
        told
    }

    fn boxes(&mut self, path: &str) -> Vec<(Rect, LinearColor)> {
        let within = self.rect(path);
        let (list, _) = self.ui.frame(MAIN);
        let boxes = list
            .items()
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Box(drawn) => Some((drawn.rect, drawn.fill)),
                _ => None,
            });
        boxes
            .filter(|(rect, _)| {
                rect.x >= within.x
                    && rect.y >= within.y
                    && rect.x + rect.width <= within.x + within.width
                    && rect.y + rect.height <= within.y + within.height
            })
            .collect()
    }
}

#[test]
fn only_the_clips_in_view_are_built_along_both_axes() {
    let mut app = App::new();
    let song = app.id("song");
    let keys = |app: &App| -> Vec<String> {
        let children = app.ui.children(song).iter();
        children
            .map(|&id| app.ui.path(id).expect("there")[1].to_string())
            .collect()
    };
    // 20 beats by 5 tracks: two clips of each.
    let mut shown = keys(&app);
    shown.sort();
    let wanted = [
        "c0", "c1", "c16", "c17", "c24", "c25", "c32", "c33", "c8", "c9",
    ];
    assert_eq!(shown, wanted);
    app.ui.scroll_to(song, [410.0, 90.0]);
    app.frames();
    let clip = app.rect("song/c26");
    let at = app.rect("song");
    assert_eq!([clip.x - at.x, clip.y - at.y], [400.0 - 410.0, 0.0]);
    assert_eq!([clip.width, clip.height], [80.0, 30.0]);
    // c25 ended before the view, though the longest that starts with it would not have.
    let shown = keys(&app);
    assert!(
        shown
            .iter()
            .all(|key| !["c0", "c25"].contains(&key.as_str())),
        "{shown:?}"
    );
}

/// The nodes of the whole tree that a screen reader reads.
fn read(app: &mut App, tree: &mut ScreenReaderTree) -> Vec<(NodeId, Node)> {
    tree.tree_requested();
    let update: TreeUpdate = tree
        .update(Some(&mut app.ui), true, || Node::new(Role::Window))
        .expect("asked");
    update.nodes
}

#[test]
fn a_screen_reader_reaches_a_clip_and_its_actions() {
    let mut app = App::new();
    let mut tree = ScreenReaderTree::new(MAIN);
    let nodes = read(&mut app, &mut tree);
    let named = |name: &str| {
        let found = nodes.iter().find(|(_, node)| node.label() == Some(name));
        found.unwrap_or_else(|| panic!("no {name}"))
    };
    let (_, song) = named("Song");
    assert_eq!(song.role(), Role::List);
    assert_eq!(song.children().len(), 10, "the clips in view");
    let (clip, node) = named("Clip c1");
    assert!(song.children().contains(clip));
    assert_eq!(node.role(), Role::ListItem);
    assert_eq!(node.value(), Some("beat 10, 4 long"));
    let actions: Vec<&str> = node
        .custom_actions()
        .iter()
        .map(|action| &*action.description)
        .collect();
    assert_eq!(actions, ["earlier", "later", "remove"]);
    let request = ActionRequest {
        action: AccessAction::CustomAction,
        target_tree: TreeId::ROOT,
        target_node: *clip,
        data: Some(ActionData::CustomAction(1)),
    };
    tree.act(&mut app.ui, &request);
    assert_eq!(app.listens(), [("c1".to_owned(), Origin::Person, 11.0)]);
    app.frames();
    let nodes = read(&mut app, &mut tree);
    let clip = nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Clip c1"));
    assert_eq!(clip.expect("there").1.value(), Some("beat 11, 4 long"));
}

#[test]
fn an_agent_reaches_a_clips_actions_but_the_persons() {
    let mut app = App::new();
    let ask = |app: &mut App, name: &str| {
        let request = Request::Act {
            element: "main/song/c9".to_owned(),
            action: AgentAction::Own {
                name: name.to_owned(),
            },
        };
        uwui::agents::answer(&mut app.ui, &request, 7, Page::new(100, 1 << 20), || false)
    };
    ask(&mut app, "later").expect("done");
    assert_eq!(app.listens(), [("c9".to_owned(), AGENT, 11.0)]);
    app.frames();
    for (name, why) in [("remove", "ThePersons"), ("louder", "Unknown")] {
        let refused = ask(&mut app, name).expect_err("not an agent's");
        assert!(format!("{refused:?}").contains(why), "{refused:?}");
        assert!(app.ui.take_actions().is_empty());
    }
    // What it reads tells which.
    let shown = Request::Elements {
        name: "Clip c9".to_owned(),
        role: String::new(),
        cursor: None,
        limit: None,
        bytes: None,
    };
    let page = Page::new(100, 1 << 20);
    let answer = uwui::agents::answer(&mut app.ui, &shown, 7, page, || false);
    let said = format!("{:?}", answer.expect("read"));
    assert!(said.contains("later") && !said.contains("remove"), "{said}");
}

#[test]
fn a_clip_dragged_follows_the_pointer_though_its_box_moves_and_leaves_the_view() {
    let mut app = App::new();
    let clip = app.id("song/c1");
    let Rect { x, y, .. } = app.rect("song/c1");
    app.ui.pointer_moved(x + 10.0, y + 10.0);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    // Each move told and shown before the next, then two before a frame, then one built and not yet
    // laid out: the clip lies under the pointer as it was grabbed each time.
    app.ui.pointer_moved(x + 50.0, y + 10.0);
    assert_eq!(app.listens(), [("c1".to_owned(), Origin::Person, 12.0)]);
    app.frames();
    assert_eq!(app.rect("song/c1").x, x + 40.0);
    app.ui.pointer_moved(x + 70.0, y + 10.0);
    app.ui.pointer_moved(x + 90.0, y + 10.0);
    app.listens();
    app.build();
    app.ui.pointer_moved(x + 110.0, y + 10.0);
    assert_eq!(app.listens(), [("c1".to_owned(), Origin::Person, 15.0)]);
    app.frames();
    assert_eq!(app.rect("song/c1").x, x + 100.0);
    // Scrolled out of view, it is held; the pointer lets go of the same element.
    let song = app.id("song");
    app.ui.scroll_to(song, [1200.0, 0.0]);
    app.frames();
    assert_eq!(app.id("song/c1"), clip);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Released);
    assert_eq!(app.listens(), [("c1".to_owned(), Origin::Person, 15.0)]);
    app.ui.set_focus(None);
    app.frames();
    assert!(app.ui.element_by_path("main/song/c1").is_none(), "let go");
}

const THEME: &str = "color {\n    warm \"#ff0000\"\n}\n";

/// `app` styled by `sheet` over [`THEME`].
fn styled(app: &mut App, sheet: &str) -> Result<(), String> {
    let sheets = [StyleSheet::from_text("a.style.kdl", sheet)];
    let themes = [Theme::from_text("a.theme.kdl", THEME)];
    let done = app.ui.set_style(&sheets, &themes);
    app.frames();
    done.map_err(|errors| errors.to_string())
}

const RED: LinearColor = LinearColor::rgba(1.0, 0.0, 0.0, 1.0);

#[test]
fn a_sheet_sets_a_foreign_kinds_own_properties() {
    let mut app = App::new();
    let before = app.boxes("knob");
    styled(
        &mut app,
        "turned {\n    select kind=\"e1.knob\"\n    own sweep=180 lit=$warm\n}\n\
         clips {\n    select kind=\"e1.clip\" key=c1\n    own face=$warm\n}\n",
    )
    .expect("taken");
    let after = app.boxes("knob");
    assert_eq!(before.len(), after.len());
    // The first mark, at the start of the sweep, moved up with it, and is lit in the theme's color.
    assert!(after[0].0.y < before[0].0.y - 1.0, "{before:?} {after:?}");
    assert_eq!(after[0].1, RED);
    // The clip chosen by its key, and no other.
    assert_eq!(app.boxes("song/c1")[0].1, RED);
    assert_ne!(app.boxes("song/c0")[0].1, RED);
    // The rule gone, their own values are back.
    styled(&mut app, "").expect("taken");
    assert_eq!(app.boxes("knob")[0].0, before[0].0);
    // One that it is measured with: it is laid out again.
    let side = app.rect("knob").width;
    styled(
        &mut app,
        "a {\n    select kind=\"e1.knob\"\n    own size=3\n}\n",
    )
    .expect("taken");
    assert_eq!(app.rect("knob").width, side * 1.5);
}

#[test]
fn a_rule_for_a_foreign_kind_styles_no_other_and_a_theme_reaches_its_properties() {
    let mut app = App::new();
    let filled = "a {\n    select kind=\"e1.knob\"\n    paint background=$warm\n}\n";
    styled(&mut app, filled).expect("taken");
    assert_eq!(app.boxes("knob")[0].1, RED);
    assert!(app.boxes("song").iter().all(|(_, fill)| *fill != RED));
    // The color of a clip is the look's accent, which a theme sets.
    let accent = [Theme::from_text(
        "a.theme.kdl",
        "color {\n    accent \"#ff0000\"\n}\n",
    )];
    app.ui.set_style(&[], &accent).expect("taken");
    app.frames();
    assert_eq!(app.boxes("song/c0")[0].1, RED);
}

#[test]
fn a_clip_removed_while_the_person_drags_it_stays_until_they_let_go() {
    let mut app = App::new();
    let clip = app.id("song/c1");
    let at = app.rect("song/c1");
    app.ui.pointer_moved(at.x + 10.0, at.y + 10.0);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    app.clips.remove(1);
    app.changed();
    assert_eq!(app.id("song/c1"), clip);
    assert_eq!(app.rect("song/c1"), at);
    assert!(app.ui.is_gone(clip));
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Released);
    app.ui.set_focus(None);
    app.frames();
    assert!(app.ui.element_by_path("main/song/c1").is_none());
}

#[test]
fn a_sheet_replaces_a_part_and_never_adds_to_it() {
    let mut app = App::new();
    let before = app.boxes("knob");
    styled(
        &mut app,
        "needle {\n    select kind=\"e1.knob\" part=needle\n    paint background=$warm {\n        \
         radii 1 1 1 1\n    }\n}\n\
         held {\n    select kind=\"e1.knob\" part=needle { states Focused; }\n    \
         paint border=$warm border_width=2\n}\n",
    )
    .expect("taken");
    let after = app.boxes("knob");
    assert_eq!(
        before.len(),
        after.len(),
        "in place of its own, not over it"
    );
    let (needle, own) = (after.last().expect("drawn"), before.last().expect("drawn"));
    // Where the knob says, as the sheet says.
    assert_eq!((needle.0, needle.1), (own.0, RED));
    // A state of the knob reaches its part.
    app.ui.set_focus(Some(app.id("knob")));
    let (list, _) = app.ui.frame(MAIN);
    let bordered = list
        .items()
        .iter()
        .any(|item| matches!(&item.primitive, Primitive::Box(drawn) if drawn.border_width == 2.0));
    assert!(bordered);
}

#[test]
fn a_sheet_that_names_what_no_crate_declares_is_refused_at_its_line() {
    for (sheet, why) in [
        (
            "a {\n    select kind=\"e1.dial\"\n}\n",
            "no crate declares the kind `e1.dial`",
        ),
        (
            "a {\n    select kind=\"e1.knob\"\n    own swep=1\n}\n",
            "`swep` is none of what `own` holds: `sweep`, `lit`, `size`",
        ),
        (
            "a {\n    select kind=\"e1.knob\"\n    own sweep=(px)3\n}\n",
            "(px)",
        ),
        (
            "a {\n    select kind=\"e1.knob\" part=hand\n}\n",
            "`e1.knob` has no part `hand`; it has `body`, `needle`",
        ),
        (
            "a {\n    select kind=\"e1.knob\" part=body\n    layout grow=1\n}\n",
            "a part has its paint alone",
        ),
        ("a {\n    select kind=Slider\n    own sweep=1\n}\n", "`own`"),
    ] {
        let refused = styled(&mut App::new(), sheet).expect_err(sheet);
        assert!(refused.contains(why), "{sheet}\n{refused}");
        assert!(refused.contains("a.style.kdl:"), "{refused}");
    }
}

#[test]
fn what_an_element_of_a_foreign_kind_takes_is_read_as_any_others() {
    let app = App::new();
    let knob = app.ui.meaning_of(app.id("knob")).expect("shown");
    assert!(knob.actions.contains(&ElementAction::Own("reset")));
    assert!(knob.actions.contains(&ElementAction::SetValue));
}

/// A light that a signal moves in its box.
#[derive(Clone, Debug, PartialEq)]
struct Indicator {
    at: Signal<f32>,
}

static INDICATOR: KindSpec = KindSpec::new("test.indicator");

impl Behaviour for Indicator {
    type State = ();
    const KIND: &'static KindSpec = &INDICATOR;

    fn mount(&self, _: &mut MountCx<'_>) {}

    fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
        let (content, at) = (cx.content(), cx.read(self.at));
        let bar = Rect::new(content.x + at, content.y, 10.0, content.height);
        cx.fill(bar, 0.0, RED);
    }

    fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
        cx.role(uwui::tree::Role::ProgressIndicator);
    }
}

#[test]
fn an_indicator_that_moves_draws_one_element_and_sends_what_shows() {
    let mut app = App::new();
    let signals = Signals::new(Waker::noop().clone());
    let at = signals.enter(|| signals::signal(0.0));
    let root = app.root;
    app.ui.build(root, 1_000, |children| {
        let sized = |s: StyleBuilder| {
            s.width(Dimension::Pixels(100.0))
                .height(Dimension::Pixels(10.0))
                .shrink(0.0)
        };
        children.add(
            "indicator",
            Element::behaviour(Indicator { at }).style(sized),
            |_| {},
        );
        let panel = Element::scroll().style(|s| {
            s.direction(FlexDirection::Column)
                .width(Dimension::Pixels(100.0))
                .height(Dimension::Pixels(100.0))
        });
        children.add("panel", panel, |children| {
            for row in 0..200_u64 {
                children.add(row, Element::label("A row").style(sized), |_| {});
            }
        });
    });
    signals.enter(|| app.ui.frame(MAIN));
    app.ui.take_calls();
    for step in 1..4 {
        signals.enter(|| at.set(step as f32));
        signals.update(&mut app.ui, Instant::from_nanos(step));
        let (list, stats) = signals.enter(|| app.ui.frame(MAIN));
        assert_eq!((stats.painted, stats.layouts, stats.styled), (1, 0, 0));
        assert!(list.items().len() < 20, "{} items sent", list.items().len());
        let bars = list
            .items()
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Box(drawn) if drawn.fill == RED => Some(drawn.rect.x),
                _ => None,
            });
        assert_eq!(bars.collect::<Vec<_>>(), [step as f32]);
    }
}

#[test]
fn a_clip_dragged_without_the_focus_is_held_until_let_go() {
    let mut app = App::new();
    let clip = app.id("song/c1");
    let at = app.rect("song/c1");
    app.ui.pointer_moved(at.x + 10.0, at.y + 10.0);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    app.ui.set_focus(None);
    let song = app.id("song");
    app.ui.scroll_to(song, [1200.0, 0.0]);
    app.frames();
    assert_eq!(app.id("song/c1"), clip);
    app.ui
        .pointer_button(MouseButton::Left, ButtonState::Released);
    app.frames();
    assert!(app.ui.element_by_path("main/song/c1").is_none());
}
