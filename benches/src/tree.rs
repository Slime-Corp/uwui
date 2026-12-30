//! The tree of elements (`docs/adr/0140-the-tree-of-elements.md`): one of an editor's size and a
//! list of 100 000 rows, their frames as they are built, change, scroll and stand still.

use std::hint::black_box;

use uwui::display::DisplayList;
use uwui::host::{Person, TargetId};
use uwui::style::{Justify, StyleBuilder};
use uwui::text::Fonts;
use uwui::theme::{StyleSheet, Theme};
use uwui::tree::{Element, FrameStats, Ui};

use crate::allocations::counted;
use crate::editor::{Editor, SCREEN, column, give_screen};
use crate::measure::{Context, RUNS, Row, timed, times};
use crate::text::{labels, latin, latin_style};

/// Writes the style of a text of these benchmarks: its color left to its kind's, so that the
/// rules that give one win (`docs/adr/0230-the-cores-roles-and-each-kinds-defaults.md`).
fn look(s: StyleBuilder) -> StyleBuilder {
    let text = latin_style();
    s.fonts(text.fonts).locale(text.locale)
}

/// The editor's style sheet: its labels, buttons and panels, the inspector's names apart.
const EDITOR_STYLE: &str = r#"
label {
    select kind=Label
    text color=$text
}

button {
    select kind=Button
    paint background=$button border_width=1 border=$border { radii 4 4 4 4; }
}

panel {
    select kind=Scroll
    paint background=$panel border_width=1 border=$border
}

name {
    select kind=Label { inside kind=Container class=fields; }
    text color=$muted
}
"#;

/// A dark or a light theme of the editor's style sheet, which gives the core's roles too
/// (`docs/adr/0230-the-cores-roles-and-each-kinds-defaults.md`).
fn theme(light: bool) -> Theme {
    let (text, muted, button, border, panel) = if light {
        ("#212529", "#495057", "#f8f9fa", "#ced4da", "#ffffff")
    } else {
        ("#e3e5e8", "#9aa0a6", "#3a3d43", "#4e525a", "#26282c")
    };
    Theme::from_text(
        "editor.theme.kdl",
        format!(
            "color {{\n    text \"{text}\"\n    muted \"{muted}\"\n    button \"{button}\"\n\
             \x20   border \"{border}\"\n    panel \"{panel}\"\n    canvas_text $text\n\
             \x20   gray_text $muted\n    button_face $button\n    accent \"#4c6ef5\"\n\
             \x20   highlight $accent\n    highlight_text $text\n    focus $accent\n}}\n"
        ),
    )
}

/// The counters of the frame of an interface standing still that `frame` runs, after frames that
/// left nothing to do: its elements, those that each of its walks visited, the items of its display
/// list, and the allocations of the calling thread and the bytes that they took
/// (`docs/adr/0186-counters-and-ratios-in-ci.md`).
fn still_counters(frame: impl FnOnce() -> (DisplayList, FrameStats)) -> Vec<Row> {
    let ((list, stats), allocations) = counted(frame);
    let mut rows = vec![
        Row::count("elements", stats.elements),
        Row::count("items of a frame standing still", list.len()),
        Row::count("allocations of a frame standing still", allocations.calls),
        Row::count(
            "bytes allocated by a frame standing still",
            allocations.taken,
        ),
    ];
    rows.extend(visits("a frame standing still", stats));
    rows
}

/// The counters of the elements that each walk of `frame`, whose figures are `stats`, visited.
fn visits(frame: &str, stats: FrameStats) -> [Row; 6] {
    let visits = stats.visits;
    [
        ("layout", visits.layout),
        ("places", visits.places),
        ("drawing", visits.drawing),
        ("gathering", visits.gathering),
        ("the search under the pointer", visits.pointer),
        ("the search of what takes the focus", visits.focus),
    ]
    .map(|(walk, visited)| Row::count(format!("elements visited by {walk}, {frame}"), visited))
}

/// The editor, its labels and buttons in the tree's text, styled by [`EDITOR_STYLE`]'s four rules.
fn styled_editor(fonts: Fonts, labels: Vec<String>) -> Editor {
    let sheets = [StyleSheet::from_text("editor.style.kdl", EDITOR_STYLE)];
    Editor::new(fonts, labels, &[], &sheets, &[theme(false)], look)
}

