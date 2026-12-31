//! A list fed by its changes.

use std::any::Any;
use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use super::graph::{At, Handle, Id, Written};
use super::{borrowed, borrowed_mut, making, to_write};

/// A list of values, each under a key of its own, whose changes cost what they change and not the list:
/// what reads one value runs again as that value changes, what reads the order as the order does.
///
/// It feeds an [`Element::list`](crate::tree::Element::list), of which only the rows that show are built:
///
/// ```
/// # use uwui::signals::SignalList;
/// # use uwui::tree::{Children, Element};
/// fn songs(children: &mut Children<'_>, songs: SignalList<u64, String>) {
///     let list = Element::list(move || songs.len(), 24.0);
///     children.live("songs", list, move |children| {
///         for row in children.rows() {
///             let Some(song) = songs.key_at(row) else { break };
///             let title = move || songs.get(&song).unwrap_or_default();
///             children.add(row, Element::label(title), |_| {});
///         }
///     });
/// }
/// ```
///
/// A song renamed draws its label again; one added or moved builds again the rows that show. It is a
/// handle, copied as a [`Signal`](super::Signal), goes with what makes it, and panics as one where it is
/// read once gone; a write then changes nothing.
pub struct SignalList<K, T> {
    /// Its source is that of its order, and of which keys it holds.
    handle: Handle,
    of: PhantomData<*const (K, T)>,
}

impl<K, T> Clone for SignalList<K, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, T> Copy for SignalList<K, T> {}

impl<K, T> PartialEq for SignalList<K, T> {
    fn eq(&self, other: &Self) -> bool {
        self.handle == other.handle
    }
}

impl<K, T> Eq for SignalList<K, T> {}

impl<K, T> fmt::Debug for SignalList<K, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "SignalList made at {}", self.handle.made())
    }
}

/// What a list holds.
struct Entries<K, T> {
    by_key: HashMap<K, Entry<T>>,
    order: Order<K>,
}

struct Entry<T> {
    value: T,
    /// What read it, once something did.
    source: Cell<Option<Id>>,
    /// The run of the order that holds its key.
    run: u32,
    written: Written,
}

/// The sources that a change is told to.
#[derive(Default)]
struct Told {
    /// The order, changed in part.
    order: bool,
    /// The order, given anew.
    whole: bool,
    entries: Vec<Id>,
    /// The entries given the value that they held, which are an agent's no more.
    again: Vec<Id>,
}

impl Told {
    fn entry<T>(&mut self, entry: &Entry<T>) {
        self.entries.extend(entry.source.get());
    }

    /// `entry` was given `now` the value that it held.
    fn confirmed<T>(&mut self, entry: &mut Entry<T>, now: Written) {
        if entry.written.confirmed(now) {
            self.again.extend(entry.source.get());
        }
    }
}

impl<K: Clone + Eq + Hash + 'static, T: 'static> SignalList<K, T> {
    /// A list of `entries`, in their order; of two of one key, the later stays, at its place.
    ///
    /// # Panics
    ///
    /// Outside a view and [`Ui::in_scope`](crate::tree::Ui::in_scope).
    #[track_caller]
    #[must_use]
    pub fn new(entries: impl IntoIterator<Item = (K, T)>) -> Self {
        let at = Location::caller();
        let graph = making("a list of signals", at);
        let held = Entries::of(entries, || graph.written_now());
        Self {
            handle: graph.signal(Rc::new(RefCell::new(held)), at),
            of: PhantomData,
        }
    }

    /// How many entries it holds; what runs now follows the order.
    #[track_caller]
    #[must_use]
    pub fn len(&self) -> usize {
        self.read(Location::caller(), |held| held.order.len)
    }

