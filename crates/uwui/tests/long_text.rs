//! Long texts in an interface, without a GPU: what shows of a label or of an area is laid out in the frame that
//! shows it, the rest waits, and what a person sees stays where it is as the heights estimated become known.

use std::ops::Range;

use uwui::Rect;
use uwui::display::{DisplayList, Primitive, TextPrimitive};
use uwui::host::{Answer, Event, Input, Person, TargetId, TargetSize};
use uwui::input::{ButtonState, Key, KeyCode, KeyEvent, Modifiers, NamedKey};
use uwui::shortcuts::Platform;
use uwui::style::{Dimension, FlexDirection, StyleBuilder};
use uwui::text::{Fonts, StyledText};
use uwui::time::{EventTime, Instant};
use uwui::tree::{Element, ElementId, RootSettings, Ui};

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
fn row(build: impl FnOnce(&mut uwui::tree::Children<'_>)) -> Ui {
    let mut ui = Ui::new(fonts());
    let size = TargetSize::new(SIZE, 1.0).expect("a size");
    ui.set_target_size(TargetId::MAIN, size);
    let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
    ui.build(root, 0, build);
    ui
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
