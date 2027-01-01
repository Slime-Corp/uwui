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
    long: Vec<LongText>,
}

/// A long text in each of the last boxes that it was asked in, the latest last.
#[derive(Clone, Default)]
struct LongText(Vec<Arc<TextLayout>>);

/// The long text of an element, laid out for it alone: what a person saw of it, and how tall the rest was taken for,
/// which another that shows the same text does not change.
#[derive(Clone, Default)]
pub(crate) struct ShownText {
    now: LongText,
    /// Its text before it last changed, in the boxes that it is not asked for in yet, or not any more.
    before: LongText,
}

/// In how many boxes an element keeps its long text: a layout asks how wide it is at least and at most, and in the
/// width that it gives it, more than one where boxes that share their room hold each other.
const BOXES_OF_ELEMENT: usize = 6;

/// Whether two boxes are one: a width that is not a number is the same as itself.
fn same_box(one: TextBounds, other: TextBounds) -> bool {
    let bits = |bounds: TextBounds| bounds.width.map(f32::to_bits);
    bits(one) == bits(other) && one.max_lines == other.max_lines
}

impl ShownText {
    /// The one in the box `bounds`.
    pub(crate) fn in_box(&self, bounds: TextBounds) -> Option<&Arc<TextLayout>> {
        self.now.in_box(bounds)
    }

    /// The box of those that it is laid out in which is `width` logical pixels wide, but for what a sum loses.
    pub(crate) fn close_to(&self, width: f32) -> Option<TextBounds> {
        let mut boxes = self.now.0.iter().rev().map(|each| each.bounds());
        boxes.find(|bounds| (bounds.width).is_some_and(|each| (each - width).abs() < 0.01))
    }

    /// Puts `layout`, of the same text, in the place of the one in its box.
    pub(crate) fn put(&mut self, layout: Arc<TextLayout>) {
        self.now.put_within(layout, BOXES_OF_ELEMENT);
    }

    /// Whether it still holds layouts from before its text changed.
    pub(crate) fn holds_before(&self) -> bool {
        !self.before.0.is_empty()
    }

    /// Lets go of the layouts from before its text changed, once it was laid out since; whether it did.
    pub(crate) fn forget_before(&mut self) -> bool {
        let laid_out = !self.now.0.is_empty();
        if laid_out {
            self.before.0.clear();
        }
        laid_out
    }

    /// Keeps of it what serves `text` at `scale`, another than it holds: all but where its style is another.
    fn change_to(&mut self, text: StyledText<'_>, scale: f32) {
        let LongText(now) = std::mem::take(&mut self.now);
        for layout in now {
            self.before.put_within(layout, BOXES_OF_ELEMENT);
        }
        let shares = |layout: &Arc<TextLayout>| layout.bytes_shared(text.text()) > 0;
        if !self.before.is_styled(text, scale) || !self.before.0.last().is_some_and(shares) {
            self.before.0.clear();
        }
    }

    /// What `text` is laid out from in the box `bounds`, its own beside `same`, which others laid out.
    fn kin<'a>(&'a self, bounds: TextBounds, same: Option<&'a TextLayout>) -> Option<Kin<'a>> {
        let in_box = self.before.in_box(bounds);
        let closest = self.now.0.last().or(in_box).or(self.before.0.last())?;
        Some(Kin {
            closest: Some(closest),
            in_box: in_box.map(|layout| &**layout),
            same,
        })
    }
}

impl LongText {
    fn in_box(&self, bounds: TextBounds) -> Option<&Arc<TextLayout>> {
        (self.0.iter()).rfind(|each| same_box(each.bounds(), bounds))
    }

    /// Puts `layout` in the place of the one in its box, the latest from then on, among `most` at most.
    fn put_within(&mut self, layout: Arc<TextLayout>, most: usize) {
        (self.0).retain(|each| !same_box(each.bounds(), layout.bounds()));
        self.0.push(layout);
        if self.0.len() > most {
            self.0.remove(0);
        }
    }

    /// Whether it is `text` at `scale`.
    fn is(&self, text: StyledText<'_>, scale: f32) -> bool {
        let same = |latest: &Arc<TextLayout>| latest.text() == text.text();
        self.0.last().is_some_and(same) && self.is_styled(text, scale)
    }

    fn is_styled(&self, text: StyledText<'_>, scale: f32) -> bool {
        // As the short ones are found: a number that is not one is the same as itself.
        let styled = |style, scale| Lookup::new(StyledText::new("", style), scale);
        let latest = self.0.last();
        latest.is_some_and(|latest| {
            styled(latest.style(), latest.scale()) == styled(text.style(), scale)
        })
    }

