//! A list of rows each as tall as its content, which the person chooses among, several at once: the
//! rows built tell their heights, the others are guessed.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use slime_input::{Key as KeyPressed, NamedKey};
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec,
    Lent, MeaningCx, MountCx, Place, Refused, Rows, Stands, View, World, distinct,
};
use uwui::signals::Signal;
use uwui::tree::{Element, Key, Role};

/// The entries chosen, by their keys, built or not: the program's, which outlasts the list. Those
/// named, or all but those named, which the list may not know yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen {
    all: bool,
    named: HashSet<Key>,
}

impl Chosen {
    /// None.
    pub fn new() -> Self {
        Self::default()
    }

    /// All, what comes later too.
    pub fn all() -> Self {
        Self {
            all: true,
            named: HashSet::new(),
        }
    }

    /// Whether `key` is chosen.
    pub fn contains(&self, key: &Key) -> bool {
        self.named.contains(key) != self.all
    }

    /// Chooses `key`, or no more.
    pub fn set(&mut self, key: &Key, chosen: bool) {
        if chosen == self.all {
            self.named.remove(key);
        } else {
            self.named.insert(key.clone());
        }
    }

    /// How many of `count` entries are, those that `known` says are among them.
    pub fn count(&self, count: usize, known: impl Fn(&Key) -> bool) -> usize {
        let named = self.named.iter().filter(|key| known(key)).count();
        if self.all { count - named } else { named }
    }
}

impl FromIterator<Key> for Chosen {
    fn from_iter<I: IntoIterator<Item = Key>>(keys: I) -> Self {
        Self {
            all: false,
            named: keys.into_iter().collect(),
        }
    }
}

/// A feed, as the program describes it: it gives the rows that [`uwui::tree::Children::wanted`]
/// names, each as its child, as tall as it likes.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    /// Its entries, in their order.
    pub entries: Rc<[Key]>,
    /// How tall a row is taken to be until it is built, in logical pixels.
    pub guess: f32,
    /// Those chosen.
    pub chosen: Signal<Chosen>,
}

impl From<Feed> for Element {
    fn from(feed: Feed) -> Self {
        Self::behaviour(feed)
    }
}

/// The heights of rows in their order, summed as fast as one is changed.
#[derive(Debug, Default)]
struct Heights {
    each: Vec<f64>,
    /// A Fenwick tree of them.
    sums: Vec<f64>,
}

impl Heights {
    fn new(each: Vec<f64>) -> Self {
        let mut sums = vec![0.0; each.len() + 1];
        for at in 1..sums.len() {
            sums[at] += each[at - 1];
            let above = at + (at & at.wrapping_neg());
            if above < sums.len() {
                sums[above] += sums[at];
            }
        }
        Self { each, sums }
    }

    fn set(&mut self, at: usize, height: f64) {
        let by = height - self.each[at];
        self.each[at] = height;
        let mut at = at + 1;
        while at < self.sums.len() {
            self.sums[at] += by;
            at += at & at.wrapping_neg();
        }
    }

    /// Where the row `at` starts: the height of all before it.
    fn before(&self, mut at: usize) -> f64 {
        let mut sum = 0.0;
        while at > 0 {
            sum += self.sums[at];
            at &= at - 1;
        }
        sum
    }

    /// The row that holds the height `y`.
    fn at(&self, y: f64) -> usize {
        let (mut at, mut left) = (0, y);
        let mut step = self.sums.len().next_power_of_two();
        while step > 0 {
            if at + step < self.sums.len() && self.sums[at + step] <= left {
                at += step;
                left -= self.sums[at];
            }
            step /= 2;
        }
        at.min(self.each.len().saturating_sub(1))
    }
}

/// What a feed keeps.
#[derive(Debug)]
pub struct State {
    given: Rc<[Key]>,
    order: Vec<Key>,
    at: HashMap<Key, usize>,
    kept: Vec<Key>,
    /// The heights told, kept as rows leave and come back.
    known: HashMap<Key, f64>,
    heights: Heights,
    /// The row that the keys are on, and where a range chosen with Shift started.
    current: Option<Key>,
    from: Option<Key>,
}