    /// Whether it holds none; what runs now follows the order.
    #[track_caller]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.read(Location::caller(), |held| held.order.len == 0)
    }

    /// The key at `place`, from 0; none past the end. What runs now follows the order.
    #[track_caller]
    #[must_use]
    pub fn key_at(&self, place: usize) -> Option<K> {
        self.read(Location::caller(), |held| held.order.key_at(place).cloned())
    }

    /// The place of `key`, from 0; none where the list does not hold it. What runs now follows the order.
    #[track_caller]
    #[must_use]
    pub fn place_of(&self, key: &K) -> Option<usize> {
        self.read(Location::caller(), |held| held.place_of(key))
    }

    /// The value of `key`, which alone what runs now follows; none where the list does not hold it.
    #[track_caller]
    #[must_use]
    pub fn get(&self, key: &K) -> Option<T>
    where
        T: Clone,
    {
        self.value(Location::caller(), key, T::clone)
    }

    /// Reads the value of `key` in place, which alone what runs now follows; none where the list does not
    /// hold it.
    #[track_caller]
    pub fn with<R>(&self, key: &K, read: impl FnOnce(&T) -> R) -> Option<R> {
        self.value(Location::caller(), key, read)
    }

    /// Adds `value` under `key` at the end, as [`SignalList::insert`] does.
    #[track_caller]
    pub fn push(&self, key: K, value: T) -> Option<T> {
        self.insert_at(Location::caller(), usize::MAX, key, value)
    }

    /// Adds `value` under `key` at `place`, or at the end past it. A key that the list holds already moves
    /// there, the place counted without it, and its value before is given.
    #[track_caller]
    pub fn insert(&self, place: usize, key: K, value: T) -> Option<T> {
        self.insert_at(Location::caller(), place, key, value)
    }

    fn insert_at(&self, at: At, place: usize, key: K, value: T) -> Option<T> {
        self.write(at, |held, told, now| {
            let before = held.remove(&key, told);
            let source = before.as_ref().and_then(|before| before.source.get());
            held.insert(place, key, value, (source, now));
            told.order = true;
            before
        })
        .flatten()
        .map(|before| self.taken(before))
    }

    /// Gives `key` the value `value`, told to what reads it unless it held an equal one; whether the list
    /// holds that key.
    #[track_caller]
    pub fn set(&self, key: &K, value: T) -> bool
    where
        T: PartialEq,
    {
        let before = self.write(Location::caller(), |held, told, now| {
            let entry = held.by_key.get_mut(key)?;
            if entry.value == value {
                told.confirmed(entry, now);
            } else {
                entry.written = now;
                told.entry(entry);
            }
            Some(std::mem::replace(&mut entry.value, value))
        });
        before.flatten().is_some()
    }

    /// Changes the value of `key` in place by `change`, told to what reads it whatever the change; none
    /// where the list does not hold that key.
    #[track_caller]
    pub fn update<R>(&self, key: &K, change: impl FnOnce(&mut T) -> R) -> Option<R> {
        let at = Location::caller();
        let before = self.write(at, |held, _, _| Some(held.by_key.get(key)?.written));
        self.read_by(before.flatten()?);
        self.write(at, |held, told, now| {
            let entry = held.by_key.get_mut(key)?;
            told.entry(entry);
            entry.written = now.in_part(entry.written);
            Some(change(&mut entry.value))
        })
        .flatten()
    }

    /// Takes `key` out, and gives its value; none where the list does not hold it.
    #[track_caller]
    pub fn remove(&self, key: &K) -> Option<T> {
        self.write(Location::caller(), |held, told, _| {
            let entry = held.remove(key, told)?;
            told.order = true;
            Some(entry)
        })
        .flatten()
        .map(|entry| self.taken(entry))
    }

    /// The value of an entry taken out, which what runs now reads.
    fn taken(&self, entry: Entry<T>) -> T {
        self.read_by(entry.written);
        entry.value
    }

    /// What runs now read an entry `written` so.
    fn read_by(&self, written: Written) {
        if let Some(graph) = self.handle.graph() {
            graph.read(written);
        }
    }

    /// Moves `key` to `place`, counted without it, or to the end past it; whether the list holds that key.
    #[track_caller]
    pub fn move_to(&self, key: &K, place: usize) -> bool {
        self.write(Location::caller(), |held, told, _| {
            if held.place_of(key) == Some(place) {
                return true;
            }
            let Some(entry) = held.remove(key, &mut Told::default()) else {
                return false;
            };
            let kept = (entry.source.get(), entry.written);
            held.insert(place, key.clone(), entry.value, kept);
            told.order = true;
            true
        })
        .unwrap_or(false)
    }

    /// Puts `entries` in place of all that it holds, as [`SignalList::new`] reads them: told to what reads
    /// a value that is another, and to what reads the order where it is. It costs the whole list: for one
    /// that its source gives whole.
    #[track_caller]
    pub fn replace(&self, entries: impl IntoIterator<Item = (K, T)>)
    where
        T: PartialEq,
    {
        // The program's own iterator runs before anything is borrowed.
        let at = Location::caller();
        let Some(graph) = self.handle.graph() else {
            // It says so.
            self.write(at, |_, _, _| ());
            return;
        };
        let mut after = Entries::of(entries, || graph.written_now());
        let mut same_order = false;
        let before = self.write(at, |held, told, now| {
            for (key, entry) in &held.by_key {
                let Some(given) = after.by_key.get_mut(key) else {
                    told.entry(entry);
                    continue;
                };
                given.source.set(entry.source.get());
                if given.value == entry.value {
                    given.written = entry.written;
                    told.confirmed(given, now);
                } else {
                    told.entry(entry);
                }
            }
            same_order = held.order.keys().eq(after.order.keys());
            told.whole = !same_order;
            std::mem::replace(held, after)
        });
        if same_order {
            self.handle.confirmed();
        }
        drop(before);
    }

    /// Takes every entry out.
    #[track_caller]
    pub fn clear(&self) {
        let before = self.write(Location::caller(), |held, told, now| {
            for entry in held.by_key.values() {
                told.entry(entry);
            }
            told.whole = held.order.len > 0;
            std::mem::replace(held, Entries::of([], || now))
        });
        drop(before);
    }

    /// Reads its order, which what runs now follows.
    fn read<R>(&self, at: At, read: impl FnOnce(&Entries<K, T>) -> R) -> R {
        let value = self.handle.value(at, true);
        read(&Self::entries(borrowed(&value, &self.handle, at)))
    }

    fn entries(held: Ref<'_, dyn Any>) -> Ref<'_, Entries<K, T>> {
        Ref::map(held, |held| {
            held.downcast_ref().expect("the entries of its type")
        })
    }

    fn value<R>(&self, at: At, key: &K, read: impl FnOnce(&T) -> R) -> Option<R> {
        let graph = self.handle.graph_read(at);
        let value = self.handle.held(&graph);
        let held = Self::entries(borrowed(&value, &self.handle, at));
        let Some(entry) = held.by_key.get(key) else {
            // It is there once the list holds its key.
            drop(held);
            self.handle.value(at, true);
            return None;
        };
        graph.followed_entry(&entry.source, self.handle.made(), at);
        graph.read(entry.written);
        Some(read(&entry.value))
    }

    /// Runs `change`, then tells what it says. None once the list is gone.
    fn write<R>(
        &self,
        at: At,
        change: impl FnOnce(&mut Entries<K, T>, &mut Told, Written) -> R,
    ) -> Option<R> {
        let value = to_write(&self.handle, at)?;
        let now = self.handle.graph()?.written_now();
        let mut told = Told::default();
        let given = {
            let mut held = borrowed_mut(&value, &self.handle, at);
            let held = held.downcast_mut().expect("the entries of its type");
            change(held, &mut told, now)
        };
        if let Some(graph) = self.handle.graph() {
            for entry in told.entries {
                graph.changed(entry);
            }
            for entry in told.again {
                graph.told_again(entry);
            }
        }
        if told.whole {
            self.handle.changed();
        } else if told.order {
            self.handle.changed_in_part();
        }
        Some(given)
    }
}

