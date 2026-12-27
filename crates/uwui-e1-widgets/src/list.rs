//! A list of rows of one height, built only while they show, which the person chooses among.

use std::collections::HashMap;
use std::rc::Rc;

use slime_input::{Key as KeyPressed, NamedKey};
use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec,
    Lent, MeaningCx, MountCx, Place, Refused, Rows, View, World, distinct,
};
use uwui::tree::{Element, Key, Role};

/// A list, as the program describes it: it gives the rows that [`uwui::tree::Children::wanted`]
/// names, each as its child.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    /// Its entries, in their order.
    pub entries: Rc<[Key]>,
    /// How tall each row is, in logical pixels.
    pub row: f32,
}

impl From<List> for Element {
    fn from(list: List) -> Self {
        Self::behaviour(list)
    }
}

/// What a list keeps.
#[derive(Debug)]
pub struct State {
    given: Rc<[Key]>,
    /// The rows: the entries given, those of one key told apart, and those that the program gives no
    /// more but that a person is busy in.
    order: Vec<Key>,
    /// Where each stands.
    at: HashMap<Key, usize>,
    /// Those of `order` that were not given.
    kept: Vec<Key>,
    chosen: Option<Key>,
}

impl State {
    fn ordered(&mut self, order: Vec<Key>) {
        self.at = order
            .iter()
            .enumerate()
            .map(|(at, key)| (key.clone(), at))
            .collect();
        self.order = order;
        if self
            .chosen
            .as_ref()
            .is_some_and(|chosen| !self.at.contains_key(chosen))
        {
            self.chosen = None;
        }
    }
}

static KIND: KindSpec = KindSpec::new("e1.list")
    .focus()
    .acts(&[ActSpec::for_agents("next"), ActSpec::for_agents("previous")])
    .rows::<List>();

impl List {
    fn box_of(&self, at: usize, width: f32) -> Rect {
        Rect::new(0.0, at as f32 * self.row, width, self.row)
    }

    /// Chooses the row `by` rows further; gives where it stands.
    fn step(&self, state: &mut Lent<'_, State>, by: isize) -> Option<usize> {
        let last = state.order.len().checked_sub(1)?;
        let now = state.chosen.as_ref().and_then(|key| state.at.get(key));
        let at = match (now, by > 0) {
            (Some(&now), _) => now.saturating_add_signed(by).min(last),
            (None, true) => 0,
            (None, false) => last,
        };
        state.chosen = Some(state.order[at].clone());
        Some(at)
    }
}

/// What the program reads of a row chosen.
fn chosen(key: &Key) -> FieldValue {
    FieldValue::Text(key.to_string())
}

impl Behaviour for List {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) -> State {
        let mut state = State {
            given: Rc::clone(&self.entries),
            order: Vec::new(),
            at: HashMap::new(),
            kept: Vec::new(),
            chosen: None,
        };
        state.ordered(distinct(&self.entries, &[]));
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
            if order.contains(key) {
                continue;
            }
            // Where it was: after the nearest row before it that is still there.
            let Some(&was) = state.at.get(key) else {
                continue;
            };
            let after = state.order[..was]
                .iter()
                .rev()
                .find_map(|before| order.iter().position(|each| each == before));
            order.insert(after.map_or(0, |after| after + 1), key.clone());
            kept.push(key.clone());
        }
        state.given = Rc::clone(&self.entries);
        state.kept = kept;
        state.ordered(order);
    }

    fn draw(&self, state: &State, cx: &mut DrawCx<'_>) {
        let Some(&at) = state.chosen.as_ref().and_then(|key| state.at.get(key)) else {
            return;
        };
        let (content, scale, [_, scroll]) = (cx.content(), cx.scale(), cx.scrolled());
        let scroll = scroll as f32;
        let row = self.box_of(at, 0.0);
        let top = content.y + ((row.y - scroll) * scale).round();
        let color = cx.text_look().selection;
        cx.clipped(content, |cx| {
            let row = Rect::new(content.x, top, content.width, row.height * scale);
            cx.fill(row, 0.0, color);
        });
    }

    fn input(
        &self,
        state: &mut Lent<'_, State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let at = match event {
            Event::Pressed { at } => {
                cx.take_focus();
                let (content, scale, [_, scroll]) = (cx.content(), cx.scale(), cx.scrolled());
                let row = ((at[1] - content.y) / scale + scroll as f32) / self.row;
                let Some(key) = state.order.get(row.max(0.0) as usize).cloned() else {
                    return Handled::Yes;
                };
                cx.changed(chosen(&key));
                state.chosen = Some(key);
                return Handled::Yes;
            }
            Event::Key(key) => match key.logical {
                KeyPressed::Named(NamedKey::ArrowDown) => self.step(state, 1),
                KeyPressed::Named(NamedKey::ArrowUp) => self.step(state, -1),
                KeyPressed::Named(NamedKey::Enter) => {
                    let Some(key) = &state.chosen else {
                        return Handled::No;
                    };
                    cx.committed(chosen(key));
                    return Handled::Yes;
                }
                _ => return Handled::No,
            },
            Event::Released { .. } => return Handled::Yes,
            _ => return Handled::No,
        };
        if let Some(at) = at {
            cx.changed(chosen(&state.order[at]));
            cx.show(self.box_of(at, 0.0));
        }
        Handled::Yes
    }

    fn meaning(&self, state: &State, cx: &mut MeaningCx<'_>) {
        cx.role(Role::List);
        if let Some(chosen) = &state.chosen {
            cx.value(chosen.to_string());
        }
    }

    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let by = match act {
            Act::Named("next") => 1,
            Act::Named("previous") => -1,
            Act::Commit => return Ok(()),
            _ => return Err(Refused::Unknown),
        };
        if let Some(at) = self.step(state, by) {
            cx.changed(chosen(&state.order[at]));
            cx.show(self.box_of(at, 0.0));
        }
        Ok(())
    }
}

impl Rows for List {
    fn wanted(&self, state: &State, view: View, _: &mut MeaningCx<'_>) -> Vec<Key> {
        let (top, height) = (view.at[1] as f32, view.size[1]);
        let count = state.order.len();
        let row = |y: f32| (y / self.row).max(0.0);
        let first = (row(top).floor() as usize).min(count);
        let last = (row(top + height).ceil() as usize).min(count);
        state.order[first..last.max(first)].to_vec()
    }

    fn place(
        &self,
        state: &State,
        key: &Key,
        room: [f32; 2],
        _: &mut MeaningCx<'_>,
    ) -> Option<Place> {
        Some(self.box_of(*state.at.get(key)?, room[0]).into())
    }

    fn extent(&self, state: &State, room: [f32; 2], _: &mut MeaningCx<'_>) -> [f64; 2] {
        [room[0], state.order.len() as f32 * self.row].map(f64::from)
    }

    fn renamed(&self, state: &mut Lent<'_, State>, old: &Key, new: &Key) {
        let mut order = state.order.clone();
        for key in &mut order {
            if key == old {
                *key = new.clone();
            }
        }
        if state.chosen.as_ref() == Some(old) {
            state.chosen = Some(new.clone());
        }
        state.ordered(order);
    }

    fn dropped(&self, state: &mut Lent<'_, State>, key: &Key) {
        let mut order = state.order.clone();
        order.retain(|each| each != key);
        state.kept.retain(|each| each != key);
        state.ordered(order);
    }
}
