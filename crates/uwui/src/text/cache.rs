//! Laid-out text kept from one frame to the next: short ones within a budget, long ones while something shows them.

use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::fonts::Fonts;
use super::layout::{A_PARAGRAPH, Kin, TextLayout};
use super::style::{StyledText, TextBounds};

/// The memory that a [`TextCache`] keeps its texts in by default, as [`TextLayout::memory`]
/// estimates it: 32 MiB, some 7 000 labels of 20 characters, or 200 paragraphs of 2 000 Latin
/// characters, 90 of Chinese.
pub const TEXT_CACHE_BUDGET: usize = 32 << 20;

/// In how many boxes a text is kept beside its last: a layout asks how wide it is in one or two, a
/// drawing asks for it in another, and each asks again as something else changes.
const OTHER_BOXES: usize = 3;

/// What a text costs, in bytes of letters, past which it is long: kept apart from the budget, which it would take
/// from hundreds of labels, and laid out from the paragraphs of a text that it was edited from.
const LONG: usize = 1024;

/// Whether `text` is long, by its letters and its lines.
fn is_long(text: &str) -> bool {
    let breaks = || text.bytes().filter(|&byte| byte == b'\n').count();
    text.len() > LONG
        || text.len() * (1 + A_PARAGRAPH) > LONG && text.len() + breaks() * A_PARAGRAPH > LONG
}

/// How many long texts are kept though nothing holds them any more, the last asked for: an edit lays its text out
/// from the one before it.
const LONG_KEPT: usize = 4;

/// Among how many long texts, the last asked for, one close to a new one is looked for.
const KIN_LOOKED_AT: usize = 32;

/// Laid-out texts, kept by their text, style and scale within a budget of memory: those used
/// least recently leave first. A text asked for again in another box keeps its shaping: its lines
/// are broken again, and, if that box cuts it, its start laid out again with the ellipsis
/// ([`TextLayout::set_bounds`]). Asked for in several boxes in turn, it is kept in the last few, while they
/// fit the budget. It is to be used with the same [`Fonts`] each time. It gives its texts shared, so that a
/// display list holds them without copying them; a text that one still holds is copied before it is laid
/// out again in another box.
///
/// A text past 1 KB is kept apart from the budget, while what it gave is held, and a few more, those asked for
/// last. One that differs from another by an edit takes from it the paragraphs that the edit left.
pub struct TextCache {
    budget: usize,
    used: usize,
    /// The count of uses, which numbers each and orders the texts.
    clock: u64,
    texts: HashMap<Arc<Key>, Entry>,
    /// The texts by their last use, oldest first.
    uses: BTreeMap<u64, Arc<Key>>,
    /// The long ones, the last asked for last.
    long: Vec<Long>,
}

/// A long text kept, in each of the last boxes that it was asked in, the latest last; at least one.
struct Long(Vec<Arc<TextLayout>>);

impl Long {
    fn latest(&self) -> &TextLayout {
        self.0.last().expect("one box at least")
    }

    /// Whether it is `text` at `scale`.
    fn is(&self, text: StyledText<'_>, scale: f32) -> bool {
        self.latest().text() == text.text() && self.is_styled(text, scale)
    }

    fn is_styled(&self, text: StyledText<'_>, scale: f32) -> bool {
        let latest = self.latest();
        // As the short ones are found: a number that is not one is the same as itself.
        let styled = |style, scale| Lookup::new(StyledText::new("", style), scale);
        styled(latest.style(), latest.scale()) == styled(text.style(), scale)
    }

    fn is_held(&self) -> bool {
        self.0.iter().any(|layout| Arc::strong_count(layout) > 1)
    }
}

/// What laying out paragraphs that waited changed ([`TextCache::lay_out_more`]).
pub(crate) struct LaidOut {
    pub(crate) layout: Arc<TextLayout>,
    /// By how much the paragraph that a person looks at moved, in pixels down.
    pub(crate) moved: f32,
    /// Whether its size is no longer the one that was estimated, in any of its boxes.
    pub(crate) resized: bool,
}