impl<K: Clone + Eq + Hash, T> Entries<K, T> {
    fn of(entries: impl IntoIterator<Item = (K, T)>, now: impl Fn() -> Written) -> Self {
        let mut held = Self {
            by_key: HashMap::new(),
            order: Order::new(),
        };
        for (key, value) in entries {
            held.remove(&key, &mut Told::default());
            held.insert(usize::MAX, key, value, (None, now()));
        }
        held
    }

    fn place_of(&self, key: &K) -> Option<usize> {
        self.order.place_in(self.by_key.get(key)?.run, key)
    }

    /// Adds a key that the list does not hold, with what read its value, and who wrote it.
    fn insert(&mut self, place: usize, key: K, value: T, (source, written): (Option<Id>, Written)) {
        let run = self
            .order
            .insert(place, key.clone(), &mut runs_of(&mut self.by_key));
        let entry = Entry {
            value,
            source: Cell::new(source),
            run,
            written,
        };
        self.by_key.insert(key, entry);
    }

    fn remove(&mut self, key: &K, told: &mut Told) -> Option<Entry<T>> {
        let entry = self.by_key.remove(key)?;
        told.entry(&entry);
        self.order
            .remove(entry.run, key, &mut runs_of(&mut self.by_key));
        Some(entry)
    }
}

/// What notes, in the entry of a key, the run of the order that it moved to.
fn runs_of<K: Eq + Hash, T>(by_key: &mut HashMap<K, Entry<T>>) -> impl FnMut(&K, u32) {
    |key, run| {
        if let Some(entry) = by_key.get_mut(key) {
            entry.run = run;
        }
    }
}

/// The most keys of a run, cut in two past it.
const MOST_OF_RUN: usize = 512;

/// Keys in their order, held in short runs, so that a key is added, taken out, or found from its place, or
/// its place from it, at the cost of a run and of how many runs there are, not of the list.
struct Order<K> {
    runs: Vec<Run<K>>,
    len: usize,
    next_run: u32,
}

struct Run<K> {
    /// The number that its keys' entries name it by.
    number: u32,
    keys: Vec<K>,
}

impl<K: Clone + Eq> Order<K> {
    fn new() -> Self {
        Self {
            runs: Vec::new(),
            len: 0,
            next_run: 0,
        }
    }

    fn keys(&self) -> impl Iterator<Item = &K> {
        self.runs.iter().flat_map(|run| &run.keys)
    }

    fn key_at(&self, mut place: usize) -> Option<&K> {
        for run in &self.runs {
            if let Some(key) = run.keys.get(place) {
                return Some(key);
            }
            place -= run.keys.len();
        }
        None
    }