    fn is_held(&self) -> bool {
        self.0.iter().any(|layout| Arc::strong_count(layout) > 1)
    }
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
            let layout = self.long(fonts, text, scale, bounds, None);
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

    /// [`TextCache::get`] for an element, which holds its text in `held` where it is long: some of its paragraphs may
    /// wait then for [`TextCache::lay_out_more`] ([`TextLayout::waits`]).
    pub(crate) fn get_started(
        &mut self,
        fonts: &mut Fonts,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
        held: &mut Option<Box<ShownText>>,
    ) -> Arc<TextLayout> {
        if !is_long(text.text()) {
            *held = None;
            return self.get(fonts, text, scale, bounds);
        }
        let held = held.get_or_insert_default();
        if !held.now.is(text, scale) {
            held.change_to(text, scale);
        } else if let Some(layout) = held.in_box(bounds) {
            return Arc::clone(layout);
        }
        let layout = Arc::clone(self.long(fonts, text, scale, bounds, Some(held)));
        held.put(Arc::clone(&layout));
        layout
    }

    /// `layout`, a long text, with its paragraphs `wanted` laid out; none where none of them waits.
    pub(crate) fn lay_out_more(
        &mut self,
        fonts: &mut Fonts,
        layout: &Arc<TextLayout>,
        wanted: &[usize],
    ) -> Option<Arc<TextLayout>> {
        let waits = |&&paragraph: &&usize| layout.is_waiting(paragraph);
        let wanted: Vec<usize> = wanted.iter().filter(waits).copied().collect();
        if wanted.is_empty() {
            return None;
        }
        let text = StyledText::new(layout.text(), layout.style());
        let kept = (self.long.iter_mut()).rfind(|kept| kept.is(text, layout.scale()));
        let mut more = TextLayout::clone(layout);
        for other in kept.iter().flat_map(|kept| kept.0.iter().rev()) {
            more.take_these(other, &wanted);
        }
        more.lay_out_these(fonts, wanted);
        let more = Arc::new(more);
        if let Some(kept) = kept
            && kept.in_box(more.bounds()).is_some()
        {
            kept.put_within(Arc::clone(&more), OTHER_BOXES + 1);
        }
        Some(more)
    }

    /// The long text `text` in the box `bounds`, the last of [`TextCache::long`] from then on: kept, or its start
    /// laid out with what those close to it have laid out. `own` is what the element that asks held until then: what
    /// its text keeps of it stays as it is there, laid out or not, whatever others saw of the same text.
    fn long(
        &mut self,
        fonts: &mut Fonts,
        text: StyledText<'_>,
        scale: f32,
        bounds: TextBounds,
        own: Option<&ShownText>,
    ) -> &mut Arc<TextLayout> {
        let at = self.long.iter().rposition(|long| long.is(text, scale));
        let mut entry = at.map(|at| self.long.remove(at)).unwrap_or_default();
        let kept = entry.in_box(bounds);
        let own = own.and_then(|own| own.kin(bounds, kept.map(|kept| &**kept)));
        let layout = if let Some(own) = own {
            Arc::new(fonts.lay_out_start(text, scale, bounds, own))
        } else if let Some(kept) = kept {
            Arc::clone(kept)
        } else {
            let (mut closest, mut in_box) = (None, None);
            for long in self.long.iter().rev().take(KIN_LOOKED_AT) {
                if !long.is_styled(text, scale) {
                    continue;
                }
                let latest = long.0.last().expect("one box at least");
                let shared = latest.bytes_shared(text.text());
                if shared == 0 {
                    continue;
                }
                let same_box = long.in_box(bounds);
                let better = |than: &Option<(usize, &Arc<TextLayout>)>| {
                    than.as_ref().is_none_or(|(most, _)| shared > *most)
                };
                if let Some(same_box) = same_box
                    && better(&in_box)
                {
                    in_box = Some((shared, same_box));
                }
                if better(&closest) {
                    closest = Some((shared, same_box.unwrap_or(latest)));
                }
            }
            let of_same_text = entry.0.last();
            let kin = Kin {
                closest: (of_same_text.or(closest.map(|(_, layout)| layout)))
                    .map(|layout| &**layout),
                in_box: in_box.map(|(_, layout)| &**layout),
                same: None,
            };
            Arc::new(fonts.lay_out_start(text, scale, bounds, kin))
        };
        entry.put_within(layout, OTHER_BOXES + 1);
        self.long.push(entry);
        self.forget_long();
        let LongText(boxes) = self.long.last_mut().expect("pushed above");
        boxes.last_mut().expect("one box at least")
    }

