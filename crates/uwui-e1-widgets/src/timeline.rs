//! A timeline: a canvas scrolled both ways whose clips are elements, built only while they show.

use std::collections::HashMap;
use std::rc::Rc;

use slime_input::{CursorShape, Key as KeyPressed, NamedKey};
use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, ActSpec, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec,
    LayOut, Lent, MeaningCx, MountCx, Place, Refused, Rows, View, World,
};
use uwui::text::TextBounds;
use uwui::theme::{Color, Fallback, Token, Tokens};
use uwui::tree::{Element, Key, Role};

/// Where a clip lies.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its key.
    pub key: Key,
    /// Its track, from the top.
    pub track: u32,
    /// Its first beat.
    pub start: f64,
    /// How many beats it lasts.
    pub length: f64,
}

/// A timeline, as the program describes it: it gives the clips that
/// [`uwui::tree::Children::wanted`] names, each as its child.
#[derive(Clone, Debug)]
pub struct Timeline {
    /// Its name.
    pub name: String,
    /// Its clips.
    pub clips: Rc<[Placed]>,
    /// How many tracks it shows.
    pub tracks: u32,
    /// How tall a track is, in logical pixels.
    pub track: f32,
    /// How wide a beat is, in logical pixels.
    pub beat: f32,
}

impl PartialEq for Timeline {
    fn eq(&self, other: &Self) -> bool {
        (&self.name, self.tracks, self.track, self.beat)
            == (&other.name, other.tracks, other.track, other.beat)
            && (Rc::ptr_eq(&self.clips, &other.clips) || self.clips == other.clips)
    }
}

impl From<Timeline> for Element {
    fn from(timeline: Timeline) -> Self {
        Self::behaviour(timeline)
    }
}

/// What a timeline keeps.
#[derive(Debug)]
pub struct State {
    given: Rc<[Placed]>,
    /// The clips in the order of their starts.
    order: Vec<Placed>,
    at: HashMap<Key, usize>,
    longest: f64,
    end: f64,
}

impl State {
    fn new(given: Rc<[Placed]>, kept: Vec<Placed>) -> Self {
        let mut order = given.to_vec();
        order.extend(kept);
        order.sort_by(|a, b| a.start.total_cmp(&b.start));
        let most = |of: fn(&Placed) -> f64| order.iter().map(of).fold(0.0, f64::max);
        Self {
            longest: most(|clip| clip.length),
            end: most(|clip| clip.start + clip.length),
            at: (0..)
                .zip(&order)
                .map(|(at, clip)| (clip.key.clone(), at))
                .collect(),
            given,
            order,
        }
    }
}

/// The color of the lines between its bars.
pub const LINES: Token<Color> = Token::new("lines", Fallback::Token(&uwui::theme::BUTTON_FACE));

static KIND: KindSpec = KindSpec::new("e1.timeline")
    .properties(Tokens::new(&[&LINES]))
    .rows::<Timeline>();

/// The kinds of a timeline and of its clips, which a program declares.
pub fn kinds() -> [&'static KindSpec; 2] {
    [&KIND, &CLIP]
}

impl Behaviour for Timeline {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, _: &mut MountCx<'_>) -> State {
        State::new(Rc::clone(&self.clips), Vec::new())
    }

    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        if Rc::ptr_eq(&state.given, &self.clips) {
            return;
        }
        let missing = |key: &&Key| !self.clips.iter().any(|clip| clip.key == **key);
        let kept = cx.held().iter().filter(missing);
        let kept = kept.filter_map(|key| Some(state.order[*state.at.get(key)?].clone()));
        let kept = kept.collect();
        **state = State::new(Rc::clone(&self.clips), kept);
    }

    fn draw(&self, _: &State, cx: &mut DrawCx<'_>) {
        let (content, scale, [scroll, _]) = (cx.content(), cx.scale(), cx.scrolled());
        let scroll = scroll as f32;
        let color = cx.own(&LINES);
        let bar = 4.0 * self.beat;
        cx.clipped(content, |cx| {
            let mut x = (scroll / bar).ceil() * bar - scroll;
            while x * scale < content.width {
                let line = Rect::new(
                    content.x + (x * scale).round(),
                    content.y,
                    scale.max(1.0).round(),
                    content.height,
                );
                cx.fill(line, 0.0, color);
                x += bar;
            }
        });
    }

    fn meaning(&self, _: &State, cx: &mut MeaningCx<'_>) {
        cx.role(Role::List);
        cx.name(&self.name);
    }
}

impl Rows for Timeline {
    fn wanted(&self, state: &State, view: View, _: &mut MeaningCx<'_>) -> Vec<Key> {
        let ([left, above], [width, height]) = (view.at, view.size.map(f64::from));
        let beat = f64::from(self.beat);
        let (left, right) = (left / beat, (left + width) / beat);
        let first = state
            .order
            .partition_point(|clip| clip.start < left - state.longest);
        state.order[first..]
            .iter()
            .take_while(|clip| clip.start < right)
            .filter(|clip| {
                let (top, track) = (f64::from(clip.track as f32 * self.track), f64::from(self.track));
                clip.start + clip.length > left
                    && top + track > above
                    && top < above + height
            })
            .map(|clip| clip.key.clone())
            .collect()
    }

