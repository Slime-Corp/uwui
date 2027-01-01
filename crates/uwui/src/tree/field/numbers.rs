//! How a field of numbers spells its number, in the locale of the application, and how a number is written at all.

use super::Field;
use crate::text::Decimal;
use crate::tree::Kind;

impl Field {
    /// The decimals of this field of numbers follow `now` in place of `before`: what it holds, half typed or not,
    /// and the edits that an undo gives back read as the same numbers. Each character stays in its place, and with
    /// them the selection and what an input method composes.
    pub(crate) fn respell(&mut self, before: Decimal, now: Decimal) {
        let respell = |text: &mut String| {
            *text = match (before, now) {
                (Decimal::Point, Decimal::Comma) => text.replace(',', ";").replace('.', ","),
                (Decimal::Comma, Decimal::Point) => text.replace(',', "."),
                _ => return,
            };
        };
        self.decimal = now;
        respell(&mut self.text);
        for kept in self.undo.iter_mut().chain(&mut self.redo) {
            respell(&mut kept.text);
        }
    }

    /// The number that a field of numbers holds, where that is no expression.
    pub(crate) fn plain_number(&self) -> Option<f64> {
        let number: f64 = self.decimal.plain(self.text.trim()).parse().ok()?;
        number.is_finite().then_some(number)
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
