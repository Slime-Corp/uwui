//! Long texts in an interface, without a GPU: what shows of a label or of an area is laid out in the frame that
//! shows it, the rest waits, and what a person sees stays where it is as the heights estimated become known.

use std::ops::Range;
use std::sync::{Arc, Weak};

use uwui::Rect;
use uwui::display::{DisplayList, Primitive, TextPrimitive};
use uwui::host::{Answer, Event, Input, Person, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, Modifiers, NamedKey};
use uwui::shortcuts::Platform;
use uwui::style::{Align, Dimension, Display, FlexDirection, StyleBuilder};
use uwui::text::{Fonts, StyledText, TextLayout};
use uwui::time::{EventTime, Instant};
use uwui::tree::{Children, Element, ElementId, RootSettings, Ui};

const SIZE: [u32; 2] = [400, 300];

fn fonts() -> Fonts {
    let mut fonts = Fonts::new();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
    fonts
        .register(std::fs::read(path).expect("the test font"))
        .expect("a font");
    fonts
}

fn style(s: StyleBuilder) -> StyleBuilder {
    s.fonts(vec!["Noto Sans".to_owned()])
}

/// A number below `most`, another at each call.
fn random(seed: &mut u64, most: usize) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % most as u64) as usize
}

/// Some 100,000 characters, in paragraphs of one to nine lines: words of wide letters or of narrow ones, which no
/// estimate tells apart.
fn long_text(seed: &mut u64) -> String {
    let mut text = String::new();
    while text.len() < 100_000 {
        let word = ["illicit ", "WOMMAWW ", "a letter "][random(seed, 3)];
        text.push_str(&word.repeat(1 + random(seed, 40)));
        text.push('\n');
    }
    text
}

