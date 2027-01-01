//! A widget shown in the fake language of tests, where a text that no translation would reach shows, and one that
//! has no room for its translation.

use std::time::Duration;

use uwui::Rect;
use uwui::host::TargetId;
use uwui::text::{Locale, is_message_of_tests};

use super::{BEFORE_A_PRESS, Kit, Stage, Way, fault};

/// Longer than any transition of a look.
const AT_REST: Duration = Duration::from_secs(2);

/// How far past a rectangle a text may reach, which rounds it to the pixels.
const ROUNDED: f32 = 1.0;

impl Kit<'_> {
    /// Has `texts` be what the widget shows as it is in every language, its [literals](uwui::text::literal), for
    /// [`check_texts`](Self::check_texts).
    #[must_use]
    pub fn literals(mut self, texts: &[&str]) -> Self {
        self.literals = texts.iter().map(|&text| text.to_owned()).collect();
        self
    }

    /// Shows the widget in the fake language of tests, `en-XA`, in which every message is changed and longer, as it
    /// shows first, after each [way](Way) that somebody acts on it, then as the mouse rests on its middle, acted on or
    /// not, each at once and two seconds later, to a person who asked for less motion: what moves is smaller, meanwhile, than what it
    /// holds.
    ///
    /// Each text that it draws, and each that it means, to a screen reader and to an agent, is a
    /// [message](uwui::message!), or one of the [literals](Self::literals) that the test expects; a message is drawn
    /// whole, within its element, those that hold it and the window. One that a box that scrolls brings into sight is
    /// whole; one that a widget cuts by itself is not, nor one that stands out of the box that holds it on purpose: that
    /// box is made as large. A text without a letter, a number or an icon, is taken as it is,
    /// as is what a field holds.
    ///
    /// The widget is as its element lays it out, in a window of 400 by 300 pixels: one whose program gives it a width
    /// is given it here.
    ///
    /// # Panics
    ///
    /// Where one of these does not hold, each told with what to do.
    #[track_caller]
    pub fn check_texts(&self) {
        let faults = self.texts_faults();
        assert!(
            faults.is_empty(),
            "the widget has texts that are not ready for a translation:\n{}",
            faults.join("\n")
        );
    }

    #[track_caller]
    pub(super) fn texts_faults(&self) -> Vec<String> {
        let mut stage = self.in_the_fake_language();
        let mut faults = Vec::new();
        self.look_at_texts_now_and_later(&mut stage, &mut faults);
        for way in Way::ALL {
            stage.wait(BEFORE_A_PRESS);
            stage.act(way, &self.value);
            self.look_at_texts_now_and_later(&mut stage, &mut faults);
        }
        // On the widget as the ways left it, and on one just made, which no layer that they opened covers.
        for mut stage in [stage, self.in_the_fake_language()] {
            stage.rest_the_mouse();
            self.look_at_texts_now_and_later(&mut stage, &mut faults);
        }
        faults
    }

    /// The widget just made, shown in the fake language of tests.
    #[track_caller]
    fn in_the_fake_language(&self) -> Stage {
        let mut stage = Stage::empty(self, |element| element);
        stage.ui.set_locale(Locale::new("en-XA").expect("a tag"));
        // What moves comes to rest at once: a section that unfolds is smaller than what it holds.
        let mut preferences = stage.ui.preferences().clone();
        preferences.reduced_motion = Some(true);
        stage.ui.set_preferences(preferences);
        stage.show(self);
        stage
    }

    /// Looks at once, at what shows for a moment, then two seconds later, at what shows after one, as a tooltip.
    fn look_at_texts_now_and_later(&self, stage: &mut Stage, faults: &mut Vec<String>) {
        self.look_at_texts(stage, faults);
        stage.wait(AT_REST);
        self.look_at_texts(stage, faults);
    }

    /// Adds to `faults` those of what `stage` shows now.
    fn look_at_texts(&self, stage: &mut Stage, faults: &mut Vec<String>) {
        let Meant {
            texts,
            descriptions,
            mut held,
        } = Meant::of(stage);
        held.extend(self.literals.iter().cloned());
        let mut tell = |fault: String| {
            if !faults.contains(&fault) {
                faults.push(fault);
            }
        };
        stage.ui.frame(TargetId::MAIN);
        for drawn in stage.ui.texts_drawn(TargetId::MAIN) {
            let layout = &drawn.text.layout;
            let shown = layout.text();
            if !is_message_of_tests(shown) {
                if !is_as_it_is(shown, &held) {
                    tell(no_message(shown, "draws"));
                }
                continue;
            }
            // A field scrolls what it holds.
            if stage.ui.field_text(drawn.element) == Some(shown) {
                continue;
            }
            let own = layout.drawn_box();
            let [x, y] = drawn.text.origin;
            let place = Rect::new(x + own.x, y + own.y, own.width, own.height);
            let cut =
                layout.cut().is_some() || drawn.cut_to.is_some_and(|to| reaches_past(place, to));
            if cut || reaches_past(place, drawn.room) {
                let wrong = if cut { "cut" } else { "past its box" };
                // Without the marks that no one sees.
                let shown = shown.replace('\u{2060}', "");
                tell(fault(
                    &format!("it draws {shown:?} {wrong}: a translation as long would be too"),
                    "measure its content with its texts, whose lines break, and give it no width nor height \
                     of its own",
                ));
            }
        }
        let translated = |text: &str| is_message_of_tests(text) || is_as_it_is(text, &held);
        // The title and the text of a tooltip are two, which its description joins.
        let joined = |text: &str| {
            let mut joints = text.match_indices(": ");
            joints
                .any(|(at, joint)| translated(&text[..at]) && translated(&text[at + joint.len()..]))
        };
        let texts = texts.iter().filter(|text| !translated(text));
        let descriptions = (descriptions.iter()).filter(|text| !translated(text) && !joined(text));
        for text in texts.chain(descriptions) {
            tell(no_message(text, "means"));
        }
    }
}

