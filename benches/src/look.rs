//! The editor's tree under a look (`docs/adr/0149-the-looks-foundations.md`): what a change of its
//! colors, the transitions that it starts and a change of the size of text cost.

use std::cell::Cell;
use std::hint::black_box;
use std::time::Duration;

use uwui::host::TargetId;
use uwui::preferences::{Preferences, TextSize};
use uwui::theme::{self, Fallback, Length, StyleSheet, Theme, Token, Tokens};
use uwui::time::{FrameShown, Instant};
use uwui::tree::Ui;

use crate::allocations::counted;
use crate::editor::Editor;
use crate::measure::{Context, RUNS, Row, timed};
use crate::text::{labels, latin};

/// A space of the tree's own, which its labels' and buttons' own styles name in place of a number,
/// and which `moving.theme.kdl` gives.
const TREE_SPACE: Token<Length> = Token::new("tree_space", Fallback::Value(4.0));
/// The tree's own tokens.
const TREE_TOKENS: Tokens = Tokens::new(&[&TREE_SPACE]);

/// The look: the style sheet of uwui's tests, small and without a transition, over a rule of the
/// benchmark's own that moves every element.
fn sheets() -> [StyleSheet; 2] {
    [
        StyleSheet::from_text(
            "moving.style.kdl",
            include_str!("../documents/moving.style.kdl"),
        ),
        StyleSheet::from_text(
            "interface.style.kdl",
            include_str!("../../crates/uwui/tests/documents/interface.style.kdl"),
        ),
    ]
}

/// The look's colors, dark or `light`, of uwui's tests, and what the benchmark's own rule and tokens
/// take.
fn themes(light: bool) -> [Theme; 2] {
    let colors = if light {
        Theme::from_text(
            "light.theme.kdl",
            include_str!("../../crates/uwui/tests/documents/light.theme.kdl"),
        )
    } else {
        Theme::from_text(
            "dark.theme.kdl",
            include_str!("../../crates/uwui/tests/documents/dark.theme.kdl"),
        )
    };
    let moving = Theme::from_text(
        "moving.theme.kdl",
        include_str!("../documents/moving.theme.kdl"),
    );
    [colors, moving]
}

/// The time that a frame of 240 Hz gives the interface.
const FRAME_240: Duration = Duration::from_nanos(4_166_667);

/// The most allocations that the frame after a change of the look's colours makes for each element
/// that it styles again, in a debug build
/// (`docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md`).
const ALLOCATIONS_PER_ELEMENT_STYLED: f64 = 20.0;

/// The most allocations that the first frame of the transition makes for each element that it draws
/// again, in a debug build: the frames after it make within a few allocations of it
/// (`docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md`).
const ALLOCATIONS_PER_ELEMENT_DRAWN: f64 = 19.0;

/// The size of text that the frame after a change of it lays every text out at: twice the look's,
/// WCAG's 200 % (`docs/adr/0237-the-users-text-size-and-less-motion-density-and-contrast-by-names.md`).
const LARGER_TEXT: f32 = 2.0;

/// The most frames that a transition is given to end, past which the benchmark fails.
const TRANSITION_FRAMES: usize = 1_000;