    /// The place of `key`, which the run numbered `number` holds.
    fn place_in(&self, number: u32, key: &K) -> Option<usize> {
        let mut before = 0;
        for run in &self.runs {
            if run.number == number {
                return Some(before + run.keys.iter().position(|each| each == key)?);
            }
            before += run.keys.len();
        }
        None
    }

    fn new_run(&mut self, keys: Vec<K>) -> Run<K> {
        let number = self.next_run;
        self.next_run = self.next_run.wrapping_add(1);
        Run { number, keys }
    }

    /// Adds `key` at `place`, or at the end past it; gives the run that holds it. `moved` is told each
    /// other key that another run holds since.
    fn insert(&mut self, mut place: usize, key: K, moved: &mut impl FnMut(&K, u32)) -> u32 {
        place = place.min(self.len);
        self.len += 1;
        let Some(last) = self.runs.len().checked_sub(1) else {
            let run = self.new_run(vec![key]);
            let number = run.number;
            self.runs.push(run);
            return number;
        };
        let mut at = 0;
        while at < last && place > self.runs[at].keys.len() {
            place -= self.runs[at].keys.len();
            at += 1;
        }
        if self.runs[at].keys.len() == MOST_OF_RUN {
            // A list filled from its start, or by its end, leaves its runs nearly full.
            let cut = if at == last && place == MOST_OF_RUN {
                MOST_OF_RUN
            } else {
                MOST_OF_RUN / 2
            };
            let keys = self.runs[at].keys.split_off(cut);
            let run = self.new_run(keys);
            for key in &run.keys {
                moved(key, run.number);
            }
            self.runs.insert(at + 1, run);
            if place > cut || cut == MOST_OF_RUN {
                place -= cut;
                at += 1;
            }
        }
        let run = &mut self.runs[at];
        run.keys.insert(place, key);
        run.number
    }

    /// Takes `key` out of the run numbered `number`. A run left short takes the keys of the next, where
    /// both hold in one.
    fn remove(&mut self, number: u32, key: &K, moved: &mut impl FnMut(&K, u32)) {
        let Some(at) = self.runs.iter().position(|run| run.number == number) else {
            return;
        };
        let Some(place) = self.runs[at].keys.iter().position(|each| each == key) else {
            return;
        };
        self.runs[at].keys.remove(place);
        self.len -= 1;
        if self.runs[at].keys.is_empty() {
            self.runs.remove(at);
            return;
        }
        let short = self.runs[at].keys.len() < MOST_OF_RUN / 4;
        if short
            && let Some(next) = self.runs.get(at + 1)
            && self.runs[at].keys.len() + next.keys.len() <= MOST_OF_RUN / 2
        {
            let next = self.runs.remove(at + 1);
            for key in &next.keys {
                moved(key, number);
            }
            self.runs[at].keys.extend(next.keys);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number that looks random, the next of `seed`.
    fn next(seed: &mut u64) -> usize {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as usize
    }

    #[test]
    fn the_order_is_a_vecs_whatever_is_added_and_taken_out() {
        let mut seed = 7;
        let mut held: Entries<usize, usize> =
            Entries::of((0..3000).map(|key| (key, key)), Written::for_tests);
        let mut model: Vec<usize> = (0..3000).collect();
        for step in 0..12_000 {
            // It grows, then shrinks to nearly nothing.
            let grows = next(&mut seed) % 10 < if step < 5000 { 7 } else { 2 };
            if grows || model.is_empty() {
                let (place, key) = (next(&mut seed) % (model.len() + 1), 10_000 + step);
                held.insert(place, key, key, (None, Written::for_tests()));
                model.insert(place, key);
            } else {
                let key = model.remove(next(&mut seed) % model.len());
                let entry = held.remove(&key, &mut Told::default());
                assert_eq!(entry.map(|entry| entry.value), Some(key));
            }
            if step % 97 == 0 && !model.is_empty() {
                let place = next(&mut seed) % model.len();
                assert_eq!(held.order.key_at(place), Some(&model[place]));
                assert_eq!(held.place_of(&model[place]), Some(place));
                assert_eq!(held.order.key_at(model.len()), None);
            }
        }
        assert!(held.order.keys().eq(&model));
        assert_eq!(held.order.len, model.len());
        let runs = held.order.runs.len();
        assert!(runs <= 1 + model.len() / (MOST_OF_RUN / 8), "{runs} runs");
    }

    #[test]
    fn a_list_filled_by_its_end_fills_its_runs() {
        let held: Entries<usize, ()> =
            Entries::of((0..100_000).map(|key| (key, ())), Written::for_tests);
        assert_eq!(held.order.runs.len(), 100_000usize.div_ceil(MOST_OF_RUN));
        assert_eq!(held.place_of(&77_777), Some(77_777));
    }
}