/// A text kept and its style: the fields of its style that lay it out, its numbers by their bits,
/// since `f32` is neither `Eq` nor `Hash`. Equal to a [`Lookup`] of the same values, and hashed as
/// one, so that a text is found without copying its key.
struct Key {
    text: String,
    fonts: Vec<String>,
    numbers: [u32; 4],
    italic: bool,
    alignment: super::Alignment,
    direction: super::Direction,
    locale: Option<String>,
    features: Vec<String>,
}

/// A text and its style as the cache looks them up, borrowed from where they are.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Lookup<'a> {
    text: &'a str,
    fonts: &'a [String],
    numbers: [u32; 4],
    italic: bool,
    alignment: super::Alignment,
    direction: super::Direction,
    locale: Option<&'a str>,
    features: &'a [String],
}

impl<'a> Lookup<'a> {
    fn new(text: StyledText<'a>, scale: f32) -> Self {
        // Taken apart whole, so that a field added to a text's style is keyed too.
        let super::TextStyle {
            fonts,
            size,
            weight,
            italic,
            line_height,
            alignment,
            direction,
            locale,
            features,
        } = text.style();
        Self {
            text: text.text(),
            fonts,
            numbers: [
                size.to_bits(),
                weight.to_bits(),
                line_height.to_bits(),
                scale.to_bits(),
            ],
            italic: *italic,
            alignment: *alignment,
            direction: *direction,
            locale: locale.as_deref(),
            features,
        }
    }

    /// A key that owns what it looks up.
    fn key(self) -> Key {
        Key {
            text: self.text.to_owned(),
            fonts: self.fonts.to_vec(),
            numbers: self.numbers,
            italic: self.italic,
            alignment: self.alignment,
            direction: self.direction,
            locale: self.locale.map(str::to_owned),
            features: self.features.to_vec(),
        }
    }
}

/// What the map's keys and the lookups share: their fields, borrowed, by which both are hashed and
/// compared.
trait Keyed {
    fn lookup(&self) -> Lookup<'_>;
}

impl Keyed for Key {
    fn lookup(&self) -> Lookup<'_> {
        Lookup {
            text: &self.text,
            fonts: &self.fonts,
            numbers: self.numbers,
            italic: self.italic,
            alignment: self.alignment,
            direction: self.direction,
            locale: self.locale.as_deref(),
            features: &self.features,
        }
    }
}

impl Keyed for Lookup<'_> {
    fn lookup(&self) -> Lookup<'_> {
        *self
    }
}

impl<'a> Borrow<dyn Keyed + 'a> for Arc<Key> {
    fn borrow(&self) -> &(dyn Keyed + 'a) {
        &**self
    }
}

impl Hash for dyn Keyed + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.lookup().hash(state);
    }
}

impl PartialEq for dyn Keyed + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.lookup() == other.lookup()
    }
}

impl Eq for dyn Keyed + '_ {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.lookup().hash(state);
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.lookup() == other.lookup()
    }
}

impl Eq for Key {}

struct Entry {
    layout: Arc<TextLayout>,
    /// The same text in the other boxes that it was last asked in, the latest last.
    others: Vec<Arc<TextLayout>>,
    memory: usize,
    used: u64,
    /// Its key, which its use names too.
    key: Arc<Key>,
}

impl Entry {
    /// Has its layout be the one in the box `bounds`, kept or made. One made takes the place of the one asked
    /// for the longest ago, once there are enough boxes, or no `room` for one more.
    fn put_in(&mut self, fonts: &mut Fonts, bounds: TextBounds, room: usize) {
        let kept = self
            .others
            .iter()
            .position(|other| other.bounds() == bounds);
        if let Some(at) = kept {
            let layout = self.others.remove(at);
            self.others
                .push(std::mem::replace(&mut self.layout, layout));
            return;
        }
        let one_more = self.others.len() < OTHER_BOXES && self.layout.memory() <= room;
        self.others.push(Arc::clone(&self.layout));
        if !one_more {
            self.layout = self.others.remove(0);
            self.memory -= self.layout.memory();
        }
        // Copied where a display list or this cache holds it.
        Arc::make_mut(&mut self.layout).set_bounds(fonts, bounds);
        self.memory += self.layout.memory();
    }
}