/// An interface whose root holds a box that scrolls, 300 pixels tall, with a title, `element` and an end; it, the
/// box and the element.
fn interface(element: Element) -> (Ui, ElementId, ElementId) {
    let mut ui = Ui::new(fonts());
    ui.set_platform(Platform::Linux);
    let size = TargetSize::new(SIZE, 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    let (mut scroll, mut held) = (root, root);
    ui.build(root, 0, |children| {
        let around = Element::scroll().style(|s| {
            s.direction(FlexDirection::Column)
                .width(Dimension::Share(1.0))
                .height(Dimension::Share(1.0))
        });
        scroll = children.add("scroll", around, |children| {
            let fixed = |s: StyleBuilder| s.height(Dimension::Pixels(40.0)).shrink(0.0);
            children.add("title", Element::label("title").style(fixed), |_| {});
            held = children.add("text", element.style(|s| style(s).shrink(0.0)), |_| {});
            children.add("end", Element::label("end").style(fixed), |_| {});
        });
    });
    (ui, scroll, held)
}

/// The long text drawn in `list`, with the clip that it is cut to.
fn drawn(list: &DisplayList) -> (&TextPrimitive, Rect) {
    let mut texts = list.items().filter_map(|item| match item.primitive {
        Primitive::Text(text) if text.layout.text().len() > 1000 => Some((text, item.clip)),
        _ => None,
    });
    let (text, clip) = texts.next().expect("the long text shows");
    let window = Rect::new(0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32);
    (text, clip.unwrap_or(window))
}

/// The paragraphs of `text` that show in `clip`, each with the y where it is drawn: every one is laid out, and has
/// the lines that it has alone.
fn shown(text: &TextPrimitive, clip: Rect, fonts: &mut Fonts) -> Vec<(Range<usize>, f32)> {
    let layout = &text.layout;
    let mut shown = Vec::new();
    for paragraph in layout.paragraphs() {
        let top = text.origin[1] + paragraph.top();
        let bottom = text.origin[1] + paragraph.bottom();
        if bottom <= clip.y || top >= clip.y + clip.height {
            continue;
        }
        let lines = paragraph.lines();
        let lines = lines.unwrap_or_else(|| panic!("{:?} shows and waits", paragraph.text()));
        let bytes = paragraph.text();
        let held = layout.text()[bytes.clone()].trim_end_matches('\n');
        let alone = fonts.lay_out(
            StyledText::new(held, layout.style()),
            layout.scale(),
            layout.bounds(),
        );
        assert_eq!(lines.len(), alone.lines().count());
        for (line, alone) in lines.zip(alone.lines()) {
            assert_eq!(line.text.start, bytes.start + alone.text.start);
            assert_eq!(line.top - paragraph.top(), alone.top);
        }
        shown.push((bytes, top));
    }
    shown
}

fn laid_out(text: &TextPrimitive) -> usize {
    let paragraphs = text.layout.paragraphs();
    let laid_out = paragraphs.filter(|each| each.lines().is_some());
    laid_out.map(|each| each.text().len()).sum()
}

#[test]
fn what_shows_of_a_long_label_is_laid_out_and_stays_where_it_is_seen() {
    let mut seed = 0x1234_5678_9abc_def1;
    let text = long_text(&mut seed);
    let (mut ui, scroll, label) = interface(Element::label(text.as_str()));
    let mut fonts = fonts();
    let (list, _) = ui.frame(TargetId::MAIN);
    let (text, clip) = drawn(&list);
    shown(text, clip, &mut fonts);
    assert!(laid_out(text) < 10_000, "{}", laid_out(text));
    // To its middle, where nothing was seen, then up, a little at a time.
    let height = ui.rect(label).expect("laid out").height;
    ui.scroll_to(scroll, [0.0, height / 2.0]);
    let (list, _) = ui.frame(TargetId::MAIN);
    let (text, clip) = drawn(&list);
    let mut before = shown(text, clip, &mut fonts);
    for _ in 0..60 {
        let by = random(&mut seed, 100) as f32;
        let [_, y] = ui.scroll(scroll).expect("a box that scrolls");
        ui.scroll_to(scroll, [0.0, y - by]);
        let (list, _) = ui.frame(TargetId::MAIN);
        let (text, clip) = drawn(&list);
        let now = shown(text, clip, &mut fonts);
        for (paragraph, y) in &before {
            if let Some((_, now)) = now.iter().find(|(other, _)| other == paragraph) {
                assert_eq!(*now, y + by, "{paragraph:?}");
            }
        }
        before = now;
        assert!(!ui.needs_frame(TargetId::MAIN));
    }
    let (text, _) = drawn(&list);
    assert!(laid_out(text) < 50_000, "{}", laid_out(text));
}

/// Scrolled to its end, a box shows the end, whatever the heights estimated said; and its start again.
#[test]
fn a_long_label_scrolls_to_its_end_and_back() {
    // Narrow letters first, by which the rest, wider, is taken for shorter than it is.
    let narrow = "illicit ".repeat(20) + "\n";
    let text = narrow.repeat(20) + &long_text(&mut 0x9876_5432_1abc_def1);
    let (mut ui, scroll, label) = interface(Element::label(text.as_str()));
    ui.frame(TargetId::MAIN);
    ui.scroll_to(scroll, [0.0, f32::MAX]);
    let (list, _) = ui.frame(TargetId::MAIN);
    let rect = ui.rect(label).expect("laid out");
    assert_eq!(rect.y + rect.height, SIZE[1] as f32 - 40.0);
    let (drawn_text, clip) = drawn(&list);
    let last = shown(drawn_text, clip, &mut fonts());
    assert_eq!(last.last().expect("some show").0.end, text.len());
    // A wider window makes the text shorter: the box is at its end still, whose lines are laid out anew.
    for width in (250..=400).step_by(10) {
        let size = TargetSize::new([width, SIZE[1]], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        ui.frame(TargetId::MAIN);
        if width == 250 {
            ui.scroll_to(scroll, [0.0, f32::MAX]);
            ui.frame(TargetId::MAIN);
        }
        let rect = ui.rect(label).expect("laid out");
        assert_eq!(rect.y + rect.height, SIZE[1] as f32 - 40.0, "{width}");
    }
    ui.scroll_to(scroll, [0.0; 2]);
    ui.frame(TargetId::MAIN);
    assert_eq!(ui.rect(label).expect("laid out").y, 40.0);
}

/// Whatever width the window takes, what shows is laid out in the frame that shows it.
#[test]
fn a_long_label_is_laid_out_in_each_width() {
    let mut seed = 0x1111_5678_9abc_def1;
    let text = long_text(&mut seed);
    let (mut ui, scroll, _) = interface(Element::label(text.as_str()));
    ui.frame(TargetId::MAIN);
    for _ in 0..20 {
        let width = 100 + random(&mut seed, 300) as u32;
        let size = TargetSize::new([width, SIZE[1]], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        ui.scroll_to(scroll, [0.0, random(&mut seed, 60_000) as f32]);
        let (list, stats) = ui.frame(TargetId::MAIN);
        let (text, clip) = drawn(&list);
        shown(text, clip, &mut fonts());
        assert!(stats.layouts <= 5, "{}", stats.layouts);
    }
}

fn pressed(key: Key, text: Option<&str>) -> KeyEvent {
    let event = KeyEvent::new(KeyCode::Unidentified, key, ButtonState::Pressed);
    match text {
        Some(text) => event.text(text.to_owned()),
        None => event,
    }
}

fn control() -> Modifiers {
    let mut modifiers = Modifiers::default();
    modifiers.control = true;
    modifiers
}

/// The caret of the area that holds the focus, as the input method is told it.
fn caret(ui: &mut Ui, last: Rect) -> Rect {
    ui.outputs(TargetId::MAIN).input_area.unwrap_or(last)
}

/// An area that keeps its height scrolls its own text: the caret stays in sight as it goes through paragraphs that
/// nobody saw, and the line that it leaves moves by a line at most.
#[test]
fn a_caret_goes_through_a_long_text_pasted_in_an_area() {
    let mut seed = 0x2222_5678_9abc_def1;
    let text = long_text(&mut seed);
    let area = Element::text_area("before\nafter").style(|s| s.height(Dimension::Pixels(200.0)));
    let (mut ui, _, area) = interface(area);
    ui.frame(TargetId::MAIN);
    ui.set_focus(Some(area));
    ui.select_text(area, 7, 7);
    let now = EventTime::simulated(Instant::ZERO);
    let answer = ui.event(Event::new(TargetId::MAIN, now, Input::Paste(&text)));
    assert_eq!(answer, Answer::Taken);
    let (list, _) = ui.frame(TargetId::MAIN);
    let mut fonts = fonts();
    let (drawn_text, clip) = drawn(&list);
    shown(drawn_text, clip, &mut fonts);
    assert!(laid_out(drawn_text) < 12_000, "{}", laid_out(drawn_text));
    assert!(
        ui.field_text(area)
            .is_some_and(|held| held.len() == text.len() + 12)
    );
    let rect = ui.rect(area).expect("laid out");
    let mut at = caret(&mut ui, Rect::default());
    for step in 0..400 {
        let (key, held) = match random(&mut seed, 12) {
            0 => (Key::Named(NamedKey::ArrowLeft), control()),
            1 => (Key::Character("x".to_owned()), Modifiers::default()),
            2 => (Key::Named(NamedKey::Backspace), control()),
            _ => (Key::Named(NamedKey::ArrowUp), Modifiers::default()),
        };
        let typed = matches!(key, Key::Character(_)).then_some("x");
        ui.modifiers(held);
        ui.key(&pressed(key, typed));
        let (list, _) = ui.frame(TargetId::MAIN);
        let now = caret(&mut ui, at);
        assert!(
            now.y >= rect.y && now.y + now.height <= rect.y + rect.height,
            "step {step}: {now:?} in {rect:?}"
        );
        // From line to line, and across the empty line of a break.
        assert!(
            (now.y - at.y).abs() <= 2.0 * now.height + 1.0,
            "step {step}: {at:?}, {now:?}"
        );
        at = now;
        let (text, clip) = drawn(&list);
        shown(text, clip, &mut fonts);
        assert!(!ui.needs_frame(TargetId::MAIN));
    }
}

/// A caret that stays well within an area scrolls nothing, though it has the paragraph above its own, which nobody
/// saw, laid out.
#[test]
fn a_caret_within_an_area_moves_nothing_else() {
    let mut text = String::new();
    for index in 0..300 {
        let (word, count) = [("illicit ", 70), ("WOMMAWW ", 40), ("a letter ", 60)][index % 3];
        text.push_str(&word.repeat(count));
        text.push('\n');
    }
    let area = Element::text_area(text.as_str());
    let (mut ui, _, area) = interface(area.style(|s| s.height(Dimension::Pixels(250.0))));
    ui.frame(TargetId::MAIN);
    ui.set_focus(Some(area));
    ui.select_text(area, text.len(), text.len());
    let mut fonts = fonts();
    let rect = ui.rect(area).expect("laid out");
    let (mut at, mut before) = (Rect::default(), Vec::new());
    let mut stayed = 0;
    for step in 0..600 {
        // Three lines up, two down.
        let key = [NamedKey::ArrowUp, NamedKey::ArrowDown][usize::from(step % 5 > 2)];
        ui.key(&pressed(Key::Named(key), None));
        let (list, _) = ui.frame(TargetId::MAIN);
        let now = caret(&mut ui, at);
        let (text, clip) = drawn(&list);
        let paragraphs = shown(text, clip, &mut fonts);
        let within = |caret: Rect| {
            let (above, below) = (caret.y - rect.y, rect.y + rect.height - caret.y);
            above > 2.0 * caret.height && below > 3.0 * caret.height
        };
        if within(at) && within(now) {
            for (paragraph, y) in &before {
                let now = paragraphs.iter().find(|(other, _)| other == paragraph);
                assert_eq!(now.map(|(_, now)| *now), Some(*y), "step {step}");
                stayed += 1;
            }
        }
        (at, before) = (now, paragraphs);
    }
    assert!(stayed > 100, "{stayed}");
}

/// An area as tall as its text, in a box that scrolls, is laid out where the box shows it, and its caret stays where
/// it is while paragraphs above it are seen for the first time.
#[test]
fn an_area_as_tall_as_its_text_is_laid_out_where_it_shows() {
    let mut seed = 0x3333_5678_9abc_def1;
    let text = long_text(&mut seed);
    let (mut ui, scroll, area) = interface(Element::text_area(text.as_str()));
    ui.frame(TargetId::MAIN);
    let mut fonts = fonts();
    for _ in 0..40 {
        ui.scroll_to(scroll, [0.0, random(&mut seed, 60_000) as f32]);
        let (list, _) = ui.frame(TargetId::MAIN);
        let (text, clip) = drawn(&list);
        shown(text, clip, &mut fonts);
    }
    // Its whole text is laid out for a screen reader, which goes through all of it.
    let runs = ui.field_runs(area).expect("a field").runs;
    let read: usize = runs.iter().map(|run| run.text.len()).sum();
    assert_eq!(read, text.len());
    ui.frame(TargetId::MAIN);
    let height = ui.rect(area).expect("laid out").height;
    let style = {
        let mut style = uwui::text::TextStyle::new(["Noto Sans"], 14.0);
        style.locale = None;
        style
    };
    let bounds = uwui::text::TextBounds::width(SIZE[0] as f32);
    let whole = fonts.lay_out(StyledText::new(&text, &style), 1.0, bounds);
    assert!(
        (height - whole.height()).abs() <= 40.0,
        "{height} {}",
        whole.height()
    );
}

/// Draws frames until none is asked for; the last, which comes soon.
fn settled(ui: &mut Ui) -> DisplayList {
    for _ in 0..4 {
        let (list, _) = ui.frame(TargetId::MAIN);
        if !ui.needs_frame(TargetId::MAIN) {
            return list;
        }
    }
    panic!("frames without end");
}

/// A text whose first letters, narrow, take the rest for shorter than it is.
fn misjudged(seed: &mut u64, length: usize) -> String {
    let mut text = ("illicit ".repeat(20) + "\n").repeat(20);
    text.push_str(&long_text(seed)[..length]);
    text
}

/// An interface whose root holds what `build` adds in a row.
fn row(build: impl FnOnce(&mut Children<'_>)) -> Ui {
    row_at(SIZE, 1.0, build)
}

fn row_at(size: [u32; 2], scale: f32, build: impl FnOnce(&mut Children<'_>)) -> Ui {
    let (mut ui, root) = empty(size, scale);
    ui.build(root, 0, build);
    ui
}

/// An interface that holds nothing, and its root.
fn empty(size: [u32; 2], scale: f32) -> (Ui, ElementId) {
    let mut ui = Ui::new(fonts());
    let size = TargetSize::new(size, scale).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    (ui, root)
}

fn column(s: StyleBuilder, width: f32) -> StyleBuilder {
    s.direction(FlexDirection::Column)
        .width(Dimension::Pixels(width))
        .height(Dimension::Pixels(SIZE[1] as f32))
        .shrink(0.0)
}

/// Whatever width a program gives, a number or not, what shows is laid out, in frames that end.
#[test]
fn a_long_text_shows_in_a_box_of_any_width() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    for width in [f32::NAN, f32::INFINITY, -5.0, 1e30, 0.0] {
        for element in [
            Element::label(text.as_str()),
            Element::text_area(text.as_str()),
        ] {
            let element = element.style(|s| s.width(Dimension::Pixels(width)));
            let (mut ui, scroll, _) = interface(element);
            settled(&mut ui);
            ui.scroll_to(scroll, [0.0, 3000.0]);
            let list = settled(&mut ui);
            for item in list.items() {
                let Primitive::Text(text) = item.primitive else {
                    continue;
                };
                let rows = -text.origin[1]..SIZE[1] as f32 - text.origin[1];
                let mut paragraphs = text.layout.paragraphs();
                assert!(
                    paragraphs.all(|each| each.bottom() <= rows.start
                        || each.top() >= rows.end
                        || each.lines().is_some()),
                    "{width}"
                );
            }
        }
    }
}

/// Each element that shows a text goes through it for itself, whatever the others saw: one reaches its end though
/// another read it all, and none asks for frames without end, in however many widths.
#[test]
fn one_text_shown_several_times_is_gone_through_by_each() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    for widths in [[66.0; 6], [60.0, 63.0, 66.0, 69.0, 72.0, 75.0]] {
        let (mut boxes, mut labels) = (Vec::new(), Vec::new());
        let mut ui = row(|children| {
            for (index, width) in widths.into_iter().enumerate() {
                let around = Element::scroll().style(|s| column(s, width));
                boxes.push(children.add(index, around, |children| {
                    let label = Element::label(text.as_str()).style(|s| style(s).shrink(0.0));
                    labels.push(children.add("text", label, |_| {}));
                }));
            }
        });
        settled(&mut ui);
        for down in 0..100 {
            ui.scroll_to(boxes[0], [0.0, 250.0 * down as f32]);
            settled(&mut ui);
        }
        for down in [4000.0, 9000.0, 3000.0, f32::MAX] {
            for &around in &boxes {
                ui.scroll_to(around, [0.0, down]);
            }
            settled(&mut ui);
        }
        for &label in &labels {
            let rect = ui.rect(label).expect("laid out");
            assert_eq!(rect.y + rect.height, SIZE[1] as f32, "{widths:?}");
        }
    }
}

/// A label as wide as its text, which a row asks for its least and its most width, keeps the one that it was first
/// given as the rest is seen.
#[test]
fn labels_in_rows_keep_their_width_as_they_are_read() {
    let mut text = "ab cd\n".repeat(900);
    for words in 0..200 {
        text.push_str(&("WOMMAWW ".repeat(1 + words % 5) + "\n"));
    }
    let (mut around, mut labels) = (None, Vec::new());
    let mut ui = row(|children| {
        let scroll = Element::scroll().style(|s| column(s, 400.0));
        around = Some(children.add("scroll", scroll, |children| {
            for index in 0..3_usize {
                let line = Element::container().style(|s| s.shrink(0.0));
                children.add(index, line, |children| {
                    let label = Element::label(text.as_str()).style(style);
                    labels.push(children.add("text", label, |_| {}));
                });
            }
        }));
    });
    let around = around.expect("built above");
    settled(&mut ui);
    let width = |ui: &Ui, label| ui.rect(label).expect("laid out").width;
    let before: Vec<f32> = labels.iter().map(|&label| width(&ui, label)).collect();
    for down in 0..120 {
        ui.scroll_to(around, [0.0, 600.0 * down as f32]);
        settled(&mut ui);
        let now: Vec<f32> = labels.iter().map(|&label| width(&ui, label)).collect();
        assert_eq!(now, before);
    }
}

/// Messages of any length, one below the other, each in a box that scrolls across or not, short ones between them:
/// going up, whatever was in sight moves by as much as the person asked, though what comes above it is taller or
/// shorter than it was taken for.
#[test]
fn messages_read_upwards_stay_where_they_are_seen() {
    for across in [false, true] {
        let mut seed = 0x1234_5678_9abc_def1;
        let mut shown = Vec::new();
        let mut around = None;
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = Some(children.add("scroll", scroll, |children| {
                for index in 0..12_usize {
                    let text = match index % 3 {
                        0 => "a short answer".to_owned(),
                        _ => {
                            let length = 4_000 + random(&mut seed, 4_000);
                            misjudged(&mut seed, length)
                        }
                    };
                    let message = match across {
                        true => Element::scroll(),
                        false => Element::container(),
                    };
                    let message = message.style(|s| {
                        s.direction(FlexDirection::Column)
                            .width(Dimension::Share(1.0))
                            .shrink(0.0)
                    });
                    children.add(index, message, |children| {
                        let label = Element::label(text.trim_end());
                        let label = label.style(|s| style(s).shrink(0.0));
                        shown.push(children.add("text", label, |_| {}));
                    });
                }
            }));
        });
        let around = around.expect("built above");
        settled(&mut ui);
        ui.scroll_to(around, [0.0, f32::MAX]);
        settled(&mut ui);
        let ends = |ui: &Ui| -> Vec<[f32; 2]> {
            let rects = shown.iter().map(|&id| ui.rect(id).expect("laid out"));
            rects.map(|rect| [rect.y, rect.y + rect.height]).collect()
        };
        let mut read = 0;
        loop {
            let before = ends(&ui);
            let [_, y] = ui.scroll(around).expect("a box that scrolls");
            let by = (10 + random(&mut seed, 60)) as f32;
            if y < by {
                break;
            }
            ui.scroll_to(around, [0.0, y - by]);
            settled(&mut ui);
            read += 1;
            for (before, now) in before.into_iter().zip(ends(&ui)) {
                for (before, now) in before.into_iter().zip(now) {
                    if (0.0..SIZE[1] as f32).contains(&before) {
                        assert!((now - before - by).abs() <= 1.0, "{before} {now} {by}");
                    }
                }
            }
        }
        assert!(read > 300, "{read}");
    }
}

/// The long texts drawn in `list`, each with the clip that it is cut to.
fn long_ones(list: &DisplayList) -> Vec<(&TextPrimitive, Rect)> {
    let window = Rect::new(0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32);
    let texts = list.items().filter_map(|item| match item.primitive {
        Primitive::Text(text) if text.layout.text().len() > 1000 => {
            Some((text, item.clip.unwrap_or(window)))
        }
        _ => None,
    });
    texts.collect()
}

/// Each paragraph of the long texts of `list` that shows, by its text's first line and its first byte, and the y where
/// it is drawn: each is laid out.
fn in_sight(list: &DisplayList) -> Vec<((&str, usize), f32)> {
    let mut seen = Vec::new();
    for (text, clip) in long_ones(list) {
        let (left, width) = (text.origin[0], text.layout.width());
        if left + width <= clip.x || left >= clip.x + clip.width {
            continue;
        }
        let name = text.layout.text().lines().next().expect("a long text");
        for paragraph in text.layout.paragraphs() {
            let top = text.origin[1] + paragraph.top();
            let bottom = text.origin[1] + paragraph.bottom();
            if bottom > clip.y && top < clip.y + clip.height {
                let start = paragraph.text().start;
                assert!(
                    paragraph.lines().is_some(),
                    "{name}: {start} shows and waits"
                );
                seen.push(((name, start), top));
            }
        }
    }
    seen
}

/// Scrolls `around` by `by` at a time, upwards where it is less than 0, from where it is to its end or its start: each
/// paragraph in sight moves by as much as was asked.
fn read(ui: &mut Ui, around: ElementId, by: f32, scale: f32, case: &str) {
    let mut before = settled(ui);
    let (mut steps, mut compared) = (0, 0);
    loop {
        let [x, y] = ui.scroll(around).expect("a box that scrolls");
        ui.scroll_to(around, [x, y + by]);
        if ui.scroll(around) != Some([x, y + by]) {
            break;
        }
        let now = settled(ui);
        {
            let (before, now) = (in_sight(&before), in_sight(&now));
            for (paragraph, y) in before {
                if let Some((_, now)) = now.iter().find(|(other, _)| *other == paragraph) {
                    let moved = now - y;
                    assert!(
                        (moved + by * scale).abs() <= 1.0,
                        "{case}, step {steps}: {paragraph:?} moved by {moved}"
                    );
                    compared += 1;
                }
            }
        }
        before = now;
        steps += 1;
    }
    assert!(compared > 20, "{case}: {compared}");
}

/// A message's text whose first line is its own.
fn message(seed: &mut u64, index: usize) -> String {
    format!("message {index}\n{}", &long_text(seed)[..6_000])
}

/// Beside a message lies something as tall as it, or that moves as it grows, a time or a bar: its lines stay where they
/// are seen all the same.
#[test]
fn messages_beside_a_time_stay_where_they_are_seen() {
    for align in [Align::Start, Align::Center, Align::Stretch] {
        let mut seed = 0x1234_5678_9abc_def1;
        let mut around = None;
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = Some(children.add("scroll", scroll, |children| {
                for index in 0..6_usize {
                    let line = Element::container().style(|s| s.align_items(align).shrink(0.0));
                    let text = message(&mut seed, index);
                    children.add(index, line, |children| {
                        let narrow = |s| style(s).width(Dimension::Pixels(60.0)).shrink(0.0);
                        children.add("time", Element::label("12:04").style(narrow), |_| {});
                        let wide = |s| style(s).width(Dimension::Pixels(300.0)).shrink(0.0);
                        children.add("text", Element::label(text).style(wide), |_| {});
                    });
                }
            }));
        });
        let around = around.expect("built above");
        settled(&mut ui);
        ui.scroll_to(around, [0.0, f32::MAX]);
        read(&mut ui, around, -33.0, 1.0, &format!("{align:?}"));
    }
}