    fn place(
        &self,
        state: &State,
        key: &Key,
        _: [f32; 2],
        _: &mut MeaningCx<'_>,
    ) -> Option<Place> {
        let clip = &state.order[*state.at.get(key)?];
        let place = Rect::new(
            (clip.start * f64::from(self.beat)) as f32,
            clip.track as f32 * self.track,
            (clip.length * f64::from(self.beat)) as f32,
            self.track,
        );
        Some(place.into())
    }

    fn extent(&self, state: &State, _: [f32; 2], _: &mut MeaningCx<'_>) -> [f64; 2] {
        [
            state.end * f64::from(self.beat),
            f64::from(self.tracks as f32 * self.track),
        ]
    }

    fn renamed(&self, state: &mut Lent<'_, State>, old: &Key, new: &Key) {
        if let Some(at) = state.at.remove(old) {
            state.order[at].key = new.clone();
            state.at.insert(new.clone(), at);
        }
    }

    fn dropped(&self, state: &mut Lent<'_, State>, _: &Key) {
        **state = State::new(Rc::clone(&state.given), Vec::new());
    }
}

/// A clip, as the program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Its name, drawn in it.
    pub name: String,
    /// Its first beat, which moving it tells the program.
    pub start: f64,
    /// How many beats it lasts.
    pub length: f64,
    /// How wide a beat is, in logical pixels.
    pub beat: f32,
}

impl From<Clip> for Element {
    fn from(clip: Clip) -> Self {
        Self::behaviour(clip)
    }
}

/// What a clip keeps: its start as a drag began, while one goes on.
#[derive(Debug, Default)]
pub struct Dragged(Option<f64>);

/// The color of its box.
pub const FACE: Token<Color> = Token::new("face", Fallback::Token(&uwui::theme::ACCENT));

static CLIP: KindSpec = KindSpec::new("e1.clip")
    .focus()
    .acts(&[
        ActSpec::for_agents("earlier"),
        ActSpec::for_agents("later"),
        ActSpec::new("remove"),
    ])
    .properties(Tokens::new(&[&FACE]))
    .parts(&["body"]);

impl Clip {
    /// The program's to move: it reads where to as the clip's value.
    fn moved(&self, by: f64) -> FieldValue {
        FieldValue::Number((self.start + by).max(0.0))
    }
}

impl Behaviour for Clip {
    type State = Dragged;

    const KIND: &'static KindSpec = &CLIP;

    fn mount(&self, _: &mut MountCx<'_>) -> Dragged {
        Dragged::default()
    }

    fn draw(&self, _: &Dragged, cx: &mut DrawCx<'_>) {
        let (content, scale) = (cx.content(), cx.scale());
        let face = cx.own(&FACE);
        cx.part("body", content, |cx| cx.fill(content, 3.0 * scale, face));
        let look = cx.text_look().clone();
        let layout = cx.lay_out(&self.name, &look.style, TextBounds::default());
        let origin = [content.x + 4.0 * scale, content.y + 2.0 * scale];
        cx.clipped(content, |cx| cx.text(origin, layout, look.color));
    }

    fn input(
        &self,
        state: &mut Lent<'_, Dragged>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        match event {
            Event::Pressed { .. } => {
                state.0 = Some(self.start);
                cx.take_focus();
            }
            Event::Dragged { moved, .. } => {
                let Some(start) = state.0 else {
                    return Handled::No;
                };
                let by = f64::from(moved[0] / cx.scale() / self.beat);
                let to = (start + by).max(0.0);
                if to != self.start {
                    cx.changed(FieldValue::Number(to));
                }
            }
            Event::Released { .. } | Event::PressLost => {
                if state.0.take().is_some_and(|start| start != self.start) {
                    cx.committed(FieldValue::Number(self.start));
                }
            }
            Event::Key(key) => {
                let by = match key.logical {
                    KeyPressed::Named(NamedKey::ArrowLeft) => -1.0,
                    KeyPressed::Named(NamedKey::ArrowRight) => 1.0,
                    _ => return Handled::No,
                };
                cx.committed(self.moved(by));
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    fn cursor(&self, _: &Dragged, _: [f32; 2], _: &mut MeaningCx<'_>) -> CursorShape {
        CursorShape::ResizeHorizontal
    }

    fn meaning(&self, _: &Dragged, cx: &mut MeaningCx<'_>) {
        cx.role(Role::ListItem);
        cx.name(&self.name);
        cx.value(format!("beat {}, {} long", self.start, self.length));
    }

    fn act(
        &self,
        _: &mut Lent<'_, Dragged>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let by = match act {
            Act::Named("earlier") => -1.0,
            Act::Named("later") => 1.0,
            Act::Named("remove") => {
                cx.committed(FieldValue::Text(String::new()));
                return Ok(());
            }
            Act::Commit => return Ok(()),
            _ => return Err(Refused::Unknown),
        };
        cx.committed(self.moved(by));
        Ok(())
    }
}
