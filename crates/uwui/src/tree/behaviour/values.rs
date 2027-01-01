//! The description of a behaviour as a program gives it, its values following signals.

use std::fmt;
use std::panic::Location;
use std::rc::Rc;

use super::super::live::Followed;
use super::super::{Element, Kind};
use crate::behaviour::{AnyBehaviour, Behaviour};
use crate::signals::{Given, Value};

/// The values of a behaviour's description, as the program gives them ([`Element::behaviour`]).
pub struct Values<B> {
    description: B,
    follows: Vec<Followed>,
}

impl<B: fmt::Debug> fmt::Debug for Values<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Values")
            .field("description", &self.description)
            .field("follows", &self.follows.len())
            .finish()
    }
}

impl<B: Behaviour> Values<B> {
    /// `put` writes `value` in the description: the value itself, or what a closure gives each time that a
    /// [signal](crate::signals) which it reads changes, or a [`LiveValue`](crate::live::LiveValue), read as
    /// the element is drawn.
    #[must_use]
    pub fn give<T: 'static, M>(mut self, value: impl Given<T, M>, put: fn(&mut B, T)) -> Self {
        let into = move |kind: &mut Kind, value: T| {
            if let Kind::Behaviour(behaviour) = kind
                && let Some(description) = behaviour.description_mut::<B>()
            {
                put(description, value);
            }
        };
        match value.value() {
            Value::Still(value) => put(&mut self.description, value),
            Value::Follows(value) => {
                let give = move |kind: &mut Kind| into(kind, value());
                self.follows.push(Followed::Kind(Rc::new(give)));
            }
            Value::Live(value, of) => self.follows.push(Followed::Live {
                value,
                put: Rc::new(move |kind, given| into(kind, of(given))),
            }),
        }
        self
    }
}

impl Element {
    /// An element whose widget is `description`, a [behaviour](crate::behaviour) of any crate's; `give`
    /// gives it the values that may follow [signals](crate::signals), those that the function which makes
    /// the widget takes as [`Given`].
    ///
    /// ```
    /// use uwui::behaviour::{Behaviour, DrawCx, KindSpec, MeaningCx, MountCx, World};
    /// use uwui::message;
    /// use uwui::signals::Given;
    /// use uwui::text::{Text, TextBounds, literal};
    /// use uwui::behaviour::LayOut;
    /// use uwui::theme::CANVAS_TEXT;
    /// use uwui::tree::{Element, Role};
    /// # use uwui::behaviour::StyleLeaf;
    ///
    /// #[derive(Clone, Debug, Default, PartialEq)]
    /// struct Title {
    ///     text: Text,
    /// }
    ///
    /// static TITLE: KindSpec =
    ///     KindSpec::new("songs.title").reads(&[StyleLeaf::color("text", CANVAS_TEXT)]);
    ///
    /// /// A title of `text`, a message or a literal, or a closure that gives one.
    /// #[track_caller]
    /// fn title<M>(text: impl Given<Text, M>) -> Element {
    ///     Element::behaviour(Title::default(), |values| {
    ///         values.give(text, |title, text| title.text = text)
    ///     })
    /// }
    ///
    /// impl Behaviour for Title {
    ///     type State = ();
    ///     const KIND: &'static KindSpec = &TITLE;
    ///
    ///     fn mount(&self, _: &mut MountCx<'_>) {}
    ///
    ///     fn draw(&self, (): &(), cx: &mut DrawCx<'_>) {
    ///         let layout = cx.lay_out_own(&self.text, TextBounds::default());
    ///         let color = cx.text_look().color;
    ///         cx.text([0.0, 0.0], layout, color);
    ///     }
    ///
    ///     fn meaning(&self, (): &(), cx: &mut MeaningCx<'_>) {
    ///         cx.role(Role::Label);
    ///         cx.name(&self.text);
    ///     }
    /// }
    ///
    /// let still = title(message!("songs", "Songs"));
    /// let file = title(literal("Évora.flac"));
    /// # let _ = (still, file);
    /// ```
    #[track_caller]
    pub fn behaviour<B: Behaviour>(
        description: B,
        give: impl FnOnce(Values<B>) -> Values<B>,
    ) -> Self {
        let made = Location::caller();
        let values = give(Values {
            description,
            follows: Vec::new(),
        });
        let mut element = Self::of(Kind::Behaviour(AnyBehaviour::new(values.description)));
        for value in values.follows {
            element.follow_at(made, value);
        }
        element
    }
}
