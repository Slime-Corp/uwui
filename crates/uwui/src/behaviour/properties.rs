//! The properties that a kind has of its own: a struct, whose derive lists them.

use std::any::TypeId;
use std::fmt;
use std::marker::PhantomData;

use crate::theme::{AnyToken, Resolved, TokenKind, unwrapped};

/// The properties of a kind of its own, which its widget reads by [`World::own`](super::World::own), a style
/// sheet sets under the word `own`, `own sweep=200 lit=$warm`, and code for one element by
/// [`StyleBuilder::own`](crate::style::StyleBuilder::own).
///
/// It is derived, for a struct that the kind names by [`KindSpec::own`](super::KindSpec::own). Each field is
/// an `f32`, a [`Color`](crate::color::Color) or a [`std::time::Duration`], and says in `#[property(…)]`:
///
/// - what it is where nothing sets it: `default = 270.0`; for a color, `srgb = 0x4C8DFF` too; or `token =
///   ACCENT`, the value of a [`Token`](crate::theme::Token) of its kind, which themes give;
/// - for an `f32`, what a sheet writes: a `length`, in logical pixels, or a `number`;
/// - `lays_out`, where the widget is measured with it: a hover or a press written in code cannot set it. A
///   widget measured with one that is not marked fails its tests
///   ([`Ui::check_behaviours`](crate::tree::Ui::check_behaviours)).
///
/// The derive gives the struct a constant for each field, `KnobLook::SWEEP`, by which code sets it. Colors go
/// from one to another over the style's transition; numbers and times change at once.
///
/// ```
/// use uwui::behaviour::{KindSpec, Properties};
/// use uwui::color::Color;
/// use uwui::style::StyleBuilder;
/// use uwui::theme::ACCENT;
///
/// #[derive(Properties)]
/// struct KnobLook {
///     /// How far it turns, in degrees.
///     #[property(number, default = 270.0)]
///     sweep: f32,
///     /// The color of its marks up to its value.
///     #[property(token = ACCENT)]
///     lit: Color,
///     /// Its width and height.
///     #[property(length, lays_out, default = 32.0)]
///     size: f32,
/// }
///
/// static KNOB: KindSpec = KindSpec::new("mixer.knob").own::<KnobLook>();
///
/// fn narrow(s: StyleBuilder) -> StyleBuilder {
///     s.own(KnobLook::SWEEP, 180.0).hover(|s| s.own(KnobLook::LIT, Color::WHITE))
/// }
/// # let _ = (&KNOB, narrow);
/// # fn read(look: KnobLook) -> (f32, Color, f32) { (look.sweep, look.lit, look.size) }
/// # let _ = read;
/// ```
///
/// ```compile_fail,E0277
/// # use uwui::behaviour::Properties;
/// # use uwui::style::StyleBuilder;
/// #[derive(Properties)]
/// struct KnobLook {
///     #[property(length, lays_out, default = 32.0)]
///     size: f32,
/// }
///
/// fn grows(s: StyleBuilder) -> StyleBuilder {
///     s.hover(|s| s.own(KnobLook::SIZE, 40.0))
/// }
/// ```
pub trait Properties: Sized + 'static {
    /// Each property, in the order of the fields.
    #[doc(hidden)]
    const LIST: &'static [PropertySpec];

    /// The struct that holds `values`, taken in the order of the fields.
    #[doc(hidden)]
    fn read(values: &mut PropertyReader<'_>) -> Self;
}

pub use uwui_macros::Properties;

/// The most properties that a kind has of its own.
pub(crate) const MOST_PROPERTIES: usize = 64;

/// A property as its struct's derive lists it.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct PropertySpec {
    /// The struct that has it, by which one kind's are told from another's.
    pub(crate) of: TypeId,
    /// Its place among the struct's.
    pub(crate) place: u8,
    /// Whether its widget is measured with it.
    pub(crate) lays_out: bool,
    /// Its name, its kind, and its fallback: what it is where nothing sets it. No theme gives it by its name.
    pub(crate) token: &'static dyn AnyToken,
}

impl PropertySpec {
    pub const fn new<P: 'static>(place: u8, lays_out: bool, token: &'static dyn AnyToken) -> Self {
        Self {
            of: TypeId::of::<P>(),
            place,
            lays_out,
            token,
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        self.token.erase().name
    }
}

impl fmt::Debug for PropertySpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The values of a kind's properties, taken one after another.
#[doc(hidden)]
#[derive(Debug)]
pub struct PropertyReader<'a>(pub(crate) std::slice::Iter<'a, Resolved>);

impl PropertyReader<'_> {
    /// The next one, of the kind `K`.
    ///
    /// # Panics
    ///
    /// When no value is left, or it is of another kind: the derive takes as many as it lists, in their order.
    pub fn take<K: TokenKind>(&mut self) -> K::Value {
        let value = self.0.next().copied().and_then(unwrapped::<K>);
        value.expect("a value for each property of the list, of its kind")
    }
}

/// One property of the struct `P`, of the kind `K`, which its derive names after the field,
/// `KnobLook::SWEEP`; `LAYS_OUT` where the widget is measured with it.
pub struct Property<P, K, const LAYS_OUT: bool = false> {
    place: u8,
    of: PhantomData<fn() -> (P, K)>,
}

impl<P, K, const LAYS_OUT: bool> Property<P, K, LAYS_OUT> {
    #[doc(hidden)]
    #[must_use]
    pub const fn at(place: u8) -> Self {
        Self {
            place,
            of: PhantomData,
        }
    }
}

impl<P: Properties, K: TokenKind, const LAYS_OUT: bool> Property<P, K, LAYS_OUT> {
    pub(crate) fn spec(self) -> &'static PropertySpec {
        &P::LIST[usize::from(self.place)]
    }
}

impl<P, K, const LAYS_OUT: bool> Clone for Property<P, K, LAYS_OUT> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P, K, const LAYS_OUT: bool> Copy for Property<P, K, LAYS_OUT> {}

impl<P: Properties, K: TokenKind, const LAYS_OUT: bool> fmt::Debug for Property<P, K, LAYS_OUT> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Property({})", self.spec().name())
    }
}
