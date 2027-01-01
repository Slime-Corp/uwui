//! A text of 100 000 characters (`docs/rules/text.md`): pasted in an area, a letter typed in it, and a label that
//! grows as an answer streams in, on a screen of 3840 × 2160 at scale 2 that the text fills.

use std::time::Duration;

use uwui::host::{Event, Input, Person, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent};
use uwui::style::{Dimension, StyleBuilder};
use uwui::time::{EventTime, Instant};
use uwui::tree::{Element, ElementId, FrameStats, Ui};

use crate::allocations::{Allocations, counted};
use crate::editor::{SCREEN, column};
use crate::measure::{Context, RUNS, Row, timed};
use crate::text::{labels, latin, latin_style};

/// How many bytes, each a character, the text holds.
const LENGTH: usize = 100_000;
/// How many bytes each frame of a stream adds: a word or three.
const ADDED: usize = 16;

/// At least `length` letters in paragraphs of 2 to 40 words, the same at each run.
fn text(length: usize) -> String {
    let mut text = String::with_capacity(length + 40);
    let names = labels(length / 12);
    for (index, name) in names.iter().cycle().enumerate() {
        if text.len() >= length {
            break;
        }
        text.push_str(name);
        // Ends of paragraphs in no regular order.
        let ends = (index * 7) % 23 < 2;
        text.push(if ends { '\n' } else { ' ' });
    }
    text
}

fn look(s: StyleBuilder) -> StyleBuilder {
    s.fonts(latin_style().fonts)
}

fn interface() -> Result<(Ui, ElementId), String> {
    let mut ui = Ui::new(latin()?);
    let size = TargetSize::new([3840, 2160], 2.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", SCREEN, column);
    Ok((ui, root))
}

fn event(ui: &mut Ui, input: Input<'_>) {
    let now = EventTime::simulated(Instant::ZERO);
    let _ = ui.event(Event::new(TargetId::MAIN, now, input));
}

/// An area that fills the screen, which holds `text`, its caret at `caret`.
struct Area {
    ui: Ui,
    area: ElementId,
}

impl Area {
    fn new(text: &str, caret: usize) -> Result<Self, String> {
        let (mut ui, root) = interface()?;
        let mut area = root;
        ui.build(root, 0, |children| {
            let element = Element::text_area(text).style(|s| look(s).height(Dimension::Share(1.0)));
            area = children.add("area", element, |_| {});
        });
        ui.frame(TargetId::MAIN);
        ui.set_focus(Some(area));
        ui.select_text(area, caret, caret);
        ui.frame(TargetId::MAIN);
        Ok(Self { ui, area })
    }

    fn type_letter(&mut self) -> FrameStats {
        let key = Key::Character("x".to_owned());
        let key =
            KeyEvent::new(KeyCode::Unidentified, key, ButtonState::Pressed).text("x".to_owned());
        self.ui.key(&key);
        self.ui.frame(TargetId::MAIN).1
    }

    fn paste(&mut self, text: &str) -> FrameStats {
        event(&mut self.ui, Input::Paste(text));
        self.ui.frame(TargetId::MAIN).1
    }
}

/// A label in a box that scrolls, at its end, to which each frame adds.
struct Stream {
    ui: Ui,
    root: ElementId,
    all: String,
    shown: usize,
}

impl Stream {
    fn new(all: String, shown: usize) -> Result<Self, String> {
        let (ui, root) = interface()?;
        let mut stream = Self {
            ui,
            root,
            all,
            shown,
        };
        stream.add();
        Ok(stream)
    }

    fn build(&mut self) -> ElementId {
        let text = &self.all[..self.shown];
        let mut scroll = self.root;
        self.ui.build(self.root, self.shown as u64, |children| {
            let around = Element::scroll().style(|s| column(s).height(Dimension::Share(1.0)));
            scroll = children.add("scroll", around, |children| {
                children.add(
                    "text",
                    Element::label(text).style(|s| look(s).shrink(0.0)),
                    |_| {},
                );
            });
        });
        scroll
    }

    fn add(&mut self) -> FrameStats {
        self.shown += ADDED;
        let scroll = self.build();
        self.ui.scroll_to(scroll, [0.0, f32::MAX]);
        self.ui.frame(TargetId::MAIN).1
    }
}

fn series(
    context: &Context,
    rows: &mut Vec<Row>,
    title: &str,
    mut frame: impl FnMut() -> FrameStats,
) -> Allocations {
    frame();
    frame();
    // Counted before the series, whose length a run of `--counters` cuts.
    let (_, taken) = counted(&mut frame);
    let times: Vec<Duration> = (0..context.runs(RUNS * 4))
        .map(|_| timed(&mut frame).1)
        .collect();
    rows.extend(Row::times(title, &times));
    rows.push(Row::count(format!("allocations, {title}"), taken.calls));
    taken
}

pub fn measure(context: &Context) -> Result<Vec<Row>, String> {
    let long = text(LENGTH);
    let mut rows = Vec::new();

    let mut times = Vec::new();
    for _ in 0..context.runs(RUNS) {
        let mut area = Area::new("before\nafter", 7)?;
        times.push(timed(|| area.paste(&long)).1);
    }
    let title = format!("{LENGTH} characters pasted in an area");
    rows.extend(Row::times(&title, &times));
    let mut area = Area::new("before\nafter", 7)?;
    let (_, taken) = counted(|| area.paste(&long));
    rows.push(Row::count(format!("allocations, {title}"), taken.calls));

    for (place, at) in [("middle", LENGTH / 2), ("end", long.len())] {
        let mut area = Area::new(&long, at)?;
        let title = format!("a letter typed at the {place} of {LENGTH} characters");
        series(context, &mut rows, &title, || area.type_letter());
        assert!(
            area.ui
                .field_text(area.area)
                .is_some_and(|text| text.len() > long.len())
        );
    }
    for length in [LENGTH / 10, LENGTH] {
        let all = text(length + ADDED * 100);
        let mut stream = Stream::new(all, length)?;
        let title = format!("{ADDED} characters added to a label of {length}, at its end");
        series(context, &mut rows, &title, || stream.add());
    }
    Ok(rows)
}
