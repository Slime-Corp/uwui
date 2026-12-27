//! A field whose text holds elements: the persons that a message names, each a chip that its program
//! builds. E1's field of text, given rows: each stands in the text as one [`OBJECT`].

use slime_input::CursorShape;
use uwui::Rect;
use uwui::action::FieldValue;
use uwui::behaviour::{
    Act, ActCx, Behaviour, Boxed, DrawCx, Event, GivenCx, Handled, InputCx, KindSpec, LaidCx, Lent,
    MeaningCx, MeasureCx, Measured, MountCx, Place, Refused, Room, Rows, ShownText, Text, TextEdit,
    TextView, View, World,
};
use uwui::signals::Signal;
use uwui::text::OBJECT;
use uwui::tree::{Element, Key};

use crate::field::{Field, State as FieldState};

/// A piece of a text that holds elements.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// Letters.
    Text(String),
    /// The element that its program builds under this key.
    Element(Key),
}

/// What a message holds, the program's.
pub type Pieces = Vec<Piece>;

/// The field, as its program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mentions {
    field: Field,
    pieces: Signal<Pieces>,
}

impl Mentions {
    /// The field of what `pieces` holds, on one line or several: the person's changes are written
    /// there.
    pub fn new(pieces: Signal<Pieces>, multiline: bool) -> Self {
        let mut text = String::new();
        let mut keys = Vec::new();
        for piece in pieces.get() {
            match piece {
                Piece::Text(letters) => text.push_str(&letters.replace(OBJECT, "")),
                Piece::Element(key) => {
                    text.push(OBJECT);
                    keys.push(key);
                }
            }
        }
        let mut field = if multiline {
            Field::area(text)
        } else {
            Field::text(text)
        };
        field.objects = keys;
        Self { field, pieces }
    }

    /// Writes what `state` holds where the program reads it, without what is composed.
    fn write(&self, state: &State) {
        let Some(FieldValue::Text(text)) = self.field.value(&state.field) else {
            return;
        };
        let mut keys = state.field.objects.iter().map(|object| object.key.clone());
        let mut pieces = Pieces::new();
        for (at, letters) in text.split(OBJECT).enumerate() {
            if at > 0 {
                pieces.extend(keys.next().map(Piece::Element));
            }
            if !letters.is_empty() {
                pieces.push(Piece::Text(letters.to_owned()));
            }
        }
        if self.pieces.with(|held| *held != pieces) {
            self.pieces.set(pieces);
        }
    }
}

impl From<Mentions> for Element {
    fn from(mentions: Mentions) -> Self {
        Self::behaviour(mentions)
    }
}

/// What it keeps.
#[derive(Debug)]
pub struct State {
    field: FieldState,
    /// Where each element stands, in pixels, from the corner of its content.
    places: Vec<Rect>,
}

fn field(state: &mut State) -> &mut FieldState {
    &mut state.field
}

static KIND: KindSpec = KindSpec::new("e1.mentions")
    .focus()
    .acts(&[uwui::behaviour::ActSpec::for_agents("set_value")])
    .text::<Mentions>()
    .rows::<Mentions>();

impl Behaviour for Mentions {
    type State = State;

    const KIND: &'static KindSpec = &KIND;

    fn mount(&self, cx: &mut MountCx<'_>) -> State {
        State {
            field: self.field.mount(cx),
            places: Vec::new(),
        }
    }

    fn given(&self, state: &mut Lent<'_, State>, cx: &mut GivenCx<'_>) {
        self.field.given(&mut state.part(field), cx);
    }

    fn measure(&self, state: &State, room: Room, cx: &mut MeasureCx<'_>) -> Measured {
        self.field.measure(&state.field, room, cx)
    }

