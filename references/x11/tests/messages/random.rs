//! Random values of uwui-x11's.

use crate::common::source::Source;
use crate::ours;

/// How many random cases each message has.
pub const CASES: usize = 2000;

/// A value at random, among all those that its message can hold.
pub trait Random<'p> {
    fn random(from: &mut Source<'p>) -> Self;
}

macro_rules! numbers {
    ($($number:ty)*) => {$(
        impl Random<'_> for $number {
            fn random(from: &mut Source<'_>) -> Self {
                // The ends of the numbers, where mistakes are, come often.
                match from.below(8) {
                    0 => <$number>::MIN,
                    1 => <$number>::MAX,
                    _ => (from.number() ^ from.number() << 32) as $number,
                }
            }
        }
    )*};
}

numbers!(u8 u16 u32 i16 i32);

impl Random<'_> for bool {
    fn random(from: &mut Source<'_>) -> Self {
        from.below(2) == 0
    }
}

impl Random<'_> for [u8; 32] {
    fn random(from: &mut Source<'_>) -> Self {
        from.bytes(32).try_into().unwrap()
    }
}

impl<'p> Random<'p> for &'p [u8] {
    fn random(from: &mut Source<'p>) -> Self {
        let count = from.below(70);
        from.bytes(count)
    }
}

impl<'p, T: Random<'p>> Random<'p> for Option<T> {
    fn random(from: &mut Source<'p>) -> Self {
        (from.below(2) == 0).then(|| T::random(from))
    }
}

impl<'p, T: Random<'p>> Random<'p> for Vec<T> {
    fn random(from: &mut Source<'p>) -> Self {
        (0..from.below(6)).map(|_| T::random(from)).collect()
    }
}

macro_rules! enumerations {
    ($($module:ident::$name:ident: $($value:ident)*,)*) => {$(
        impl Random<'_> for ours::$module::$name {
            fn random(from: &mut Source<'_>) -> Self {
                let known = [$(Self::$value),*];
                match from.below(4) {
                    // A number without a meaning, which the smallest field holds.
                    0 => Self(from.number() as u8 as u32),
                    1 => Self(known[from.below(known.len())].0 | known[from.below(known.len())].0),
                    _ => known[from.below(known.len())],
                }
            }
        }
    )*};
}

every_enumeration!(enumerations);