impl TextCache {
    /// An empty cache that keeps texts within `budget` bytes, as [`TextLayout::memory`] estimates
    /// them. A text larger than the whole budget is laid out, and kept until the next is asked
    /// for.
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            clock: 0,
            texts: HashMap::new(),
            uses: BTreeMap::new(),
            long: Vec::new(),
        }
    }

    /// The text `text` laid out at `scale`, in the box `bounds`: kept from before, in
    /// that box or laid out again in this one, or laid out with `fonts` and kept. A text kept is
    /// found without copying its text nor its style.
    pub fn get(
        &mut self,
        fonts: &mut Fonts,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
    ) -> Arc<TextLayout> {
        if is_long(text.text()) {
            let layout = self.long(fonts, text, scale, bounds);
            if layout.waits() {
                Arc::make_mut(layout).lay_out_all(fonts);
            }
            return Arc::clone(layout);
        }
        let lookup = Lookup::new(text, scale);
        self.clock += 1;
        let clock = self.clock;
        let layout = if let Some(entry) = self.texts.get_mut(&lookup as &dyn Keyed) {
            self.uses.remove(&entry.used);
            entry.used = clock;
            self.uses.insert(clock, Arc::clone(&entry.key));
            if entry.layout.bounds() != bounds {
                let before = entry.memory;
                entry.put_in(fonts, bounds, self.budget.saturating_sub(self.used));
                self.used = self.used - before + entry.memory;
            }
            Arc::clone(&entry.layout)
        } else {
            let layout = Arc::new(fonts.lay_out(text, scale, bounds));
            let memory = layout.memory();
            self.used += memory;
            let key = Arc::new(lookup.key());
            self.uses.insert(clock, Arc::clone(&key));
            self.texts.insert(
                Arc::clone(&key),
                Entry {
                    layout: Arc::clone(&layout),
                    others: Vec::new(),
                    memory,
                    used: clock,
                    key,
                },
            );
            layout
        };
        self.evict(clock);
        layout
    }

    /// [`TextCache::get`], but for a long text, of which some paragraphs may wait for
    /// [`TextCache::lay_out_more`] ([`TextLayout::waits`]).
    pub(crate) fn get_started(
        &mut self,
        fonts: &mut Fonts,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
    ) -> Arc<TextLayout> {
        if is_long(text.text()) {
            return Arc::clone(self.long(fonts, text, scale, bounds));
        }
        self.get(fonts, text, scale, bounds)
    }

    /// Lays out the paragraphs `wanted` of `text` that wait, in the box `bounds` and in each that it was last asked
    /// in, whose layouts a measure or a drawing asks for; none where none waits. `looked_at` is the paragraph that
    /// is told moved.
    pub(crate) fn lay_out_more(
        &mut self,
        fonts: &mut Fonts,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
        wanted: &[usize],
        looked_at: usize,
    ) -> Option<LaidOut> {
        if !is_long(text.text()) {
            return None;
        }
        let before = self.long(fonts, text, scale, bounds);
        let waits = |&&paragraph: &&usize| before.is_waiting(paragraph);
        let wanted: Vec<usize> = wanted.iter().filter(waits).copied().collect();
        if wanted.is_empty() {
            return None;
        }
        let top = before.top_of(looked_at);
        let boxes = &mut self.long.last_mut().expect("asked above").0;
        let mut resized = false;
        let mut first: Option<Arc<TextLayout>> = None;
        for layout in boxes.iter_mut().rev() {
            let size = (layout.width(), layout.height());
            let laid_out = Arc::make_mut(layout);
            if let Some(first) = &first {
                laid_out.take_shaping(first, &wanted);
            }
            laid_out.lay_out_these(fonts, wanted.iter().copied());
            resized |= size != (laid_out.width(), laid_out.height());
            first.get_or_insert_with(|| Arc::clone(layout));
        }
        let layout = first?;
        Some(LaidOut {
            moved: layout.top_of(looked_at) - top,
            layout,
            resized,
        })
    }

    /// The long text `text` in the box `bounds`, the last of [`TextCache::long`] from then on: kept, or its start
    /// laid out with what those close to it have laid out.
    fn long(
        &mut self,
        fonts: &mut Fonts,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
    ) -> &mut Arc<TextLayout> {
        let kept = self.long.iter().rposition(|long| long.is(text, scale));
        let mut entry = kept.map(|at| self.long.remove(at));
        let boxes = entry.as_mut().map(|Long(boxes)| boxes);
        if let Some(boxes) = boxes
            && let Some(at) = boxes.iter().position(|each| each.bounds() == bounds)
        {
            let layout = boxes.remove(at);
            boxes.push(layout);
        } else {
            let (mut closest, mut in_box) = (None, None);
            for long in self.long.iter().rev().take(KIN_LOOKED_AT) {
                if !long.is_styled(text, scale) {
                    continue;
                }
                let shared = long.latest().bytes_shared(text.text());
                if shared == 0 {
                    continue;
                }
                let same_box = long.0.iter().rfind(|each| each.bounds() == bounds);
                let better = |than: &Option<(usize, &Arc<TextLayout>)>| {
                    than.as_ref().is_none_or(|(most, _)| shared > *most)
                };
                if let Some(same_box) = same_box
                    && better(&in_box)
                {
                    in_box = Some((shared, same_box));
                }
                if better(&closest) {
                    closest = Some((shared, same_box.unwrap_or(&long.0[0])));
                }
            }
            let of_same_text = entry.as_ref().map(Long::latest);
            let kin = Kin {
                closest: of_same_text.or(closest.map(|(_, layout)| &**layout)),
                in_box: in_box.map(|(_, layout)| &**layout),
            };
            let layout = Arc::new(fonts.lay_out_start(text, scale, bounds, kin));
            let boxes = &mut entry.get_or_insert_with(|| Long(Vec::new())).0;
            if boxes.len() > OTHER_BOXES {
                boxes.remove(0);
            }
            boxes.push(layout);
            // Those that nothing holds any more go, but the last asked for.
            let mut left = (self.long.len() + 1).saturating_sub(LONG_KEPT);
            self.long.retain(|long| {
                let old = left > 0;
                left = left.saturating_sub(1);
                !old || long.is_held()
            });
        }
        let entry = entry.expect("kept or made above");
        self.long.push(entry);
        let Long(boxes) = self.long.last_mut().expect("pushed above");
        boxes.last_mut().expect("one box at least")
    }

    /// The memory that the texts kept within the budget take, as [`TextLayout::memory`] estimates it.
    pub fn memory(&self) -> usize {
        self.used
    }

    /// How many texts are kept.
    pub fn len(&self) -> usize {
        self.texts.len() + self.long.len()
    }

    /// Whether no text is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Lets go of the texts used least recently until the rest fit the budget, but the text used
    /// at `kept`.
    fn evict(&mut self, kept: u64) {
        while self.used > self.budget {
            let Some((&oldest, _)) = self.uses.first_key_value() else {
                break;
            };
            if oldest == kept {
                // Alone over the budget: its other boxes go, the one asked for the longest ago first.
                let key = &self.uses[&oldest];
                let entry = self.texts.get_mut(key).expect("a text for each use");
                while self.used > self.budget && !entry.others.is_empty() {
                    let memory = entry.others.remove(0).memory();
                    entry.memory -= memory;
                    self.used -= memory;
                }
                break;
            }
            let key = self.uses.remove(&oldest).expect("the oldest use");
            let entry = self.texts.remove(&key).expect("a text for each use");
            self.used -= entry.memory;
        }
    }
}

