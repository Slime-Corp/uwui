//! Laid-out text kept from one frame to the next, within a budget.

use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::fonts::Fonts;
use super::layout::TextLayout;
use super::style::{StyledText, TextBounds};

/// The memory that a [`TextCache`] keeps its texts in by default, as [`TextLayout::memory`]
/// estimates it: 32 MiB, some 7 000 labels of 20 characters, or 200 paragraphs of 2 000 Latin
/// characters, 90 of Chinese.
pub const TEXT_CACHE_BUDGET: usize = 32 << 20;

/// In how many boxes a text is kept beside its last: a layout asks how wide it is in one or two, a
/// drawing asks for it in another, and each asks again as something else changes.
const OTHER_BOXES: usize = 3;

/// Laid-out texts, kept by their text, style and scale within a budget of memory: those used
/// least recently leave first. A text asked for again in another box keeps its shaping: its lines
/// are broken again, and, if that box cuts it, its start laid out again with the ellipsis
/// ([`TextLayout::set_bounds`]). Asked for in several boxes in turn, it is kept in the last few, while they
/// fit the budget. It is to be used with the same [`Fonts`] each time. It gives its texts shared, so that a
/// display list holds them without copying them; a text that one still holds is copied before it is laid
/// out again in another box.
pub struct TextCache {
    budget: usize,
    used: usize,
    /// The count of uses, which numbers each and orders the texts.
    clock: u64,
    texts: HashMap<Arc<Key>, Entry>,
    /// The texts by their last use, oldest first.
    uses: BTreeMap<u64, Arc<Key>>,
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

    /// The memory that the texts kept take, as [`TextLayout::memory`] estimates it.
    pub fn memory(&self) -> usize {
        self.used
    }

    /// How many texts are kept.
    pub fn len(&self) -> usize {
        self.texts.len()
    }

    /// Whether no text is kept.
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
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
    use crate::text::TextStyle;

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
        let text = "one two three four ".repeat(60);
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
}