/// A tree of an editor's size, some 12 500 elements: its first frame, which lays out its texts;
/// a frame after one value of the inspector changed; a frame with nothing changed.
pub fn editor(context: &Context) -> Result<Vec<Row>, String> {
    let runs = context.runs(RUNS);
    let labels = labels(1_500);
    let mut firsts = Vec::new();
    for _ in 0..runs {
        let (fonts, labels) = (latin()?, labels.clone());
        let (mut editor, built) = timed(|| styled_editor(fonts, labels));
        let (_, framed) = timed(|| black_box(editor.ui.frame(TargetId::MAIN)));
        firsts.push(built + framed);
    }
    let mut editor = styled_editor(latin()?, labels);
    let (list, _) = editor.ui.frame(TargetId::MAIN);
    // Counted before the series, whose length a run of `--counters` cuts.
    let counters = still_counters(|| {
        editor.build(0);
        editor.ui.frame(TargetId::MAIN)
    });
    // The frame after one value of the inspector changed, which builds the inspector again.
    let ((_, changed), rebuilt) = counted(|| {
        editor.value = 1;
        editor.build(1);
        editor.ui.frame(TargetId::MAIN)
    });
    let mut counters = counters;
    counters.extend(visits(
        "a frame after one value of the inspector changed",
        changed,
    ));
    // The pointer comes over the middle of the screen, where the interface finds what lies.
    editor.ui.pointer_moved(960.0, 540.0);
    let (_, pointed) = editor.ui.frame(TargetId::MAIN);
    counters.extend(visits("a frame after the pointer moved", pointed));
    let mut revision = 1;
    let changed = times(runs, || {
        revision += 1;
        editor.value = revision;
        editor.build(revision);
        editor.ui.frame(TargetId::MAIN)
    });
    let still = times(runs, || {
        editor.build(revision);
        editor.ui.frame(TargetId::MAIN)
    });
    let mut light = false;
    let restyled = times(runs, || {
        light = !light;
        editor
            .ui
            .set_style(
                &[StyleSheet::from_text("editor.style.kdl", EDITOR_STYLE)],
                &[theme(light)],
            )
            .expect("the editor's style");
        editor.ui.frame(TargetId::MAIN)
    });
    let mut rows = counters;
    rows.push(Row::count("items of the first frame", list.len()));
    rows.push(Row::count(
        "allocations of a frame after one value of the inspector changed",
        rebuilt.calls,
    ));
    rows.push(Row::count(
        "bytes allocated by a frame after one value of the inspector changed",
        rebuilt.taken,
    ));
    rows.extend(Row::times(
        "the first frame: built, its texts and its tree laid out, drawn",
        &firsts,
    ));
    rows.extend(Row::times(
        "a frame after one value of the inspector changed",
        &changed,
    ));
    rows.extend(Row::times("a frame with nothing changed", &still));
    rows.extend(Row::times(
        "a frame after the theme changed, every element styled again",
        &restyled,
    ));
    Ok(rows)
}

/// A list of 100 000 rows, a name and a value in each, on a screen of 1080 logical pixels: frames
/// while it scrolls by 7 pixels each, which shows other rows every third, then while it stands
/// still.
pub fn list(context: &Context) -> Result<Vec<Row>, String> {
    let runs = context.runs(RUNS);
    const ROWS: usize = 100_000;
    let labels = labels(1_000);
    let mut ui = Ui::new(latin()?);
    give_screen(&mut ui);
    let root = ui.add_root("main", SCREEN, column);
    let mut list = None;
    let mut build = |ui: &mut Ui| {
        ui.build(root, 0, |children| {
            let element = Element::list(ROWS, 20.0).style(|s| s.grow(1.0));
            list = Some(children.add("list", element, |rows| {
                for row in rows.rows() {
                    let item = Element::container().style(|s| s.justify(Justify::SpaceBetween));
                    rows.add(row, item, |children| {
                        let name = labels[row % labels.len()].as_str();
                        children.add("name", Element::label(name).style(look), |_| {});
                        let value = Element::label(format!("{row}")).style(look);
                        children.add("value", value, |_| {});
                    });
                }
            }));
        });
        list.expect("the build adds the list")
    };
    let list = build(&mut ui);
    ui.frame(TargetId::MAIN);
    build(&mut ui);
    ui.frame(TargetId::MAIN);
    // Counted before the series, whose length a run of `--counters` cuts.
    let counters = still_counters(|| {
        build(&mut ui);
        ui.frame(TargetId::MAIN)
    });
    let mut counters = counters;
    let mut offset = 7.0;
    ui.scroll_to(list, [0.0, offset]);
    build(&mut ui);
    let (_, scrolled) = ui.frame(TargetId::MAIN);
    counters.extend(visits("a frame scrolled by 7 pixels", scrolled));
    let scrolled = times(runs, || {
        offset += 7.0;
        ui.scroll_to(list, [0.0, offset]);
        build(&mut ui);
        ui.frame(TargetId::MAIN)
    });
    let still = times(runs, || {
        build(&mut ui);
        ui.frame(TargetId::MAIN)
    });
    let mut rows = counters;
    rows.extend(Row::times("a frame scrolled by 7 pixels", &scrolled));
    rows.extend(Row::times("a frame standing still", &still));
    Ok(rows)
}