/// At a scale that puts nothing on a whole pixel, and within a padding.
#[test]
fn padded_messages_stay_where_they_are_seen_at_any_scale() {
    let cases = (0..30).map(|tenths| (7.0 + tenths as f32 / 10.0, [1.0, 1.25, 1.5][tenths % 3]));
    for (padding, scale) in cases {
        let mut seed = 0x1234_5678_9abc_def1;
        let mut around = None;
        let mut ui = row_at(SIZE, scale, |children| {
            let fills = |s| column(s, 400.0 / scale).height(Dimension::Share(1.0));
            around = Some(
                children.add("scroll", Element::scroll().style(fills), |children| {
                    for index in 0..8_usize {
                        let label = Element::label(message(&mut seed, index));
                        let label = label.style(|s| style(s).padding(padding).shrink(0.0));
                        children.add(index, label, |_| {});
                    }
                }),
            );
        });
        let around = around.expect("built above");
        settled(&mut ui);
        ui.scroll_to(around, [0.0, f32::MAX]);
        read(
            &mut ui,
            around,
            -33.0,
            scale,
            &format!("{padding} at {scale}"),
        );
    }
}

/// A box 400 pixels wide and `height` tall that scrolls `text`, between 400 pixels of something else above and below, in
/// a box that scrolls them: the interface, the outer box and the inner one.
fn nested(text: &str, height: f32) -> (Ui, ElementId, ElementId) {
    let (mut outer, mut inner) = (None, None);
    let mut ui = row(|children| {
        let scroll = Element::scroll().style(|s| column(s, 400.0));
        outer = Some(children.add("outer", scroll, |children| {
            let fixed = |s: StyleBuilder| s.height(Dimension::Pixels(400.0)).shrink(0.0);
            children.add("above", Element::label("above").style(fixed), |_| {});
            let scroll = Element::scroll();
            let scroll = scroll.style(|s| column(s, 400.0).height(Dimension::Pixels(height)));
            inner = Some(children.add("inner", scroll, |children| {
                let label = Element::label(text).style(|s| style(s).shrink(0.0));
                children.add("text", label, |_| {});
            }));
            children.add("below", Element::label("below").style(fixed), |_| {});
        }));
    });
    settled(&mut ui);
    (ui, outer.expect("built above"), inner.expect("built above"))
}

