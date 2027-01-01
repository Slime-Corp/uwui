//! A widget shown in the fake language of tests, where a text that no translation would reach shows, and one that
//! has no room for its translation.

use uwui::Rect;
use uwui::display::Primitive;
use uwui::host::TargetId;
use uwui::text::{Locale, is_message_of_tests};
use uwui::tree::{ElementId, Ui};

use super::{BEFORE_A_PRESS, Kit, Stage, Way, fault};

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
    /// shows first then after each [way](Way) that somebody acts on it.
    ///
    /// Each text that it draws, and each that it means, to a screen reader and to an agent, is a
    /// [message](uwui::message!), or one of the [literals](Self::literals) that the test expects; a message is drawn
    /// whole, within the element that it lies on and within the window. A text without a letter, a number or an icon, is taken as it is, as is what a field holds.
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
        let mut stage = Stage::empty(self, |element| element);
        stage.ui.set_locale(Locale::new("en-XA").expect("a tag"));
        stage.show(self);
        let mut faults = Vec::new();
        self.look_at_texts(&mut stage, &mut faults);
        for way in Way::ALL {
            stage.wait(BEFORE_A_PRESS);
            stage.act(way, &self.value);
            self.look_at_texts(&mut stage, &mut faults);
        }
        faults
    }

    /// Adds to `faults` those of what `stage` shows now.
    fn look_at_texts(&self, stage: &mut Stage, faults: &mut Vec<String>) {
        let (meant, mut held) = meant(stage);
        held.extend(self.literals.iter().cloned());
        let mut tell = |fault: String| {
            if !faults.contains(&fault) {
                faults.push(fault);
            }
        };
        let (list, _) = stage.ui.frame(TargetId::MAIN);
        // Each message drawn, where its glyphs lie, and whether what it is drawn in cuts it.
        let mut messages = Vec::new();
        for item in list.items() {
            let Primitive::Text(text) = item.primitive else {
                continue;
            };
            let shown = text.layout.text();
            if is_message_of_tests(shown) {
                let own = text.layout.drawn_box();
                let [x, y] = text.origin;
                let place = Rect::new(x + own.x, y + own.y, own.width, own.height);
                let cut = text.layout.cut().is_some()
                    || item.clip.is_some_and(|clip| reaches_past(place, clip));
                // Without the marks that no one sees.
                messages.push((shown.replace('\u{2060}', ""), place, cut));
            } else if !is_as_it_is(shown, &held) {
                tell(no_message(shown, "draws"));
            }
        }
        let window = stage.ui.rect(stage.root).unwrap_or_default();
        for (shown, place, cut) in messages {
            let wrong = if cut {
                "cut"
            } else if reaches_past(place, window) || !has_room(&stage.ui, stage.root, place) {
                "past its box"
            } else {
                continue;
            };
            tell(fault(
                &format!("it draws {shown:?} {wrong}: a translation as long would be too"),
                "measure its content with its texts, whose lines break, and give it no width nor height of its own",
            ));
        }
        for text in meant {
            if !is_message_of_tests(&text) && !is_as_it_is(&text, &held) {
                tell(no_message(&text, "means"));
            }
        }
    }
}

/// What the elements of `stage` mean in words, then what its fields hold.
fn meant(stage: &mut Stage) -> (Vec<String>, Vec<String>) {
    let ui = &mut stage.ui;
    let Some(reader) = ui.add_meaning_reader(TargetId::MAIN) else {
        return Default::default();
    };
    let changes = ui.take_meaning_changes(reader, true).unwrap_or_default();
    ui.remove_meaning_reader(reader);
    let (mut meant, mut held) = (Vec::new(), Vec::new());
    for node in changes.nodes {
        let meaning = node.meaning;
        held.extend(ui.field_text(meaning.id).map(str::to_owned));
        meant.push(meaning.name);
        let others = [meaning.value, meaning.description, meaning.placeholder];
        meant.extend(others.into_iter().flatten());
    }
    (meant, held)
}

/// Whether a text that lies at `place` is within the elements below `root` that it lies on. Which one draws it is not
/// told: those under its first corner, its middle and its last corner are asked, one of which draws it, whichever the
/// side that it leaves by.
fn has_room(ui: &Ui, root: ElementId, place: Rect) -> bool {
    [0.0, 0.5, 1.0].into_iter().all(|share| {
        // Within its glyphs' box, whose edge is another element's too.
        let at = |start: f32, size: f32| start + (size * share).clamp(ROUNDED, size - ROUNDED);
        let (x, y) = (
            at(place.x, place.width.max(2.0 * ROUNDED)),
            at(place.y, place.height.max(2.0 * ROUNDED)),
        );
        innermost(ui, root, [x, y])
            .and_then(|id| ui.rect(id))
            .is_none_or(|on| !reaches_past(place, on))
    })
}

/// The last element drawn at the point `at`, `id` or one that it holds; none where `id` is elsewhere.
fn innermost(ui: &Ui, id: ElementId, at: [f32; 2]) -> Option<ElementId> {
    let held = ui.children(id).iter().rev();
    let on = |rect: Rect| {
        (rect.x..rect.x + rect.width).contains(&at[0])
            && (rect.y..rect.y + rect.height).contains(&at[1])
    };
    held.copied()
        .find_map(|child| innermost(ui, child, at))
        .or_else(|| ui.rect(id).is_some_and(on).then_some(id))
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