impl State {
    fn ordered(&mut self, order: Vec<Key>, guess: f32) {
        self.at = (0..)
            .zip(&order)
            .map(|(at, key)| (key.clone(), at))
            .collect();
        self.heights = Heights::new(
            order
                .iter()
                .map(|key| self.known.get(key).copied().unwrap_or(f64::from(guess)))
                .collect(),
        );
        self.order = order;
        for held in [&mut self.current, &mut self.from] {
            if held.as_ref().is_some_and(|key| !self.at.contains_key(key)) {
                *held = None;
            }
        }
    }
}

static KIND: KindSpec = KindSpec::new("e1.feed")
    .keys()
    .acts(&[ActSpec::for_agents("next"), ActSpec::new("choose_all")])
    .rows::<Feed>();

impl Feed {
    /// Moves the row that the keys are on `by` rows, choosing it alone, or all from where Shift
    /// went down.
    fn step(&self, state: &mut State, by: isize, extend: bool) -> Option<Key> {
        let last = state.order.len().checked_sub(1)?;
        let now = state.current.as_ref().and_then(|key| state.at.get(key));
        let at = now.map_or(0, |&now| now.saturating_add_signed(by).min(last));
        self.choose(state, at, extend, false);
        state.current.clone()
    }

    fn choose(&self, state: &mut State, at: usize, extend: bool, add: bool) {
        let key = state.order[at].clone();
        state.current = Some(key.clone());
        let from = state.from.as_ref().and_then(|from| state.at.get(from));
        if let Some(&from) = from.filter(|_| extend) {
            let range = &state.order[from.min(at)..=from.max(at)];
            self.chosen.set(range.iter().cloned().collect());
            return;
        }
        state.from = Some(key.clone());
        self.chosen.update(|chosen| {
            if !add {
                *chosen = Chosen::new();
            }
            let was = chosen.contains(&key);
            chosen.set(&key, !was);
        });
    }

    fn choose_all(&self) {
        self.chosen.set(Chosen::all());
    }
}

impl Behaviour for Feed {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) -> State {
        let mut state = State {
            given: Rc::clone(&self.entries),
            order: Vec::new(),
            at: HashMap::new(),
            kept: Vec::new(),
            known: HashMap::new(),
            heights: Heights::default(),
            current: None,
            from: None,
        };
        state.ordered(distinct(&self.entries, &[]), self.guess);
        state
    }

    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        let held = cx.held();
        if state.given == self.entries && state.kept.iter().all(|key| held.contains(key)) {
            return;
        }
        let mut order = distinct(&self.entries, held);
        let mut kept = Vec::new();
        for key in held {
            let Some(&was) = state.at.get(key).filter(|_| !order.contains(key)) else {
                continue;
            };
            let before = state.order[..was].iter().rev();
            let after = before
                .clone()
                .find_map(|before| order.iter().position(|each| each == before));
            order.insert(after.map_or(0, |after| after + 1), key.clone());
            kept.push(key.clone());
        }
        state.given = Rc::clone(&self.entries);
        state.kept = kept;
        state.ordered(order, self.guess);
        // What left is chosen no more: it was not chosen again if it comes back. What the person left out
        // of all stays so: a page unloaded or a sync does not choose it.
        let left = |chosen: &Chosen| {
            !chosen.all && chosen.named.iter().any(|key| !state.at.contains_key(key))
        };
        if self.chosen.with(left) {
            self.chosen
                .update(|chosen| chosen.named.retain(|key| state.at.contains_key(key)));
        }
    }

    fn draw(&self, _: &State, cx: &mut DrawCx<'_>) {
        // Read so that a change of what is chosen asks each row again where it stands.
        cx.read(self.chosen);
    }

    fn input(
        &self,
        state: &mut Lent<'_, State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let modifiers = cx.modifiers();
        let to = match event {
            Event::Pressed { at } => {
                cx.take_focus();
                let (content, scale, [_, scroll]) = (cx.content(), cx.scale(), cx.scrolled());
                let y = f64::from((at[1] - content.y) / scale) + scroll;
                if y < state.heights.before(state.order.len()) {
                    let at = state.heights.at(y);
                    self.choose(state, at, modifiers.shift, modifiers.control);
                }
                return Handled::Yes;
            }
            Event::Released { .. } => return Handled::Yes,
            Event::Key(key) => match &key.logical {
                KeyPressed::Named(NamedKey::ArrowDown) => self.step(state, 1, modifiers.shift),
                KeyPressed::Named(NamedKey::ArrowUp) => self.step(state, -1, modifiers.shift),
                KeyPressed::Named(NamedKey::Home) => {
                    self.step(state, isize::MIN + 1, modifiers.shift)
                }
                KeyPressed::Named(NamedKey::End) => self.step(state, isize::MAX, modifiers.shift),
                KeyPressed::Character(key) if key == "a" && modifiers.control => {
                    self.choose_all();
                    return Handled::Yes;
                }
                _ => return Handled::No,
            },
            _ => return Handled::No,
        };
        if let Some(key) = to {
            cx.show_row(key);
        }
        Handled::Yes
    }

    fn meaning(&self, state: &State, cx: &mut MeaningCx<'_>) {
        cx.role(Role::List);
        let chosen = cx
            .read(self.chosen)
            .count(state.order.len(), |key| state.at.contains_key(key));
        cx.value(format!("{chosen} of {} chosen", state.order.len()));
    }

    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        match act {
            Act::Named("next") => {
                if let Some(key) = self.step(state, 1, false) {
                    cx.show_row(key);
                }
            }
            Act::Named("choose_all") => self.choose_all(),
            Act::Commit => {}
            _ => return Err(Refused::Unknown),
        }
        Ok(())
    }
}