/// A box that scrolls its own long text, taller than what shows of it, in another: what is seen of the text stays as the
/// outer one goes up.
#[test]
fn a_box_that_scrolls_in_another_stays_where_it_is_seen() {
    let text = long_text(&mut 0x1234_5678_9abc_def1);
    for (height, down) in [
        (200.0, 6000.0),
        (600.0, 6000.0),
        (4000.0, 6000.0),
        (4000.0, f32::MAX),
    ] {
        let (mut ui, outer, inner) = nested(&text, height);
        // The box's end in sight, then the middle of its text, or its end.
        ui.scroll_to(outer, [0.0, f32::MAX]);
        settled(&mut ui);
        ui.scroll_to(inner, [0.0, down]);
        read(&mut ui, outer, -33.0, 1.0, &format!("{height}, {down}"));
    }
}

/// Scrolled to its end, out of sight, such a box keeps in place what is seen of it, and not its end, as the outer one
/// goes down to a paragraph taller than it was taken for.
#[test]
fn a_box_at_an_end_out_of_sight_keeps_what_is_seen() {
    let alike = ("a letter ".repeat(60) + "\n").repeat(10);
    let taller = "WOMMAWW ".repeat(60) + "\n";
    let text = alike.repeat(20) + &taller + &alike;
    let (mut ui, outer, inner) = nested(&text, 4000.0);
    ui.scroll_to(outer, [0.0, 400.0]);
    settled(&mut ui);
    ui.scroll_to(inner, [0.0, f32::MAX]);
    read(&mut ui, outer, 33.0, 1.0, "downwards");
}

