//! A value that an element is given, or the closure that gives it each time.

use std::borrow::Cow;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::live::LiveValue;
use crate::tree::Kind;

/// What an element takes where a value goes: the value itself, or a closure that gives it, run again each
/// time that a [`Signal`](super::Signal) which it read changes; a bar of progress takes a [`LiveValue`] too.
/// `M` tells them apart, [`Still`], [`Follows`] or [`Live`]; the compiler finds it.
///
/// ```
/// # use uwui::signals::Signal;
/// # use uwui::text::Fonts;
/// # use uwui::tree::{Element, Ui};
/// # Ui::new(Fonts::new()).in_scope(|| {
/// let count = Signal::new(3);
/// let still = Element::label("Songs");
/// let follows = Element::label(move || format!("{} songs", count.get()));
/// # });
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a value that goes here, nor a closure that gives one",
    label = "a value `{T}` goes here, or a closure that gives it",
    note = "to follow a signal, give a closure that reads it: `move || signal.get()`",
    note = "to show a number as a text, format it: `move || format!(\"{{}}\", signal.get())`"
)]
pub trait Given<T, M>: sealed::Sealed<T, M> {}

impl<T, M, G: sealed::Sealed<T, M>> Given<T, M> for G {}

/// Tells a value that stays from one that [follows](Follows) signals, in [`Given`].
#[derive(Debug)]
#[non_exhaustive]
pub struct Still;

/// Tells a closure that gives an `S` each time from a value that [stays](Still), in [`Given`].
#[derive(Debug)]
#[non_exhaustive]
pub struct Follows<S>(PhantomData<S>);

/// Tells a [`LiveValue`], read as its element is drawn, in [`Given`].
#[derive(Debug)]
#[non_exhaustive]
pub struct Live;

mod sealed {
    use std::rc::Rc;

    use crate::live::LiveValue;
    use crate::tree::Kind;

    /// A value as it was given.
    #[allow(clippy::exhaustive_enums, reason = "no program reaches it")]
    pub enum Value<T> {
        Still(T),
        Follows(Rc<dyn Fn() -> T>),
        /// What puts its number in what an element holds.
        Live(LiveValue, fn(&mut Kind, f32)),
    }

    /// Holds [`Given`](super::Given)'s work, which no program calls.
    #[diagnostic::on_unimplemented(
        message = "`{Self}` is not the value that goes here, nor what a closure given here returns",
        label = "a value `{T}` goes here, or a closure that gives it",
        note = "to show a number as a text, format it: `move || format!(\"{{}}\", signal.get())`"
    )]
    pub trait Sealed<T, M> {
        fn value(self) -> Value<T>;
    }
}

use sealed::Sealed;
pub(crate) use sealed::Value;

impl<T> Sealed<T, Still> for T {
    fn value(self) -> Value<T> {
        Value::Still(self)
    }
}

macro_rules! texts {
    ($($text:ty),*) => {$(
        impl Sealed<String, Still> for $text {
            fn value(self) -> Value<String> {
                Value::Still(self.into())
            }
        }
    )*};
}

texts!(&str, &mut str, &String, Box<str>, Cow<'_, str>, char);

impl<T, S, F> Sealed<T, Follows<S>> for F
where
    F: Fn() -> S + 'static,
    S: Sealed<T, Still> + 'static,
    T: 'static,
{
    fn value(self) -> Value<T> {
        Value::Follows(Rc::new(move || match self().value() {
            Value::Still(value) => value,
            Value::Follows(_) | Value::Live(..) => unreachable!("a value that stays"),
        }))
    }
}

/// The share of a bar of progress, the one value that an element draws from a number alone.
impl Sealed<Option<f32>, Live> for LiveValue {
    fn value(self) -> Value<Option<f32>> {
        Value::Live(self, |kind, given| {
            if let Kind::Progress { share } = kind {
                *share = Some(given);
            }
        })
    }
}