    /// Lets go of the long texts that nothing holds any more, but the last ones asked for.
    pub(crate) fn forget_long(&mut self) {
        let mut old = self.long.len().saturating_sub(LONG_KEPT);
        self.long.retain(|long| {
            let is_old = old > 0;
            old = old.saturating_sub(1);
            !is_old || long.is_held()
        });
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
        let mut held = None;
        let started = cache.get_started(&mut fonts, text, 1.0, bounds, &mut held);
        assert!(started.waits());
        let again = cache.get_started(&mut fonts, text, 1.0, bounds, &mut held);
        assert!(Arc::ptr_eq(&started, &again));
        let more = cache.lay_out_more(&mut fonts, &started, &[399]);
        let more = more.expect("the last waited");
        assert!(!more.is_waiting(399));
        assert!(cache.lay_out_more(&mut fonts, &more, &[399]).is_none());
    }

    /// What an element saw of its text stays laid out for it as the text changes, and changes back: its height is
    /// never estimated again. Another that shows the same text saw nothing of it.
    #[test]
    fn what_an_element_saw_of_a_long_text_stays_laid_out() {
        let (mut fonts, style) = fonts();
        let text = "Every panel can be docked.\n".repeat(400);
        let longer = text.clone() + "a letter";
        let bounds = TextBounds::width(200.0);
        let mut cache = TextCache::new(TEXT_CACHE_BUDGET);
        let (mut held, mut other) = (None, None);
        let (close, longest) = (longer.clone() + "s of the", longer.clone() + "s of them");
        let mut closer = None;
        for (text, element) in [
            (&text, &mut held),
            (&text, &mut other),
            (&close, &mut closer),
        ] {
            let text = StyledText::new(text, &style);
            cache.get_started(&mut fonts, text, 1.0, bounds, element);
        }
        for (text, seen) in [(&longer, 300), (&text, 200), (&longer, 250)] {
            let text = StyledText::new(text, &style);
            let layout = cache.get_started(&mut fonts, text, 1.0, bounds, &mut held);
            let more = cache.lay_out_more(&mut fonts, &layout, &[seen]);
            (held.as_mut().expect("a long text")).put(more.expect("it waited"));
        }
        let text = StyledText::new(&text, &style);
        let layout = cache.get_started(&mut fonts, text, 1.0, bounds, &mut held);
        assert!([200, 250, 300].iter().all(|&seen| !layout.is_waiting(seen)));
        let layout = cache.get_started(&mut fonts, text, 1.0, bounds, &mut other);
        assert!([200, 250, 300].iter().all(|&seen| layout.is_waiting(seen)));
        // Nor does one closer to the text that comes, of which less was seen, take its place.
        let text = StyledText::new(&longest, &style);
        let layout = cache.get_started(&mut fonts, text, 1.0, bounds, &mut held);
        assert!([200, 250, 300].iter().all(|&seen| !layout.is_waiting(seen)));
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
            // Two elements that show it, each of which saw its own of it.
            let mut held = [None, None];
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
                let element = &mut held[random(&mut seed, 2)];
                let started = cache.get_started(&mut fonts, styled, 1.0, bounds, element);
                let count = started.paragraphs().count();
                let seen: Vec<usize> = (0..5).map(|_| random(&mut seed, count)).collect();
                if let Some(more) = cache.lay_out_more(&mut fonts, &started, &seen) {
                    assert!(seen.iter().all(|&each| !more.is_waiting(each)));
                    element.as_mut().expect("a long text").put(more);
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
        let (mut held, mut before) = (None, Vec::new());
        for &bounds in &boxes {
            let styled = StyledText::new(&text, &style);
            let layout = cache.get_started(&mut fonts, styled, 1.0, bounds, &mut held);
            let all: Vec<usize> = (0..layout.paragraphs().count()).collect();
            let all = cache.lay_out_more(&mut fonts, &layout, &all);
            let all = all.expect("some waited");
            (held.as_mut().expect("a long text")).put(Arc::clone(&all));
            before.push(all);
        }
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
                let after = cache.get_started(&mut fonts, styled, 1.0, bounds, &mut held);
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
        let started = cache.get_started(&mut fonts, styled, 1.0, bounds, &mut None);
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
