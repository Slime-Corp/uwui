//! What a person prefers over every look, which the interface applies to what it styles: light or dark, contrast, the size of
//! text, less motion and less transparency (`docs/rules/preferences.md`).
//!
//! Each preference may be left unsaid. What a person chose in the application leaves unsaid what they did not touch, and
//! [`Preferences::or`] completes it with what the system says, which `uwui-system-preferences` reads. Density is not here: it
//! chooses a look's theme, which reaches what code writes by the themes' names only.

use std::fmt;

/// What a person prefers over every look. The default says nothing: neither light nor dark is preferred, the contrast is
/// normal, text is as large as its style says, and motion and transparency are whole.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Preferences {
    /// Whether they prefer a light or a dark interface; unsaid, the look's author chooses.
    pub color_scheme: Option<ColorScheme>,
    /// How much they want what is drawn to stand out; unsaid, [`Contrast::Normal`].
    pub contrast: Option<Contrast>,
    /// How large each text is drawn, against the size that its style gives; unsaid, that size.
    pub text_size: Option<TextSize>,
    /// Whether they asked for less motion: transitions end at once, those under way included,
    /// as `prefers-reduced-motion` asks of a web page.
    pub reduced_motion: Option<bool>,
    /// Whether they asked for less transparency: the windows' frames are solid, without
    /// margins, shadow or rounded corners, as `prefers-reduced-transparency` asks of a web page.
    pub reduced_transparency: Option<bool>,
}

/// A light interface, dark text on light, or a dark one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(clippy::exhaustive_enums, reason = "an interface is light or dark")]
pub enum ColorScheme {
    /// Dark text on a light background.
    Light,
    /// Light text on a dark background.
    Dark,
}

/// How much what is drawn stands out from what lies behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Contrast {
    /// As the look has it.
    #[default]
    Normal,
    /// More than the look's own.
    More,
}

impl Preferences {
    /// The preferences, a light or a dark interface preferred.
    #[must_use]
    pub fn color_scheme(mut self, color_scheme: ColorScheme) -> Self {
        self.color_scheme = Some(color_scheme);
        self
    }

    /// The preferences, with `contrast`.
    #[must_use]
    pub fn contrast(mut self, contrast: Contrast) -> Self {
        self.contrast = Some(contrast);
        self
    }

    /// The preferences, text drawn as large as `text_size` says.
    #[must_use]
    pub fn text_size(mut self, text_size: TextSize) -> Self {
        self.text_size = Some(text_size);
        self
    }

    /// The preferences, less motion asked, or full motion asked.
    #[must_use]
    pub fn reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = Some(reduced_motion);
        self
    }

    /// The preferences, less transparency asked, or full transparency asked.
    #[must_use]
    pub fn reduced_transparency(mut self, reduced_transparency: bool) -> Self {
        self.reduced_transparency = Some(reduced_transparency);
        self
    }

    /// These preferences, each one left unsaid taken from `others`: what a person chose in the application, completed by what
    /// the system says.
    ///
    /// ```
    /// use uwui_types::preferences::{ColorScheme, Preferences};
    ///
    /// let chosen = Preferences::default().reduced_motion(false);
    /// let system = Preferences::default().reduced_motion(true).color_scheme(ColorScheme::Dark);
    /// let both = chosen.or(&system);
    /// assert_eq!(both.reduced_motion, Some(false), "the application's own setting comes first");
    /// assert_eq!(both.color_scheme, Some(ColorScheme::Dark), "and stops no other");
    /// ```
    #[must_use]
    pub fn or(self, others: &Preferences) -> Self {
        Self {
            color_scheme: self.color_scheme.or(others.color_scheme),
            contrast: self.contrast.or(others.contrast),
            text_size: self.text_size.or_else(|| others.text_size.clone()),
            reduced_motion: self.reduced_motion.or(others.reduced_motion),
            reduced_transparency: self.reduced_transparency.or(others.reduced_transparency),
        }
    }
}