    fn laid_out(&self, state: &mut Lent<'_, State>, cx: &mut LaidCx<'_>) {
        self.field.laid_out(&mut state.part(field), cx);
        let content = cx.content();
        let inside = self.field.inside(cx);
        let (layout, origin) = self.field.layout(&state.field, inside, cx);
        let offset = state.field.settled.offset;
        let places: Vec<Rect> = layout
            .held()
            .into_iter()
            .map(|place| {
                Rect::new(
                    (origin[0] - offset[0] + place.x - content.x).round(),
                    (origin[1] - offset[1] + place.y - content.y).round(),
                    place.width,
                    place.height,
                )
            })
            .collect();
        if state.places != places {
            state.places = places;
        }
    }

    fn draw(&self, state: &State, cx: &mut DrawCx<'_>) {
        self.field.draw(&state.field, cx);
    }

    fn input(
        &self,
        state: &mut Lent<'_, State>,
        event: &Event<'_>,
        cx: &mut InputCx<'_>,
    ) -> Handled {
        let handled = self.field.input(&mut state.part(field), event, cx);
        self.write(state);
        handled
    }

    fn cursor(&self, state: &State, at: [f32; 2], cx: &mut MeaningCx<'_>) -> CursorShape {
        self.field.cursor(&state.field, at, cx)
    }

    fn meaning(&self, state: &State, cx: &mut MeaningCx<'_>) {
        self.field.meaning(&state.field, cx);
    }

    fn act(
        &self,
        state: &mut Lent<'_, State>,
        act: &Act<'_>,
        cx: &mut ActCx<'_>,
    ) -> Result<(), Refused> {
        let done = self.field.act(&mut state.part(field), act, cx);
        self.write(state);
        done
    }

    fn unmount(&self, state: &mut Lent<'_, State>, cx: &mut ActCx<'_>) {
        self.field.unmount(&mut state.part(field), cx);
    }
}

impl Text for Mentions {
    fn text<'a>(&self, state: &'a State) -> TextView<'a> {
        self.field.text(&state.field)
    }

    fn shown(&self, state: &State, cx: &mut LaidCx<'_>) -> ShownText {
        self.field.shown(&state.field, cx)
    }

    fn edit(&self, state: &mut Lent<'_, State>, edit: &TextEdit<'_>, cx: &mut ActCx<'_>) -> bool {
        let changed = self.field.edit(&mut state.part(field), edit, cx);
        self.write(state);
        changed
    }
}

impl Rows for Mentions {
    fn wanted(&self, state: &State, _: View, _: &mut MeaningCx<'_>) -> Vec<Key> {
        state.field.objects.iter().map(|o| o.key.clone()).collect()
    }

    fn place(
        &self,
        state: &State,
        key: &Key,
        _: [f32; 2],
        cx: &mut MeaningCx<'_>,
    ) -> Option<Place> {
        let at = state.field.objects.iter().position(|o| o.key == *key)?;
        let place = state.places.get(at).copied().unwrap_or_default();
        let scale = f64::from(cx.scale());
        Some(Place {
            at: [f64::from(place.x) / scale, f64::from(place.y) / scale],
            size: [None, None],
        })
    }

    fn sized(&self, state: &mut Lent<'_, State>, key: &Key, size: [f64; 2]) {
        let size = size.map(|side| side as f32);
        let known = state.field.objects.iter().position(|o| o.key == *key);
        if let Some(at) = known.filter(|&at| state.field.objects[at].size != size) {
            state.field.objects[at].size = size;
        }
    }

    /// It scrolls its text itself.
    fn extent(&self, _: &State, room: [f32; 2], _: &mut MeaningCx<'_>) -> [f64; 2] {
        room.map(f64::from)
    }

    fn renamed(&self, state: &mut Lent<'_, State>, old: &Key, new: &Key) {
        let renamed = state.field.objects.iter().position(|o| o.key == *old);
        if let Some(at) = renamed {
            state.field.objects[at].key = new.clone();
        }
    }

    fn dropped(&self, _: &mut Lent<'_, State>, _: &Key) {}
}