/// In a box of no whole width, at any scale, a text has the height that its lines take, and its box ends with it.
#[test]
fn a_long_text_in_a_box_of_no_whole_width_has_its_height() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    let widths = [
        (Dimension::Share(1.0 / 3.0), 400, 1.0),
        (Dimension::Pixels(133.3), 400, 1.25),
        (Dimension::Share(0.5), 401, 1.5),
    ];
    for (width, window, scale) in widths {
        for area in [false, true] {
            let (mut around, mut held) = (None, None);
            let mut ui = row_at([window, SIZE[1]], scale, |children| {
                let fills = |s| {
                    let s = column(s, 0.0).width(Dimension::Share(1.0));
                    s.height(Dimension::Share(1.0))
                };
                around = Some(
                    children.add("scroll", Element::scroll().style(fills), |children| {
                        let element = match area {
                            true => Element::text_area(text.as_str()),
                            false => Element::label(text.as_str()),
                        };
                        let element = element.style(|s| style(s).width(width).shrink(0.0));
                        held = Some(children.add("text", element, |_| {}));
                    }),
                );
            });
            let (around, held) = (around.expect("built above"), held.expect("built above"));
            settled(&mut ui);
            let mut last = -1.0;
            loop {
                let [_, y] = ui.scroll(around).expect("a box that scrolls");
                if y == last {
                    break;
                }
                last = y;
                ui.scroll_to(around, [0.0, y + 150.0]);
                in_sight(&settled(&mut ui));
            }
            let list = settled(&mut ui);
            let (drawn, _) = drawn(&list);
            assert!(!drawn.layout.paragraphs().any(|each| each.lines().is_none()));
            let rect = ui.rect(held).expect("laid out");
            assert_eq!(rect.y + rect.height, SIZE[1] as f32, "{width:?}, {area}");
            assert!(
                (rect.height - drawn.layout.height()).abs() <= 1.0,
                "{width:?}, {area}: {rect:?}, {}",
                drawn.layout.height()
            );
        }
    }
}

/// A label with a padding is as tall as its lines and its padding, whether its text is long or not.
#[test]
fn a_padded_label_is_as_tall_as_its_lines() {
    for count in [20, 200] {
        let text = "WOMMAWW a letter ".repeat(count);
        let mut label = None;
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            children.add("scroll", scroll, |children| {
                let element = Element::label(text.as_str());
                let element = element.style(|s| style(s).padding(40.0).shrink(0.0));
                label = Some(children.add("text", element, |_| {}));
            });
        });
        let list = settled(&mut ui);
        let bounds = uwui::text::TextBounds::width(320.0);
        let style = uwui::text::TextStyle::new(["Noto Sans"], 14.0);
        let alone = fonts().lay_out(StyledText::new(&text, &style), 1.0, bounds);
        let rect = ui.rect(label.expect("built above")).expect("laid out");
        assert_eq!(rect.height, alone.height() + 80.0, "{count}");
        assert!(list.items().count() > 0);
    }
}

/// A label that its parent makes less tall than its text, or that has no width, draws past its box: what shows there
/// is laid out.
#[test]
fn what_a_long_label_draws_past_its_box_is_laid_out() {
    let text = message(&mut 0x1234_5678_9abc_def1, 0);
    // A text of a letter on each line is some 50,000 pixels tall.
    for (width, height, step) in [
        (400.0, 50.0, 250.0),
        (400.0, 0.0, 250.0),
        (0.0, 50.0, 8_000.0),
    ] {
        let mut around = None;
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = Some(children.add("scroll", scroll, |children| {
                let label = Element::label(text.as_str()).style(|s| {
                    let s = style(s).width(Dimension::Pixels(width)).shrink(0.0);
                    s.height(Dimension::Pixels(height))
                });
                children.add("text", label, |_| {});
                // So that it scrolls, which a text past its box does not by itself.
                let tall = |s: StyleBuilder| s.height(Dimension::Pixels(80_000.0)).shrink(0.0);
                children.add("tall", Element::container().style(tall), |_| {});
            }));
        });
        let around = around.expect("built above");
        for down in 0..6 {
            ui.scroll_to(around, [0.0, step * down as f32]);
            let list = settled(&mut ui);
            assert!(!in_sight(&list).is_empty(), "{width}, {height}, {down}");
        }
    }
}

/// What another view of the same text read moves nothing in this one, once the text is edited.
#[test]
fn another_view_moves_nothing_as_the_text_is_edited() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 40_000);
    let (mut ui, root) = empty(SIZE, 1.0);
    let build = |ui: &mut Ui, revision: u64, text: &str| {
        let mut boxes = Vec::new();
        ui.build(root, revision, |children| {
            for index in 0..2_usize {
                let scroll = Element::scroll().style(|s| column(s, 200.0));
                boxes.push(children.add(index, scroll, |children| {
                    let label = Element::label(text).style(|s| style(s).shrink(0.0));
                    children.add("text", label, |_| {});
                }));
            }
        });
        boxes
    };
    let boxes = build(&mut ui, 1, &text);
    for down in 0..200 {
        ui.scroll_to(boxes[0], [0.0, 250.0 * down as f32]);
        settled(&mut ui);
    }
    ui.scroll_to(boxes[1], [0.0, 12_000.0]);
    let list = settled(&mut ui);
    let seen = |list: &DisplayList| -> Vec<(usize, f32)> {
        let (view, clip) = *long_ones(list).last().expect("the second view");
        shown(view, clip, &mut fonts())
            .into_iter()
            .map(|(bytes, y)| (bytes.start, y))
            .collect()
    };
    let before = seen(&list);
    build(&mut ui, 2, &(text + "one more word"));
    assert_eq!(seen(&settled(&mut ui)), before);
}

/// A screen reader that starts has the whole of an area laid out, and moves nothing of what a person reads in it.
#[test]
fn a_screen_reader_moves_nothing_as_it_starts() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 60_000);
    let (mut ui, scroll, area) = interface(Element::text_area(text.as_str()));
    settled(&mut ui);
    ui.scroll_to(scroll, [0.0, 9000.0]);
    let list = settled(&mut ui);
    let before = in_sight(&list);
    ui.field_runs(area).expect("a field");
    let list = settled(&mut ui);
    let now = in_sight(&list);
    assert_eq!(now, before);
}

/// A caret set in a paragraph has those beside it laid out: where one is taller than it was taken for by as much as the
/// other is shorter, the area keeps its height, and what is read its place.
#[test]
fn heights_whose_errors_make_up_for_each_other_move_nothing() {
    let plain = "a letter ".repeat(30) + "\n";
    let read = "a letter ".repeat(300) + "\n";
    for wide in 14..24 {
        let above = plain.repeat(40) + &"WOMMAWW ".repeat(wide) + "\n";
        let below = "illicit ".repeat(2 * wide) + "\n" + &plain.repeat(20);
        let text = format!("{above}{read}{below}");
        let (mut ui, scroll, area) = interface(Element::text_area(text.as_str()));
        let list = settled(&mut ui);
        let (drawn_text, _) = drawn(&list);
        let mut paragraphs = drawn_text.layout.paragraphs();
        let paragraph = paragraphs.find(|each| each.text().start == above.len());
        let top = paragraph.expect("its own paragraph").top();
        ui.scroll_to(scroll, [0.0, 40.0 + top + 150.0]);
        let list = settled(&mut ui);
        let before = in_sight(&list);
        assert_eq!(before.len(), 1);
        ui.set_focus(Some(area));
        ui.select_text(area, above.len() + 1500, above.len() + 1500);
        let list = settled(&mut ui);
        assert_eq!(in_sight(&list), before, "{wide}");
    }
}