/// The size of text that the user chose, a curve from the size that a style gives a text to the
/// size it is drawn at: larger text may grow less, as on Android 14.
///
/// It holds *stops*, each a size and the size it becomes, sorted by size, the sizes they become
/// never falling. Between two stops a size is interpolated linearly; below the first, from zero to
/// it, so at the first stop's ratio; beyond the last, at the last stop's ratio. The default is the
/// curve of the factor 1, which changes nothing.
///
/// ```
/// use uwui_types::preferences::TextSize;
///
/// let twice = TextSize::factor(2.0).expect("2 is within 0.5 and 3");
/// assert_eq!(twice.scale(13.0), 26.0);
///
/// // Small text doubles; text of 30 grows by a quarter.
/// let curve = TextSize::curve(&[(8.0, 16.0), (30.0, 37.5)]).expect("sorted, within its ratios");
/// assert_eq!(curve.scale(4.0), 8.0);
/// assert_eq!(curve.scale(19.0), 26.75);
/// assert_eq!(curve.scale(60.0), 75.0);
///
/// assert!(TextSize::factor(4.0).is_err());
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct TextSize {
    /// The stops, sorted by size, never empty; a linear curve holds one.
    stops: Vec<(f32, f32)>,
}

/// The least and the most that the size of text multiplies a size by, GNOME's range: half, and
/// three times.
const RATIOS: std::ops::RangeInclusive<f32> = 0.5..=3.0;

/// Why a size of text was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextSizeError {
    /// A curve with no stop.
    Empty,
    /// A factor, a size or the size it becomes that is not a finite number above zero.
    NotPositive,
    /// A stop or a factor that multiplies a size by less than a half or more than three.
    OutOfRange,
    /// Stops whose sizes do not rise, or whose sizes become smaller as they rise.
    OutOfOrder,
}

impl fmt::Display for TextSizeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "a curve of the size of text needs one stop at least",
            Self::NotPositive => "a size of text is a finite number above zero",
            Self::OutOfRange => "a size of text multiplies a size by 0.5 to 3",
            Self::OutOfOrder => {
                "a curve's stops rise by their sizes, and the sizes they become never fall"
            }
        })
    }
}

impl std::error::Error for TextSizeError {}

impl TextSize {
    /// The curve that multiplies every size by `factor`, as GNOME's setting does.
    ///
    /// # Errors
    ///
    /// [`TextSizeError::NotPositive`] for a factor that is not a finite number above zero;
    /// [`TextSizeError::OutOfRange`] for one below 0.5 or above 3.
    pub fn factor(factor: f32) -> Result<Self, TextSizeError> {
        Self::curve(&[(1.0, factor)])
    }

    /// The curve through `stops`, each a size of text and the size it becomes, in logical pixels.
    ///
    /// # Errors
    ///
    /// [`TextSizeError::Empty`] for no stop; [`TextSizeError::NotPositive`] for a size that is not
    /// a finite number above zero; [`TextSizeError::OutOfRange`] for a stop that multiplies its
    /// size by less than 0.5 or more than 3; [`TextSizeError::OutOfOrder`] for sizes that do not
    /// rise, or sizes they become that fall.
    pub fn curve(stops: &[(f32, f32)]) -> Result<Self, TextSizeError> {
        if stops.is_empty() {
            return Err(TextSizeError::Empty);
        }
        for &(size, becomes) in stops {
            let positive = |value: f32| value.is_finite() && value > 0.0;
            if !positive(size) || !positive(becomes) {
                return Err(TextSizeError::NotPositive);
            }
            if !RATIOS.contains(&(becomes / size)) {
                return Err(TextSizeError::OutOfRange);
            }
        }
        if stops
            .windows(2)
            .any(|pair| pair[1].0 <= pair[0].0 || pair[1].1 < pair[0].1)
        {
            return Err(TextSizeError::OutOfOrder);
        }
        Ok(Self {
            stops: stops.to_vec(),
        })
    }

    /// The size that a text of `size` logical pixels is drawn at; `size` itself where it is not a
    /// finite number above zero.
    #[must_use]
    pub fn scale(&self, size: f32) -> f32 {
        if !(size.is_finite() && size > 0.0) {
            return size;
        }
        let first = self.stops[0];
        let last = self.stops[self.stops.len() - 1];
        if size <= first.0 {
            return size * (first.1 / first.0);
        }
        if size >= last.0 {
            return size * (last.1 / last.0);
        }
        let after = self.stops.partition_point(|&(stop, _)| stop <= size);
        let ((low, low_becomes), (high, high_becomes)) = (self.stops[after - 1], self.stops[after]);
        low_becomes + (high_becomes - low_becomes) * ((size - low) / (high - low))
    }

    /// What the curve multiplies a text of `size` by: 1 where `size` is not a finite number above
    /// zero.
    #[must_use]
    pub fn ratio(&self, size: f32) -> f32 {
        if size.is_finite() && size > 0.0 {
            self.scale(size) / size
        } else {
            1.0
        }
    }