/// What the elements of a widget mean, in words.
#[derive(Default)]
struct Meant {
    /// Their names, their values and what stands in an empty field.
    texts: Vec<String>,
    /// Their descriptions, a tooltip's each.
    descriptions: Vec<String>,
    /// What its fields hold.
    held: Vec<String>,
}

impl Meant {
    fn of(stage: &mut Stage) -> Self {
        let ui = &mut stage.ui;
        let mut meant = Self::default();
        let Some(reader) = ui.add_meaning_reader(TargetId::MAIN) else {
            return meant;
        };
        let changes = ui.take_meaning_changes(reader, true).unwrap_or_default();
        ui.remove_meaning_reader(reader);
        for node in changes.nodes {
            let meaning = node.meaning;
            let held = ui.field_text(meaning.id).map(str::to_owned);
            meant.held.extend(held);
            meant.texts.push(meaning.name);
            let others = [meaning.value, meaning.placeholder];
            meant.texts.extend(others.into_iter().flatten());
            meant.descriptions.extend(meaning.description);
        }
        meant
    }
}

/// Whether `text` is one of `literals`, or shows no word.
fn is_as_it_is(text: &str, literals: &[String]) -> bool {
    !text.chars().any(char::is_alphabetic) || literals.iter().any(|literal| literal == text)
}

fn no_message(text: &str, shows: &str) -> String {
    fault(
        &format!("it {shows} {text:?}, which no translation would change"),
        "take a `message!` for it, or, where it is the same in every language, a `literal`, which this test names by \
         `Kit::literals`",
    )
}

fn reaches_past(text: Rect, clip: Rect) -> bool {
    text.x < clip.x - ROUNDED
        || text.y < clip.y - ROUNDED
        || text.x + text.width > clip.x + clip.width + ROUNDED
        || text.y + text.height > clip.y + clip.height + ROUNDED
}