/// Once the elements that showed long texts are gone, so are their layouts, but for the few of a page that comes back.
#[test]
fn long_texts_go_with_their_elements() {
    let mut seed = 0x1234_5678_9abc_def1;
    let (mut ui, root) = empty(SIZE, 1.0);
    ui.build(root, 1, |children| {
        for index in 0..20_usize {
            let narrow = |s| style(s).width(Dimension::Pixels(20.0)).shrink(0.0);
            let label = Element::label(message(&mut seed, index)).style(narrow);
            children.add(index, label, |_| {});
        }
    });
    let list = settled(&mut ui);
    let drawn = long_ones(&list).into_iter();
    let held: Vec<Weak<TextLayout>> = drawn
        .map(|(text, _)| Arc::downgrade(&text.layout))
        .collect();
    assert!(held.len() >= 20, "{}", held.len());
    drop(list);
    ui.build(root, 2, |children| {
        children.add("other", Element::label("a short page"), |_| {});
    });
    settled(&mut ui);
    let alive = held.iter().filter(|each| each.upgrade().is_some()).count();
    assert!(alive <= 4, "{alive} of {}", held.len());
}

/// How what holds an area places it.
#[derive(Clone, Copy, Debug)]
enum Placed {
    Alone,
    OfAGivenHeight,
    BesideATallerOne,
    OverAMargin,
    InAGrid,
    InARowThatWraps,
}

/// A box that scrolls an area of `text`, placed as `placed` says, and below it a notice, 40 pixels tall, where `notice`
/// is given, displayed so, and a long page: the box, the area, the notice, or the box again, and the page.
fn area_above(
    ui: &mut Ui,
    root: ElementId,
    text: &str,
    placed: Placed,
    notice: Option<Display>,
) -> [ElementId; 4] {
    let mut ids = [root; 4];
    let tall = |height| {
        let style = move |s: StyleBuilder| s.height(Dimension::Pixels(height)).shrink(0.0);
        Element::container().style(style)
    };
    let revision = match notice {
        Some(Display::Flex) => 0,
        Some(_) => 1,
        None => 2,
    };
    ui.build(root, revision, |children| {
        let scroll = Element::scroll().style(|s| column(s, 400.0));
        ids[0] = children.add("scroll", scroll, |children| {
            let line = Element::container().style(|s| {
                let s = s.align_items(Align::Start).shrink(0.0);
                let s = s.width(Dimension::Pixels(320.0));
                match placed {
                    Placed::InAGrid => s.display(Display::Grid),
                    Placed::InARowThatWraps => s.wrap(true),
                    Placed::OverAMargin => s.direction(FlexDirection::Column),
                    _ => s,
                }
            });
            children.add("line", line, |children| {
                let sized = |s| {
                    let s = style(s).width(Dimension::Pixels(300.0)).shrink(0.0);
                    match placed {
                        Placed::OfAGivenHeight => s.height(Dimension::Pixels(200.0)),
                        Placed::OverAMargin => s.margin_bottom(8.0),
                        _ => s,
                    }
                };
                ids[1] = children.add("area", Element::text_area(text).style(sized), |_| {});
                let (width, height) = match placed {
                    Placed::BesideATallerOne => (20.0, 30_000.0),
                    Placed::InAGrid | Placed::InARowThatWraps => (100.0, 50.0),
                    _ => return,
                };
                let wide = tall(height).style(|s| s.width(Dimension::Pixels(width)));
                children.add("other", wide, |_| {});
            });
            if let Some(display) = notice {
                let notice = tall(40.0).style(|s| s.display(display));
                ids[2] = children.add("notice", notice, |_| {});
            }
            ids[3] = children.add("page", tall(20_000.0), |_| {});
        });
    });
    ids
}

/// What lies below an area stays where it is as a screen reader, or a caret, has more of its text laid out, whether the
/// area makes the page taller or not: it has a height of its own, or lies beside something taller.
#[test]
fn what_lies_below_an_area_stays_as_its_text_is_laid_out() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    for placed in [
        Placed::Alone,
        Placed::OfAGivenHeight,
        Placed::BesideATallerOne,
        Placed::OverAMargin,
        Placed::InAGrid,
        Placed::InARowThatWraps,
    ] {
        for (caret, reader) in [(true, false), (false, true), (true, true)] {
            let (mut ui, root) = empty(SIZE, 1.0);
            let [around, area, _, page] =
                area_above(&mut ui, root, &text, placed, Some(Display::Flex));
            settled(&mut ui);
            let y = ui.rect(page).expect("laid out").y;
            ui.scroll_to(around, [0.0, y + 500.0]);
            settled(&mut ui);
            let before = ui.rect(page).expect("laid out");
            assert_eq!(before.y, -500.0);
            if caret {
                ui.select_text(area, 10_000, 10_000);
            }
            if reader {
                ui.field_runs(area).expect("a field");
            }
            settled(&mut ui);
            assert_eq!(ui.rect(page), Some(before), "{placed:?}, {caret}, {reader}");
        }
    }
}

/// In the frame where heights become known, a scroll goes to what lay where it was asked; and where what was seen first
/// goes, what was below it comes in its place, as in any frame.
#[test]
fn a_frame_where_heights_become_known_does_what_else_is_asked() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    let start = || {
        let (mut ui, root) = empty(SIZE, 1.0);
        let ids = area_above(&mut ui, root, &text, Placed::Alone, Some(Display::Flex));
        settled(&mut ui);
        let y = ui.rect(ids[2]).expect("laid out").y;
        ui.scroll_to(ids[0], [0.0, y]);
        settled(&mut ui);
        ui.field_runs(ids[1]).expect("a field");
        (ui, root, ids)
    };
    let (mut ui, _, [around, ..]) = start();
    ui.scroll_to(around, [0.0, 0.0]);
    settled(&mut ui);
    assert_eq!(ui.scroll(around), Some([0.0, 0.0]));
    let (mut ui, _, [around, _, notice, _]) = start();
    let [_, y] = ui.scroll(around).expect("a box that scrolls");
    ui.scroll_to(around, [0.0, y + 2000.0]);
    settled(&mut ui);
    assert_eq!(ui.rect(notice).expect("laid out").y, -2000.0);
    for notice in [Some(Display::None), None] {
        let (mut ui, root, _) = start();
        let [.., page] = area_above(&mut ui, root, &text, Placed::Alone, notice);
        settled(&mut ui);
        let y = ui.rect(page).expect("laid out").y;
        assert_eq!(y, 0.0, "{notice:?}");
    }
}