    /// Whether it changes no size: the curve of the factor 1.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        self.stops.iter().all(|&(size, becomes)| size == becomes)
    }
}

impl Default for TextSize {
    fn default() -> Self {
        Self {
            stops: vec![(1.0, 1.0)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ColorScheme, Contrast, Preferences, TextSize, TextSizeError};

    #[test]
    fn each_preference_left_unsaid_is_taken_from_the_others_on_its_own() {
        let chosen = Preferences::default()
            .color_scheme(ColorScheme::Light)
            .contrast(Contrast::Normal)
            .text_size(TextSize::default())
            .reduced_motion(false)
            .reduced_transparency(false);
        let system = Preferences::default()
            .color_scheme(ColorScheme::Dark)
            .contrast(Contrast::More)
            .text_size(TextSize::factor(2.0).expect("within its range"))
            .reduced_motion(true)
            .reduced_transparency(true);
        assert_eq!(chosen.clone().or(&system), chosen);
        assert_eq!(Preferences::default().or(&system), system);
        assert_eq!(chosen.clone().or(&Preferences::default()), chosen);
        type Forget = fn(&mut Preferences);
        let each: [Forget; 5] = [
            |all| all.color_scheme = None,
            |all| all.contrast = None,
            |all| all.text_size = None,
            |all| all.reduced_motion = None,
            |all| all.reduced_transparency = None,
        ];
        for forget in each {
            let (mut asked, mut rest) = (chosen.clone(), system.clone());
            forget(&mut asked);
            // What is left once the one taken from the system is forgotten is the person's own.
            let mut both = asked.clone().or(&system);
            assert_ne!(both, asked);
            forget(&mut both);
            assert_eq!(both, asked);
            forget(&mut rest);
            assert_eq!(asked.clone().or(&rest), asked);
        }
    }

    #[test]
    fn a_factor_multiplies_every_size() {
        let size = TextSize::factor(1.5).expect("within its range");
        for text in [1.0, 11.5, 13.0, 100.0] {
            assert_eq!(size.scale(text), text * 1.5);
        }
        assert!(TextSize::default().is_identity());
        assert!(!size.is_identity());
        assert_eq!(TextSize::default().scale(13.0), 13.0);
    }

    #[test]
    fn a_curve_interpolates_its_stops_and_keeps_its_ends_ratios() {
        // Android 14's table at 200 %, three of its stops.
        let size = TextSize::curve(&[(8.0, 16.0), (14.0, 26.0), (100.0, 100.0)]).expect("valid");
        assert_eq!(size.scale(8.0), 16.0);
        assert_eq!(
            size.scale(11.0),
            21.0,
            "halfway between the first two stops"
        );
        assert_eq!(size.scale(4.0), 8.0, "below the first stop, at its ratio");
        assert_eq!(size.scale(200.0), 200.0, "beyond the last, at its ratio");
        assert_eq!(size.scale(14.0), 26.0);
    }

    #[test]
    fn what_a_size_cannot_be_is_refused() {
        assert_eq!(TextSize::curve(&[]), Err(TextSizeError::Empty));
        for factor in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(TextSize::factor(factor), Err(TextSizeError::NotPositive));
        }
        assert_eq!(TextSize::factor(0.49), Err(TextSizeError::OutOfRange));
        assert_eq!(TextSize::factor(3.01), Err(TextSizeError::OutOfRange));
        assert!(TextSize::factor(0.5).is_ok() && TextSize::factor(3.0).is_ok());
        assert_eq!(
            TextSize::curve(&[(14.0, 26.0), (8.0, 16.0)]),
            Err(TextSizeError::OutOfOrder),
            "sizes that fall"
        );
        assert_eq!(
            TextSize::curve(&[(8.0, 16.0), (8.0, 16.0)]),
            Err(TextSizeError::OutOfOrder),
            "a size given twice"
        );
        assert_eq!(
            TextSize::curve(&[(8.0, 16.0), (10.0, 15.0)]),
            Err(TextSizeError::OutOfOrder),
            "sizes that become smaller"
        );
    }

    #[test]
    fn a_size_that_is_no_size_is_kept() {
        let size = TextSize::factor(2.0).expect("within its range");
        assert_eq!(size.scale(0.0), 0.0);
        assert!(size.scale(f32::NAN).is_nan());
        assert_eq!(size.ratio(-3.0), 1.0);
    }
}