impl Default for TextCache {
    /// A cache of [`TEXT_CACHE_BUDGET`].
    fn default() -> Self {
        Self::new(TEXT_CACHE_BUDGET)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Alignment, TextStyle};

    #[test]
    fn the_text_used_least_recently_leaves_first() {
        let mut fonts = Fonts::new();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
        fonts
            .register(std::fs::read(path).expect("a test font"))
            .expect("a font");
        let style = TextStyle {
            fonts: vec!["Noto Sans".to_owned()],
            ..TextStyle::default()
        };
        let one = fonts
            .lay_out(StyledText::new("one", &style), 1.0, TextBounds::default())
            .memory();
        let mut cache = TextCache::new(one * 3 + one / 2);
        for text in ["one", "two", "six", "one", "ten"] {
            cache.get(
                &mut fonts,
                StyledText::new(text, &style),
                1.0,
                TextBounds::default(),
            );
        }
        let mut kept: Vec<&str> = cache.texts.keys().map(|key| key.text.as_str()).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["one", "six", "ten"]);
        assert_eq!(cache.uses.len(), 3);
        assert_eq!(
            cache.used,
            cache
                .texts
                .values()
                .map(|entry| entry.memory)
                .sum::<usize>()
        );
    }

    #[test]
    fn a_text_is_given_again_as_it_is_in_each_of_the_last_boxes_that_it_was_asked_in() {
        let mut fonts = Fonts::new();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
        fonts
            .register(std::fs::read(path).expect("a test font"))
            .expect("a font");
        let style = TextStyle {
            fonts: vec!["Noto Sans".to_owned()],
            ..TextStyle::default()
        };
        let text = "Every panel can be docked";
        let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
        let held = cache.get(
            &mut fonts,
            StyledText::new(text, &style),
            1.0,
            TextBounds::default(),
        );
        let again = cache.get(
            &mut fonts,
            StyledText::new(text, &style),
            1.0,
            TextBounds::default(),
        );
        assert!(Arc::ptr_eq(&held, &again));
        let narrow = cache.get(
            &mut fonts,
            StyledText::new(text, &style),
            1.0,
            TextBounds::width(60.0),
        );
        assert!(!Arc::ptr_eq(&held, &narrow));
        assert_eq!(held.bounds(), TextBounds::default());
        assert!(narrow.lines().count() > held.lines().count());
        // Asked in one, then in the other, as a layout and a drawing do, again and again.
        let held = cache.get(
            &mut fonts,
            StyledText::new(text, &style),
            1.0,
            TextBounds::default(),
        );
        let narrow = cache.get(
            &mut fonts,
            StyledText::new(text, &style),
            1.0,
            TextBounds::width(60.0),
        );
        for (bounds, before) in [
            (TextBounds::default(), &held),
            (TextBounds::width(60.0), &narrow),
        ] {
            let again = cache.get(&mut fonts, StyledText::new(text, &style), 1.0, bounds);
            assert!(Arc::ptr_eq(before, &again));
        }
        for width in 100..200 {
            cache.get(
                &mut fonts,
                StyledText::new(text, &style),
                1.0,
                TextBounds::width(width as f32),
            );
        }
        let kept: usize = (cache
            .texts
            .values()
            .flat_map(|entry| entry.others.iter().chain([&entry.layout])))
        .map(|layout| layout.memory())
        .sum();
        assert_eq!(cache.memory(), kept);
        assert_eq!(
            cache
                .texts
                .values()
                .map(|entry| entry.others.len())
                .sum::<usize>(),
            OTHER_BOXES
        );
        // With room for one box alone.
        let mut cache = TextCache::new(held.memory() + 1);
        for width in [60.0, 70.0, 60.0, 70.0, 60.0] {
            cache.get(
                &mut fonts,
                StyledText::new(text, &style),
                1.0,
                TextBounds::width(width),
            );
        }
        assert!(cache.texts.values().all(|entry| entry.others.is_empty()));
    }

    #[test]
    fn a_text_kept_in_several_boxes_stays_within_the_budget() {
        let mut fonts = Fonts::new();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/NotoSans.ttf");
        fonts
            .register(std::fs::read(path).expect("a test font"))
            .expect("a font");
        let style = TextStyle {
            fonts: vec!["Noto Sans".to_owned()],
            ..TextStyle::default()
        };
        // Many lines take more than one.
        let text = "one two three four ".repeat(50);
        let of_one_line = fonts.lay_out(StyledText::new(&text, &style), 1.0, TextBounds::default());
        let budget = 4 * of_one_line.memory() + 10;
        let mut cache = TextCache::new(budget);
        for width in [9000.0, 9001.0, 9002.0, 9003.0, 20.0, 21.0, 22.0, 23.0] {
            cache.get(
                &mut fonts,
                StyledText::new(&text, &style),
                1.0,
                TextBounds::width(width),
            );
            assert!(cache.memory() <= budget, "{width}");
        }
    }

    /// A number below `most`, another at each call.
    fn random(seed: &mut u64, most: usize) -> usize {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed % most as u64) as usize
    }

    fn fonts() -> (Fonts, TextStyle) {
        let mut fonts = Fonts::new();
        let mut names = Vec::new();
        for file in ["NotoSans.ttf", "NotoSansHebrew.ttf"] {
            let path = format!("{}/tests/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
            let bytes = std::fs::read(path).expect("a test font");
            names.extend(fonts.register(bytes).expect("a font"));
        }
        (fonts, TextStyle::new(names, 14.0))
    }

    /// The same lines, glyphs and paragraphs at the same places.
    fn assert_same(one: &TextLayout, other: &TextLayout, case: &str) {
        assert_eq!(one.text(), other.text(), "{case}");
        assert!(one.lines().eq(other.lines()), "{case}: the lines");
        assert!(one.runs().eq(other.runs()), "{case}: the glyphs");
        let places = |layout: &TextLayout| -> Vec<_> {
            let paragraphs = layout.paragraphs();
            paragraphs
                .map(|each| (each.text(), each.top(), each.bottom()))
                .collect()
        };
        assert_eq!(places(one), places(other), "{case}");
        assert_eq!(
            (
                one.width(),
                one.height(),
                one.reach(),
                one.is_right_to_left()
            ),
            (
                other.width(),
                other.height(),
                other.reach(),
                other.is_right_to_left()
            ),
            "{case}"
        );
    }

    /// A style whose numbers are not ones is still the same style: its text is found again, and what of it waits is
    /// laid out once.
    #[test]
    fn a_long_text_whose_size_is_not_a_number_is_found_again() {
        let (mut fonts, style) = fonts();
        let style = TextStyle {
            size: f32::NAN,
            ..style
        };
        let text = "Every panel can be docked.\n".repeat(400);
        let text = StyledText::new(&text, &style);
        let bounds = TextBounds::width(200.0);
        let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
        let started = cache.get_started(&mut fonts, text, 1.0, bounds);
        assert!(started.waits());
        let again = cache.get_started(&mut fonts, text, 1.0, bounds);
        assert!(Arc::ptr_eq(&started, &again));
        let more = cache.lay_out_more(&mut fonts, text, 1.0, bounds, &[399], 0);
        assert!(!more.expect("the last waited").layout.is_waiting(399));
        let more = cache.lay_out_more(&mut fonts, text, 1.0, bounds, &[399], 0);
        assert!(more.is_none());
    }

    /// Whatever was typed, taken out or seen before, in whichever box, a long text edited is laid out as it is from
    /// nothing.
    #[test]
    fn a_long_text_edited_at_random_is_laid_out_as_from_nothing() {
        const PIECES: [&str; 12] = [
            "a letter ",
            "\n",
            "\r",
            "\r\n",
            "\u{2029}",
            "\n\n\n",
            "\u{2028}",
            "é",
            "\u{2026}",
            "של העצים ",
            "Every panel can be docked, and each of them moved.\n",
            "\u{2067}",
        ];
        let (mut fonts, style) = fonts();
        let alignments = [Alignment::Start, Alignment::Center];
        let mut seed = 0x1234_5678_9abc_def1;
        for alignment in alignments {
            let style = TextStyle {
                line_height: 1.3,
                alignment,
                ..style.clone()
            };
            let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
            let mut text = PIECES[10].repeat(200);
            for edit in 0..120 {
                let mut at = random(&mut seed, text.len() + 1);
                while !text.is_char_boundary(at) {
                    at -= 1;
                }
                // Half of the edits at the end, where a text streams in.
                let at = if random(&mut seed, 2) == 0 {
                    text.len()
                } else {
                    at
                };
                let mut end = (at + random(&mut seed, 60)).min(text.len());
                while !text.is_char_boundary(end) {
                    end -= 1;
                }
                let taken_out = if random(&mut seed, 3) == 0 {
                    at..end.max(at)
                } else {
                    at..at
                };
                text.replace_range(taken_out, PIECES[random(&mut seed, PIECES.len())]);
                let styled = StyledText::new(&text, &style);
                let bounds = match random(&mut seed, 3) {
                    0 => TextBounds::default(),
                    1 => TextBounds::width(200.0),
                    _ => TextBounds::width(201.0),
                };
                let started = cache.get_started(&mut fonts, styled, 1.0, bounds);
                let count = started.paragraphs().count();
                let seen: Vec<usize> = (0..5).map(|_| random(&mut seed, count)).collect();
                if let Some(more) =
                    cache.lay_out_more(&mut fonts, styled, 1.0, bounds, &seen, seen[0])
                {
                    assert!(seen.iter().all(|&each| !more.layout.is_waiting(each)));
                }
                if edit % 4 == 0 {
                    for bounds in [bounds, TextBounds::width(150.0)] {
                        let whole = cache.get(&mut fonts, styled, 1.0, bounds);
                        let anew = fonts.lay_out(styled, 1.0, bounds);
                        assert_same(&whole, &anew, &format!("edit {edit} in {bounds:?}"));
                    }
                }
            }
        }
    }

    /// A letter typed in a long text, and a few added at its end, lay out the paragraph that they change, in each of
    /// the boxes that the text is asked in.
    #[test]
    fn an_edit_of_a_long_text_lays_out_its_paragraph_alone() {
        let (mut fonts, style) = fonts();
        let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
        let mut text = "Every panel can be docked, and each of them moved.\n".repeat(2000);
        let boxes = [TextBounds::default(), TextBounds::width(200.0)];
        let mut before: Vec<Arc<TextLayout>> = (boxes.iter())
            .map(|&each| cache.get(&mut fonts, StyledText::new(&text, &style), 1.0, each))
            .collect();
        for (at, piece) in [
            (51_000, "a"),
            (0, "b"),
            (51_001, "\n"),
            (usize::MAX, "c"),
            (usize::MAX, " d\n"),
        ] {
            text.insert_str(at.min(text.len()), piece);
            for (before, &bounds) in before.iter_mut().zip(&boxes) {
                let styled = StyledText::new(&text, &style);
                let after = cache.get_started(&mut fonts, styled, 1.0, bounds);
                assert!(!after.waits(), "{piece:?}");
                let made = after.laid_out_anew(before);
                assert!(made <= 2, "{made} paragraphs for {piece:?}");
                *before = after;
            }
        }
    }

    /// Of a text pasted whole, the start is laid out, by which the rest is estimated, close to what it takes.
    #[test]
    fn what_nobody_sees_of_a_long_text_waits_at_about_its_height() {
        let (mut fonts, style) = fonts();
        let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
        let text =
            "Every panel can be docked, and each of them moved.\n\nThen closed\n".repeat(1500);
        let styled = StyledText::new(&text, &style);
        let bounds = TextBounds::width(200.0);
        let started = cache.get_started(&mut fonts, styled, 1.0, bounds);
        assert!(started.waits());
        let laid_out = |layout: &TextLayout| -> usize {
            let paragraphs = layout.paragraphs().filter(|each| each.lines().is_some());
            paragraphs.map(|each| each.text().len()).sum()
        };
        assert!(laid_out(&started) <= 4096, "{}", laid_out(&started));
        let whole = cache.get(&mut fonts, styled, 1.0, bounds);
        assert_eq!(laid_out(&whole), text.len());
        let share = started.height() / whole.height();
        assert!((0.8..1.2).contains(&share), "{share}");
        // Kept apart from the others, whatever the budget.
        assert_eq!(cache.memory(), 0);
    }

    #[test]
    fn long_texts_go_once_nothing_holds_them_but_the_last_ones() {
        let (mut fonts, style) = fonts();
        let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
        let mut held = Vec::new();
        for number in 0..20 {
            let text = format!("{number} ").repeat(1000);
            let styled = StyledText::new(&text, &style);
            let layout = cache.get(&mut fonts, styled, 1.0, TextBounds::width(200.0));
            if number < 3 {
                held.push(layout);
            }
        }
        assert_eq!(cache.len(), held.len() + LONG_KEPT);
        for layout in &held {
            let styled = StyledText::new(layout.text(), &style);
            let again = cache.get(&mut fonts, styled, 1.0, TextBounds::width(200.0));
            assert!(Arc::ptr_eq(layout, &again));
        }
    }
}