/// An area whose caret is out of sight at its end shows its first line, and has its height, in the very frame where its
/// letters are made larger.
#[test]
fn an_area_whose_caret_is_out_of_sight_has_its_height_at_once() {
    for length in 0..30 {
        let text = misjudged(
            &mut (0x1234_5678_9abc_def1 + length),
            5_000 + 300 * length as usize,
        );
        let (mut ui, root) = empty(SIZE, 1.0);
        let build = |ui: &mut Ui, size: f32| {
            let (mut around, mut area, mut below) = (root, root, root);
            ui.build(root, size as u64, |children| {
                let scroll = Element::scroll().style(|s| column(s, 400.0));
                around = children.add("scroll", scroll, |children| {
                    let sized = |s| style(s).shrink(0.0).font_size(size);
                    let element = Element::text_area(text.as_str()).style(sized);
                    area = children.add("area", element, |_| {});
                    let footer = Element::container()
                        .style(|s| s.height(Dimension::Pixels(400.0)).shrink(0.0));
                    below = children.add("below", footer, |_| {});
                });
            });
            [around, area, below]
        };
        let [around, area, below] = build(&mut ui, 14.0);
        settled(&mut ui);
        ui.set_focus(Some(area));
        ui.select_text(area, text.len(), text.len());
        settled(&mut ui);
        ui.scroll_to(around, [0.0, 0.0]);
        settled(&mut ui);
        for larger in 15..20_u8 {
            build(&mut ui, f32::from(larger));
            let mut shows = || {
                let (list, _) = ui.frame(TargetId::MAIN);
                (drawn(&list).0.origin[1], ui.rect(below))
            };
            let at_once = shows();
            assert_eq!(at_once.0, 0.0, "{length}, {larger}");
            assert_eq!(at_once, shows(), "{length}, {larger}");
        }
    }
}

/// A font registered in the frame where heights become known writes the whole text, whose letters had none before.
#[test]
fn a_font_that_comes_as_heights_become_known_writes_the_text() {
    let text = "שלום עולם latin\n".repeat(800);
    let (mut ui, root) = empty(SIZE, 1.0);
    let build = |ui: &mut Ui, revision: u64, width: f32| {
        let mut area = root;
        ui.build(root, revision, |children| {
            let scroll = Element::scroll().style(|s| column(s, width));
            children.add("scroll", scroll, |children| {
                let fonts = || vec!["Noto Sans".to_owned(), "Noto Sans Hebrew".to_owned()];
                let element = Element::text_area(text.as_str());
                let element = element.style(|s| s.fonts(fonts()).shrink(0.0));
                area = children.add("area", element, |_| {});
            });
        });
        area
    };
    let area = build(&mut ui, 0, 400.0);
    let missing = |list: &DisplayList| {
        let (drawn, _) = drawn(list);
        let runs = drawn.layout.runs_in(0.0..SIZE[1] as f32);
        let glyphs = runs.flat_map(|run| run.glyphs());
        glyphs.filter(|glyph| glyph.id == 0).count()
    };
    assert!(missing(&settled(&mut ui)) > 0);
    ui.field_runs(area).expect("a field");
    build(&mut ui, 1, 300.0);
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fonts/NotoSansHebrew.ttf"
    );
    let font = std::fs::read(path).expect("the test font");
    ui.fonts_mut().register(font).expect("a font");
    assert_eq!(missing(&settled(&mut ui)), 0);
}

/// What a program, or a person, does in the frame where heights become known, before they are asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Nothing,
    AddsANotice,
    AddsALongText,
    OpensAnotherText,
    ChangesTheText,
    ScrollsTo(f32),
}

/// An area as tall as its text, whose caret is set at its end before its first frame, shows it from its first line.
#[test]
fn an_area_whose_caret_is_at_its_end_shows_its_first_line() {
    for text in [
        "a few\nlines",
        &misjudged(&mut 0x1234_5678_9abc_def1, 20_000),
    ] {
        let (mut ui, _, area) = interface(Element::text_area(text));
        ui.set_focus(Some(area));
        ui.select_text(area, text.len(), text.len());
        let list = settled(&mut ui);
        let drawn = list.items().find_map(|item| match item.primitive {
            Primitive::Text(drawn) if drawn.layout.text() == text => Some(drawn.origin),
            _ => None,
        });
        let top = ui.rect(area).expect("laid out").y;
        assert_eq!(drawn.expect("the text shows")[1], top);
    }
}

/// When a caret or a screen reader asks for heights.
#[derive(Clone, Copy, PartialEq)]
enum Asks {
    BeforeTheAct,
    AfterTheAct,
    InTheNextFrame { of_the_added: bool },
}

/// Whatever is done in the frame where a caret or a screen reader has heights known ends as where they ask for them in
/// the next frame: the growth is made up for, and nothing else.
#[test]
fn heights_known_with_an_act_move_nothing_more_than_the_act() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    let other = misjudged(&mut 0x0fed_cba9_8765_4321, 20_000);
    let build = |ui: &mut Ui, root: ElementId, revision: u64, act: Act| {
        let (mut around, mut asked, mut page) = (root, root, root);
        ui.build(root, revision, |children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = children.add("scroll", scroll, |children| {
                let tall = |height| {
                    let style = move |s: StyleBuilder| s.height(Dimension::Pixels(height));
                    Element::container().style(move |s| style(s).shrink(0.0))
                };
                let area = |text: &str| Element::text_area(text).style(|s| style(s).shrink(0.0));
                if act == Act::AddsANotice {
                    children.add("notice", tall(40.0), |_| {});
                }
                let added = (act == Act::AddsALongText)
                    .then(|| children.add("added", area(&other), |_| {}));
                let shown = match act {
                    Act::OpensAnotherText => children.add("other", area(&other), |_| {}),
                    _ => children.add("text", area(&text), |_| {}),
                };
                asked = added.unwrap_or(shown);
                page = children.add("page", tall(20_000.0), |_| {});
            });
        });
        (around, asked, page)
    };
    let without_its_start = &text[text.find('\n').expect("its paragraphs") + 1..];
    let acts = [
        Act::Nothing,
        Act::AddsANotice,
        Act::AddsALongText,
        Act::OpensAnotherText,
        Act::ChangesTheText,
        Act::ScrollsTo(0.0),
        Act::ScrollsTo(2_500.0),
        Act::ScrollsTo(f32::MAX),
    ];
    let ask = |ui: &mut Ui, of: ElementId, caret: Option<usize>| match caret {
        Some(at) => assert!(ui.select_text(of, at, at)),
        None => assert!(ui.field_runs(of).is_some()),
    };
    // What shows in the end, where heights are asked for in the frame of the act, before or after it, or in the next.
    let ends = |act: Act, down: f32, caret: Option<usize>, asks: Asks| {
        let (mut ui, root) = empty(SIZE, 1.0);
        let (around, shown, _) = build(&mut ui, root, 0, Act::Nothing);
        settled(&mut ui);
        ui.scroll_to(around, [0.0, down]);
        settled(&mut ui);
        if asks == Asks::BeforeTheAct {
            ask(&mut ui, shown, caret);
        }
        let (_, added, page) = build(&mut ui, root, 1, act);
        match act {
            Act::ScrollsTo(to) => ui.scroll_to(around, [0.0, to]),
            Act::ChangesTheText => assert!(ui.set_value(shown, without_its_start)),
            _ => {}
        }
        match asks {
            Asks::BeforeTheAct => {}
            Asks::AfterTheAct => ask(&mut ui, added, caret),
            Asks::InTheNextFrame { of_the_added } => {
                settled(&mut ui);
                ask(&mut ui, if of_the_added { added } else { shown }, caret);
            }
        }
        let list = settled(&mut ui);
        let seen = in_sight(&list).into_iter();
        let seen = seen.map(|((text, start), y)| (text.to_owned(), start, y));
        let page = ui.rect(page).expect("laid out").y;
        let page = (page < SIZE[1] as f32).then_some(page);
        let [_, scrolled] = ui.scroll(around).expect("a box that scrolls");
        (scrolled, (seen.collect::<Vec<_>>(), page))
    };
    for act in acts {
        for down in [0.0, 3_000.0, 15_000.0] {
            for caret in [None, Some(0), Some(10_000)] {
                let told = format!("{act:?}, {down}, {caret:?}");
                let (scrolled, after) = ends(act, down, caret, Asks::AfterTheAct);
                let is_new = matches!(act, Act::AddsALongText | Act::OpensAnotherText);
                if is_new && down > 0.0 {
                    // Nobody saw it yet: its box stays where it was, but for the height of a paragraph.
                    assert!((scrolled - down).abs() < 200.0, "{told}: {scrolled}");
                } else {
                    let of_the_added = true;
                    let (_, apart) = ends(act, down, caret, Asks::InTheNextFrame { of_the_added });
                    assert_eq!(after, apart, "{told}");
                }
                // The text asked about goes, or its caret does.
                let is_lost =
                    act == Act::OpensAnotherText || act == Act::ChangesTheText && caret.is_some();
                if !is_lost {
                    let of_the_added = false;
                    let (_, apart) = ends(act, down, caret, Asks::InTheNextFrame { of_the_added });
                    let (_, before) = ends(act, down, caret, Asks::BeforeTheAct);
                    assert_eq!(before, apart, "{told}");
                }
            }
        }
    }
}