/// The tree of `ui.tree.editor` under the [`sheets`] and [`themes`] of a small look, its labels and
/// buttons with no style of their own: a frame after its theme of colors changed between dark and
/// light, which styles every element again and starts their transitions, then the frames of 240 Hz
/// that the transitions take to end. Counted: the elements that the frame of the change styled, its
/// allocations and their bytes, the frames of the transition, and the elements that its first frame
/// draws again with its allocations and their bytes; and each frame's allocations for each element,
/// which a target bounds. Then the frame after the user's size of text changed to twice the look's,
/// which lays every text out again, as the tree's first frame does: it allocates no more for each
/// element than the same tree's first frame at that size, its target
/// (`docs/adr/0237-the-users-text-size-and-less-motion-density-and-contrast-by-names.md`). And the
/// same tree whose labels' and buttons' own styles name a role and a token of the tree's own: the
/// frame after the change of its colors, which reads their values again, within the same target
/// for each element styled as the frame of the change
/// (`docs/adr/0238-tokens-typed-named-in-code-declared-by-each-crate.md`).
pub fn tree(context: &Context) -> Result<Vec<Row>, String> {
    let runs = context.runs(RUNS);
    let sheets = sheets();
    // The dark tree, its labels and buttons with no style of their own.
    let plain = || -> Result<Editor, String> {
        let (fonts, labels) = (latin()?, labels(1_500));
        Ok(Editor::new(
            fonts,
            labels,
            &[],
            &sheets,
            &themes(false),
            |s| s,
        ))
    };
    // The same tree's first frame at twice the look's size of text, which lays every text out at
    // it, by which the frame of a change of the size of text is bounded.
    let mut larger_first = plain()?;
    larger_first.ui.set_preferences(Preferences {
        text_size: TextSize::factor(LARGER_TEXT).expect("within its range"),
        ..Preferences::default()
    });
    let ((_, built), first) = counted(|| larger_first.ui.frame(TargetId::MAIN));
    drop(larger_first);
    // The same tree, its labels' and buttons' own styles naming a role and a token of the tree's
    // own: the frame of a change of the look's colors reads their values again.
    let mut named = Editor::new(
        latin()?,
        labels(1_500),
        &[TREE_TOKENS],
        &sheets,
        &themes(false),
        |s| s.text_color(theme::CANVAS_TEXT).padding_start(TREE_SPACE),
    );
    named.ui.frame(TargetId::MAIN);
    // The host's clock, a frame of 240 Hz further at each tick.
    let clock = Cell::new(Instant::ZERO);
    let tick = |ui: &mut Ui| {
        clock.set(clock.get() + FRAME_240);
        ui.set_frame_shown(TargetId::MAIN, FrameShown::simulated(clock.get()));
    };
    named
        .ui
        .set_style(&sheets, &themes(true))
        .expect("the look's documents are valid");
    tick(&mut named.ui);
    let ((_, named_stats), named_change) = counted(|| named.ui.frame(TargetId::MAIN));
    drop(named);
    let mut editor = plain()?;
    editor.ui.frame(TargetId::MAIN);
    let mut light = false;
    // Gives the interface its theme of the other colors.
    let mut restyle = |editor: &mut Editor| {
        light = !light;
        editor
            .ui
            .set_style(&sheets, &themes(light))
            .expect("the look's documents are valid");
    };
    // The frame of the change, which styles every element again.
    let change = |editor: &mut Editor| {
        tick(&mut editor.ui);
        editor.ui.frame(TargetId::MAIN)
    };
    // The frames of 240 Hz until no transition goes on, and their time together.
    let settle = |editor: &mut Editor| -> Result<(usize, Duration), String> {
        let mut spent = Duration::ZERO;
        for frames in 0..TRANSITION_FRAMES {
            if !editor.ui.animating(TargetId::MAIN) {
                return Ok((frames, spent));
            }
            tick(&mut editor.ui);
            let (_, took) = timed(|| black_box(editor.ui.frame(TargetId::MAIN)));
            spent += took;
        }
        Err(format!(
            "the look's transitions go on past {TRANSITION_FRAMES} frames"
        ))
    };
    // Gives the interface the user's size of text, twice the look's or the look's own.
    let mut larger = false;
    let mut resize = |editor: &mut Editor| {
        larger = !larger;
        let factor = if larger { LARGER_TEXT } else { 1.0 };
        editor.ui.set_preferences(Preferences {
            text_size: TextSize::factor(factor).expect("within its range"),
            ..Preferences::default()
        });
    };
    settle(&mut editor)?;
    // Counted before the series, whose length a run of `--counters` cuts.
    resize(&mut editor);
    let ((_, resized), text) = counted(|| editor.ui.frame(TargetId::MAIN));
    resize(&mut editor);
    editor.ui.frame(TargetId::MAIN);
    restyle(&mut editor);
    let ((_, stats), allocations) = counted(|| change(&mut editor));
    // The first frame of the transition, which draws again every element that moves.
    tick(&mut editor.ui);
    let ((_, moved), moving) = counted(|| editor.ui.frame(TargetId::MAIN));
    let (frames, _) = settle(&mut editor)?;
    let frames = frames + 1;
    let mut changed = Vec::new();
    let mut transitions = Vec::new();
    let mut resizes = Vec::new();
    for _ in 0..runs {
        restyle(&mut editor);
        let (_, took) = timed(|| black_box(change(&mut editor)));
        changed.push(took);
        transitions.push(settle(&mut editor)?.1);
    }
    // To twice the look's size and back, each a change of the size of text.
    for _ in 0..runs {
        resize(&mut editor);
        let (_, took) = timed(|| black_box(editor.ui.frame(TargetId::MAIN)));
        resizes.push(took);
    }
    let first_per_element = first.calls as f64 / built.styled.max(1) as f64;
    let mut rows = vec![
        Row::count(
            "elements styled by the frame of the change, own styles naming tokens",
            named_stats.styled,
        ),
        Row::count(
            "allocations of the frame of the change, own styles naming tokens",
            named_change.calls,
        ),
        Row::per(
            "allocations of the frame of the change for each element styled, own styles naming \
             tokens",
            named_change.calls,
            named_stats.styled as u64,
            ALLOCATIONS_PER_ELEMENT_STYLED,
        ),
        Row::count("elements styled by the frame of the change", stats.styled),
        Row::count("allocations of the frame of the change", allocations.calls),
        Row::count(
            "bytes allocated by the frame of the change",
            allocations.taken,
        ),
        Row::count("frames of 240 Hz of the transition", frames),
        Row::count("elements drawn by a frame of the transition", moved.painted),
        Row::count("allocations of a frame of the transition", moving.calls),
        Row::count("bytes allocated by a frame of the transition", moving.taken),
        Row::count(
            "elements styled by the first frame at twice the size of text",
            built.styled,
        ),
        Row::count(
            "allocations of the first frame at twice the size of text",
            first.calls,
        ),
        Row::count(
            "elements styled by the frame after the size of text changed",
            resized.styled,
        ),
        Row::count(
            "allocations of the frame after the size of text changed",
            text.calls,
        ),
        Row::count(
            "bytes allocated by the frame after the size of text changed",
            text.taken,
        ),
        // The targets of ADR-0232, for each element that the frame styled or drew again.
        Row::per(
            "allocations of the frame of the change for each element styled",
            allocations.calls,
            stats.styled as u64,
            ALLOCATIONS_PER_ELEMENT_STYLED,
        ),
        Row::per(
            "allocations of a frame of the transition for each element drawn",
            moving.calls,
            moved.painted as u64,
            ALLOCATIONS_PER_ELEMENT_DRAWN,
        ),
        // ADR-0237's target: no more than the first frame at that size, for each element.
        Row::per(
            "allocations of the frame after the size of text changed for each element styled",
            text.calls,
            resized.styled as u64,
            (first_per_element * 100.0).ceil() / 100.0,
        ),
    ];
    rows.extend(Row::times(
        "a frame after the look's colours changed, every element styled again",
        &changed,
    ));
    rows.extend(Row::times(
        "the frames of the transition that it starts, together",
        &transitions,
    ));
    rows.extend(Row::times(
        "a frame after the size of text changed, every text laid out again",
        &resizes,
    ));
    Ok(rows)
}
