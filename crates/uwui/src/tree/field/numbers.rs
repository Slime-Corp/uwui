//! How a field of numbers spells its number, in the locale of the application, and how a number is written at all.

use super::Field;
use crate::input::TextCause;
use crate::text::Decimal;
use crate::tree::Kind;

impl Field {
    /// The decimals of this field of numbers follow `now` in place of `before`: what it holds, half typed or not,
    /// and the edits that an undo gives back read as the same numbers. Each character stays in its place, and with
    /// them the selection and what an input method composes, which is told that its text is another.
    pub(crate) fn respell(&mut self, before: Decimal, now: Decimal) {
        self.decimal = now;
        let text = respelled(&self.text, before, now);
        if text != self.text {
            self.text = text;
            self.changed_by = Some(TextCause::Other);
        }
        for kept in self.undo.iter_mut().chain(&mut self.redo) {
            kept.text = respelled(&kept.text, before, now);
        }
    }

    /// The number that a field of numbers holds, where that is no expression.
    pub(crate) fn plain_number(&self) -> Option<f64> {
        let number: f64 = self.decimal.plain(self.text.trim()).parse().ok()?;
        number.is_finite().then_some(number)
    }
}

/// `text`, an expression whose decimals follow `before`, as the same one whose decimals follow `now`.
fn respelled(text: &str, before: Decimal, now: Decimal) -> String {
    match (before, now) {
        // A comma stood between two arguments of a function.
        (Decimal::Point, Decimal::Comma) => text.replace(',', ";").replace('.', ","),
        (Decimal::Comma, Decimal::Point) => text.replace(',', "."),
        _ => text.to_owned(),
    }
}

/// What a field of `kind` shows of `given`, the program's text: the decimals of a number follow `decimal`.
pub(super) fn spelled(given: &str, kind: &Kind, decimal: Decimal) -> String {
    match kind {
        Kind::NumberField { .. } => decimal.spelled(given.to_owned()),
        _ => given.to_owned(),
    }
}

/// `value` whole, as Rust writes it.
pub(crate) fn number_text(value: f64) -> String {
    format!("{value}")
}

/// `value`, which a program holds in an `f32`: the shortest text
/// that reads back to the nearest `f32`, as Rust writes an `f32`.
pub(super) fn single_text(value: f64) -> String {
    format!("{}", value as f32)
}

/// `value`, a sum of `terms` and their multiples, as a drag or a slider's steps give it, rounded to
/// as many decimals as the term written with the most has, as Rust writes them shortest: what
/// adding them up in binary leaves past them, `0.30000000000000004`, is dropped. Terms of more than
/// 15 decimals, and a value too large to round, leave it as it is.
pub(crate) fn rounded(value: f64, terms: &[f64]) -> f64 {
    let decimals = terms
        .iter()
        .map(|term| {
            number_text(term.abs())
                .split_once('.')
                .map_or(0, |(_, decimals)| decimals.len())
        })
        .max()
        .unwrap_or(0);
    // Past 15 decimals, a power of ten loses what it is meant to keep.
    if decimals > 15 {
        return value;
    }
    let scale = 10f64.powi(decimals as i32);
    let rounded = (value * scale).round() / scale;
    if rounded.is_finite() { rounded } else { value }
}

#[cfg(test)]
mod tests {
    use super::respelled;
    use crate::text::Decimal::{Comma, Point};
    use crate::tree::Units;
    use crate::tree::expression::evaluate;

    #[test]
    fn whatever_is_typed_reads_as_the_same_number_respelled() {
        let pieces = [
            "0", "1", "7", "25", ".", ".", ",", ",", ";", "(", ")", "max(", "min(", "abs(", "pi",
            "+", "-", "*", "/", " ", "e1", "cm", "m",
        ];
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut draw = |most: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % most as u64) as usize
        };
        let mut read = [0, 0];
        for _ in 0..200_000 {
            let length = 1 + draw(9);
            let text: String = (0..length).map(|_| pieces[draw(pieces.len())]).collect();
            for (place, before, now) in [(0, Point, Comma), (1, Comma, Point)] {
                let meant = evaluate(&text, Units::Length, before);
                let again = respelled(&text, before, now);
                assert_eq!(again.len(), text.len(), "a caret stays in its place");
                assert_eq!(
                    evaluate(&again, Units::Length, now),
                    meant,
                    "{text:?} as {again:?}"
                );
                read[place] += usize::from(meant.is_some() && again != text);
            }
        }
        assert!(
            read.iter().all(|&read| read > 1_000),
            "{read:?} numbers read, respelled"
        );
    }
}