/// A screen reader that starts asks for every area of a page at once, in the order of the page: whichever is read, its
/// lines stay where they are.
#[test]
fn a_screen_reader_asks_for_every_area_of_a_page() {
    let mut seed = 0x1234_5678_9abc_def1;
    let texts: Vec<String> = (0..3)
        .map(|index| format!("area {index}\n{}", misjudged(&mut seed, 15_000)))
        .collect();
    for read in 0..3 {
        let (mut around, mut areas) = (None, Vec::new());
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = Some(children.add("scroll", scroll, |children| {
                for (index, text) in texts.iter().enumerate() {
                    let area = Element::text_area(text.as_str());
                    let area = area.style(|s| style(s).shrink(0.0));
                    areas.push(children.add(index, area, |_| {}));
                }
            }));
        });
        let around = around.expect("built above");
        settled(&mut ui);
        let y = ui.rect(areas[read]).expect("laid out").y;
        ui.scroll_to(around, [0.0, y + 9000.0]);
        let list = settled(&mut ui);
        let before = in_sight(&list);
        for &area in &areas {
            ui.field_runs(area).expect("a field");
        }
        let list = settled(&mut ui);
        assert_eq!(in_sight(&list), before, "{read}");
    }
}

/// Back to what was read, in the frame where the heights between become known, it is where the program asked.
#[test]
fn what_a_program_scrolls_back_to_is_where_it_asked() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 60_000);
    let (mut ui, scroll, area) = interface(Element::text_area(text.as_str()));
    settled(&mut ui);
    ui.scroll_to(scroll, [0.0, 15_000.0]);
    let list = settled(&mut ui);
    let read = in_sight(&list);
    ui.scroll_to(scroll, [0.0, 3000.0]);
    let away = settled(&mut ui);
    let (drawn_text, _) = drawn(&away);
    let ((_, start), y) = read[0];
    let mut paragraphs = drawn_text.layout.paragraphs();
    let paragraph = paragraphs.find(|each| each.text().start == start);
    let now = drawn_text.origin[1] + paragraph.expect("the same text").top();
    ui.scroll_to(scroll, [0.0, 3000.0 + now - y]);
    ui.field_runs(area).expect("a field");
    let list = settled(&mut ui);
    assert_eq!(in_sight(&list), read);
}

/// A text that draws past the box of what holds it, or past its own, stays where it is seen.
#[test]
fn a_text_read_past_a_box_stays_where_it_is_seen() {
    let text = long_text(&mut 0x1234_5678_9abc_def1);
    for (page, own) in [
        (Dimension::Share(1.0), Dimension::Auto),
        (Dimension::Auto, Dimension::Pixels(50.0)),
    ] {
        let mut around = None;
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = Some(children.add("scroll", scroll, |children| {
                let held = Element::container().style(|s| column(s, 400.0).height(page));
                children.add("page", held, |children| {
                    let label = Element::label(&text[..40_000]);
                    let label = label.style(|s| style(s).height(own).shrink(0.0));
                    children.add("text", label, |_| {});
                });
            }));
        });
        let around = around.expect("built above");
        settled(&mut ui);
        ui.scroll_to(around, [0.0, 5000.0]);
        read(&mut ui, around, -33.0, 1.0, &format!("{page:?}, {own:?}"));
    }
}

/// Of two long texts side by side, one of which lies out of sight, the one that is seen stays.
#[test]
fn a_text_out_of_sight_at_the_side_moves_nothing() {
    for across in [0.0, 400.0] {
        let mut seed = 0x1234_5678_9abc_def1;
        let mut around = None;
        let mut ui = row(|children| {
            let scroll = Element::scroll().style(|s| column(s, 400.0));
            around = Some(children.add("scroll", scroll, |children| {
                let line =
                    Element::container().style(|s| s.width(Dimension::Pixels(800.0)).shrink(0.0));
                children.add("line", line, |children| {
                    for side in 0..2_usize {
                        let text = format!("side {side}\n{}", long_text(&mut seed));
                        let wide = |s| style(s).width(Dimension::Pixels(400.0)).shrink(0.0);
                        children.add(side, Element::label(text).style(wide), |_| {});
                    }
                });
            }));
        });
        let around = around.expect("built above");
        settled(&mut ui);
        ui.scroll_to(around, [across, 8000.0]);
        read(&mut ui, around, -33.0, 1.0, &format!("{across}"));
    }
}

/// A person who scrolls up from the end, in the frame where the heights of a text become known, goes where they asked.
#[test]
fn what_a_person_scrolls_is_kept_as_heights_become_known() {
    let text = misjudged(&mut 0x1234_5678_9abc_def1, 20_000);
    for up in [0.0, 33.0] {
        let (mut ui, scroll, area) = interface(Element::text_area(text.as_str()));
        settled(&mut ui);
        ui.scroll_to(scroll, [0.0, f32::MAX]);
        let list = settled(&mut ui);
        let before = in_sight(&list);
        ui.field_runs(area).expect("a field");
        let [_, y] = ui.scroll(scroll).expect("a box that scrolls");
        ui.scroll_to(scroll, [0.0, y - up]);
        let list = settled(&mut ui);
        let now = in_sight(&list);
        let mut compared = 0;
        for (paragraph, y) in before {
            if let Some((_, now)) = now.iter().find(|(other, _)| *other == paragraph) {
                assert_eq!(now - y, up, "{paragraph:?}");
                compared += 1;
            }
        }
        assert!(compared > 1, "{compared}");
    }
}

/// A text that another replaces is gone in the next frame, though both end with a line break.
#[test]
fn a_text_that_another_replaces_goes() {
    let mut seed = 0x1234_5678_9abc_def1;
    let (mut ui, root) = empty(SIZE, 1.0);
    let mut held = Vec::new();
    for revision in 0..8_usize {
        // The first element's text changes once; the other's, each time, which the cache keeps the last of.
        let first = message(&mut 0x1234_5678_9abc_def1, revision.min(1));
        let other = message(&mut seed, 2 + revision);
        ui.build(root, revision as u64, |children| {
            for (index, text) in [first, other].into_iter().enumerate() {
                let half = |s| style(s).width(Dimension::Pixels(200.0)).shrink(0.0);
                children.add(index, Element::label(text).style(half), |_| {});
            }
        });
        let list = settled(&mut ui);
        let (text, _) = long_ones(&list)[0];
        held.push(Arc::downgrade(&text.layout));
    }
    assert!(held[0].upgrade().is_none());
    assert!(held[1].upgrade().is_some());
}