impl Rows for Feed {
    /// Those in view and as much again on each side: a height guessed too tall leaves no hole.
    fn wanted(&self, state: &State, view: View, _: &mut MeaningCx<'_>) -> Vec<Key> {
        let (top, height) = (view.at[1], f64::from(view.size[1]));
        if state.order.is_empty() || height <= 0.0 {
            return Vec::new();
        }
        let first = state.heights.at((top - height).max(0.0));
        let last = state.heights.at(top + 2.0 * height);
        state.order[first..=last].to_vec()
    }

    fn place(
        &self,
        state: &State,
        key: &Key,
        room: [f32; 2],
        _: &mut MeaningCx<'_>,
    ) -> Option<Place> {
        let y = state.heights.before(*state.at.get(key)?);
        Some(Place {
            at: [0.0, y],
            size: [Some(room[0]), None],
        })
    }

    fn sized(&self, state: &mut Lent<'_, State>, key: &Key, [_, height]: [f64; 2]) {
        if let Some(&at) = state.at.get(key)
            && state.known.get(key) != Some(&height)
        {
            state.known.insert(key.clone(), height);
            state.heights.set(at, height);
        }
    }

    fn stands(&self, state: &State, key: &Key, cx: &mut MeaningCx<'_>) -> Stands {
        let at = state.at.get(key).copied();
        Stands {
            of: at.map(|at| (at + 1, state.order.len())),
            chosen: Some(cx.read(self.chosen).contains(key)),
        }
    }

    fn extent(&self, state: &State, room: [f32; 2], _: &mut MeaningCx<'_>) -> [f64; 2] {
        [f64::from(room[0]), state.heights.before(state.order.len())]
    }

    fn renamed(&self, state: &mut Lent<'_, State>, old: &Key, new: &Key) {
        let mut order = std::mem::take(&mut state.order);
        for key in &mut order {
            if key == old {
                *key = new.clone();
            }
        }
        if let Some(height) = state.known.remove(old) {
            state.known.insert(new.clone(), height);
        }
        let state = &mut **state;
        for held in [&mut state.current, &mut state.from] {
            if held.as_ref() == Some(old) {
                *held = Some(new.clone());
            }
        }
        state.ordered(order, self.guess);
        self.chosen.update(|chosen| {
            if chosen.named.remove(old) {
                chosen.named.insert(new.clone());
            }
        });
    }

    fn dropped(&self, state: &mut Lent<'_, State>, key: &Key) {
        let mut order = std::mem::take(&mut state.order);
        order.retain(|each| each != key);
        state.kept.retain(|each| each != key);
        state.ordered(order, self.guess);
    }
}
