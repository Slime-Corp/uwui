//! What the numbers of an image mean: a [`ColorDescription`], on the model of Wayland's protocol of
//! color management, so that a host may tell a compositor what the image's file said.

use std::sync::Arc;

/// What the numbers of an image or of a surface mean: the colors of its [`Primaries`], the curve of
/// its [`Transfer`], the light of its [`Luminances`] and, where it is known, the display that it was
/// [mastered](Mastering) on. sRGB unless told otherwise ([`ColorDescription::SRGB`]).
///
/// Its fields are private, so that it may say more later, an ICC profile among them, without
/// breaking a program. One of sRGB holds nothing; a copy of another shares what it holds.
///
/// ```
/// use uwui_types::color::{ColorDescription, Primaries, Transfer};
///
/// // A photograph of a phone's, of more saturated colors than sRGB's.
/// let photograph = ColorDescription::new(Primaries::DISPLAY_P3, Transfer::Srgb);
/// assert_ne!(photograph, ColorDescription::SRGB);
/// // A film in HDR10, whose white is of 203 cd/m² unless it says otherwise.
/// let film = ColorDescription::new(Primaries::BT2020, Transfer::Pq);
/// assert_eq!(film.luminances().reference_white(), 203.0);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColorDescription {
    /// `None` for [`ColorDescription::SRGB`], and for it alone, so that equal ones compare equal.
    told: Option<Arc<Told>>,
}

/// What a description other than sRGB's says.
#[derive(Clone, Debug, PartialEq)]
struct Told {
    primaries: Primaries,
    transfer: Transfer,
    luminances: Luminances,
    mastering: Option<Mastering>,
}

impl Told {
    const SRGB: Self = Self {
        primaries: Primaries::SRGB,
        transfer: Transfer::Srgb,
        luminances: Luminances::SRGB,
        mastering: None,
    };
}

impl ColorDescription {
    /// sRGB's, that of an image which says nothing of its colors.
    pub const SRGB: Self = Self { told: None };

    /// That of `primaries` and `transfer`, of the luminances that `transfer` implies
    /// ([`Transfer::luminances`]), its mastering display unknown.
    #[must_use]
    pub fn new(primaries: Primaries, transfer: Transfer) -> Self {
        Self::of(Told {
            primaries,
            transfer,
            luminances: transfer.luminances(),
            mastering: None,
        })
    }

    /// The same, of `luminances`; for [`Transfer::Pq`], whose numbers name luminances themselves,
    /// their most stays 10 000 cd/m² above their black, as Wayland's protocol has it.
    #[must_use]
    pub fn with_luminances(self, luminances: Luminances) -> Self {
        let max = match self.transfer() {
            // Above the black, however bright, where the sum is rounded back to it.
            Transfer::Pq => (luminances.min + PQ_SWING).max(luminances.min.next_up()),
            _ => luminances.max,
        };
        Self::of(Told {
            luminances: Luminances { max, ..luminances },
            ..self.told().clone()
        })
    }

    /// The same, mastered on the display `mastering`.
    #[must_use]
    pub fn with_mastering(self, mastering: Mastering) -> Self {
        Self::of(Told {
            mastering: Some(mastering),
            ..self.told().clone()
        })
    }

    /// The colors that its red, green, blue and white are.
    #[must_use]
    pub fn primaries(&self) -> Primaries {
        self.told().primaries
    }

    /// The curve that its numbers follow.
    #[must_use]
    pub fn transfer(&self) -> Transfer {
        self.told().transfer
    }

    /// The light that its numbers stand for.
    #[must_use]
    pub fn luminances(&self) -> Luminances {
        self.told().luminances
    }

    /// The display that the content was mastered on, if it is known.
    #[must_use]
    pub fn mastering(&self) -> Option<Mastering> {
        self.told().mastering
    }

    fn of(told: Told) -> Self {
        Self {
            told: (told != Told::SRGB).then(|| Arc::new(told)),
        }
    }

    fn told(&self) -> &Told {
        self.told.as_deref().unwrap_or(&Told::SRGB)
    }
}

/// The colors that the full red, green and blue of a space are, and its white: places in the CIE's
/// diagram of 1931, x then y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Primaries {
    red: [f32; 2],
    green: [f32; 2],
    blue: [f32; 2],
    white: [f32; 2],
}

/// The white of daylight that every named space here has, D65.
const D65: [f32; 2] = [0.3127, 0.3290];

impl Primaries {
    /// sRGB's, BT.709's too.
    pub const SRGB: Self = Self {
        red: [0.64, 0.33],
        green: [0.30, 0.60],
        blue: [0.15, 0.06],
        white: D65,
    };
    /// Display P3's, of phones and wide-gamut screens.
    pub const DISPLAY_P3: Self = Self {
        red: [0.680, 0.320],
        green: [0.265, 0.690],
        blue: [0.150, 0.060],
        white: D65,
    };
    /// BT.2020's, of films and televisions in HDR.
    pub const BT2020: Self = Self {
        red: [0.708, 0.292],
        green: [0.170, 0.797],
        blue: [0.131, 0.046],
        white: D65,
    };

    /// Those at these places of the diagram, x then y; `None` where they make no space of colors:
    /// the white must lie within the triangle of the three others, its y above 0.
    #[must_use]
    pub fn new(red: [f32; 2], green: [f32; 2], blue: [f32; 2], white: [f32; 2]) -> Option<Self> {
        // Which side of the line from `from` to `to` the white lies on, and how far; no number is
        // on neither side.
        let side = |from: [f32; 2], to: [f32; 2]| {
            (to[0] - from[0]) * (white[1] - from[1]) - (to[1] - from[1]) * (white[0] - from[0])
        };
        let sides = [side(red, green), side(green, blue), side(blue, red)];
        let within = sides.iter().all(|&side| side > 0.0) || sides.iter().all(|&side| side < 0.0);
        let finite = [red, green, blue, white]
            .iter()
            .flatten()
            .all(|place| place.is_finite());
        (within && finite && white[1] > 0.0).then_some(Self {
            red,
            green,
            blue,
            white,
        })
    }

    /// Its red.
    #[must_use]
    pub const fn red(self) -> [f32; 2] {
        self.red
    }

    /// Its green.
    #[must_use]
    pub const fn green(self) -> [f32; 2] {
        self.green
    }

    /// Its blue.
    #[must_use]
    pub const fn blue(self) -> [f32; 2] {
        self.blue
    }

    /// Its white.
    #[must_use]
    pub const fn white(self) -> [f32; 2] {
        self.white
    }
}

/// The curve between the numbers that an image keeps and light: its *transfer function*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Transfer {
    /// sRGB's (IEC 61966-2-1), going on beyond 0 to 1 as [`Color`](super::Color)'s numbers do.
    Srgb,
    /// None: the numbers are in proportion to light. As with sRGB's curve, 1.0 is the most of the
    /// [`Luminances`], which is the reference white unless they say otherwise, and a number above goes
    /// beyond.
    Linear,
    /// The perceptual quantizer of HDR10 (SMPTE ST 2084), whose numbers name luminances.
    Pq,
    /// Hybrid log-gamma (BT.2100), of televisions' broadcasts in HDR.
    Hlg,
}

/// How far the light of the numbers of [`Transfer::Pq`] goes above their black, in cd/m².
const PQ_SWING: f32 = 10_000.0;

impl Transfer {
    /// The luminances of a content of this curve that says nothing of them, as Wayland's protocol of
    /// color management gives them.
    #[must_use]
    pub const fn luminances(self) -> Luminances {
        match self {
            Self::Srgb | Self::Linear => Luminances::SRGB,
            Self::Pq => Luminances {
                max: Luminances::HDR.min + PQ_SWING,
                ..Luminances::HDR
            },
            Self::Hlg => Luminances::HDR,
        }
    }
}

/// The light that an image's numbers stand for, in cd/m².
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luminances {
    min: f32,
    max: f32,
    reference_white: f32,
}

impl Luminances {
    /// Those of sRGB's screen of reference.
    const SRGB: Self = Self {
        min: 0.2,
        max: 80.0,
        reference_white: 80.0,
    };
    /// Those of BT.2100's.
    const HDR: Self = Self {
        min: 0.005,
        max: 1000.0,
        reference_white: 203.0,
    };

    /// From `min`, what its black gives, to `max`, what its full numbers give, and
    /// `reference_white`, the white of a page of text in it, which shows as bright as an interface's
    /// own; that white may lie above `max`. `None` where they are no luminances: a number below 0
    /// or without end, a most or a white no brighter than the black.
    #[must_use]
    pub fn new(min: f32, max: f32, reference_white: f32) -> Option<Self> {
        let told = min >= 0.0 && max > min && reference_white > min;
        (told && max.is_finite() && reference_white.is_finite()).then_some(Self {
            min,
            max,
            reference_white,
        })
    }

    /// What its black gives.
    #[must_use]
    pub const fn min(self) -> f32 {
        self.min
    }

    /// What its full numbers give, 1.0 of [`Transfer::Srgb`] and of [`Transfer::Linear`].
    #[must_use]
    pub const fn max(self) -> f32 {
        self.max
    }

    /// Its white of reference, which shows as bright as an interface's own, 1.0 of a
    /// [`Color`](super::Color).
    #[must_use]
    pub const fn reference_white(self) -> f32 {
        self.reference_white
    }
}

/// The display that a content was mastered on, as HDR10's metadata names it (SMPTE ST 2086): no
/// color of the content was seen beyond it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mastering {
    primaries: Primaries,
    min: f32,
    max: f32,
}

impl Mastering {
    /// A display of `primaries`, whose light goes from `min` to `max` cd/m²; `None` where these are
    /// no luminances, as [`Luminances::new`] says.
    #[must_use]
    pub fn new(primaries: Primaries, min: f32, max: f32) -> Option<Self> {
        (min >= 0.0 && max > min && max.is_finite()).then_some(Self {
            primaries,
            min,
            max,
        })
    }

    /// Its primaries.
    #[must_use]
    pub const fn primaries(self) -> Primaries {
        self.primaries
    }

    /// The light of its black, in cd/m².
    #[must_use]
    pub const fn min(self) -> f32 {
        self.min
    }

    /// The most light that it gives, in cd/m².
    #[must_use]
    pub const fn max(self) -> f32 {
        self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_says_what_it_was_told_and_srgb_however_told_is_the_same() {
        assert_eq!(
            ColorDescription::new(Primaries::SRGB, Transfer::Srgb),
            ColorDescription::SRGB
        );
        assert_eq!(ColorDescription::default(), ColorDescription::SRGB);
        assert_eq!(ColorDescription::SRGB.primaries(), Primaries::SRGB);

        let screen = Mastering::new(Primaries::DISPLAY_P3, 0.0001, 1000.0).expect("a display");
        // The numbers of PQ go to 10 000 cd/m², whatever the film says.
        let light = Luminances::new(0.0, 10_000.0, 100.0).expect("luminances");
        let said = Luminances::new(0.0, 1000.0, 100.0).expect("luminances");
        let film = ColorDescription::new(Primaries::BT2020, Transfer::Pq);
        assert_eq!(film.mastering(), None);
        let told = film.clone().with_luminances(said).with_mastering(screen);
        assert_eq!(
            (told.primaries(), told.transfer()),
            (Primaries::BT2020, Transfer::Pq)
        );
        assert_eq!((told.luminances(), told.mastering()), (light, Some(screen)));
        assert_ne!(told, film);
        let bright = ColorDescription::new(Primaries::SRGB, Transfer::Linear).with_luminances(said);
        assert_eq!(bright.luminances(), said);
        assert_eq!(film.luminances().reference_white(), 203.0);
        // Its own luminances, said again, change nothing; a black however bright stays below the most.
        assert_eq!(film.clone().with_luminances(film.luminances()), film);
        for (min, max, white) in [(20_000.0, 30_000.0, 25_000.0), (1e12, 3e12, 2e12)] {
            let dazzling = Luminances::new(min, max, white).expect("luminances");
            let held = film.clone().with_luminances(dazzling).luminances();
            assert_eq!(Luminances::new(held.min(), held.max(), white), Some(held));
        }
    }

    #[test]
    fn what_makes_no_space_nor_light_is_refused() {
        let Primaries {
            red,
            green,
            blue,
            white,
        } = Primaries::SRGB;
        assert_eq!(
            Primaries::new(red, green, blue, white),
            Some(Primaries::SRGB)
        );
        // Turned the other way, still a triangle around its white.
        assert!(Primaries::new(blue, green, red, white).is_some());
        assert_eq!(Primaries::new(red, green, blue, [0.7, 0.3]), None);
        assert_eq!(Primaries::new(red, red, red, white), None);
        // A triangle around a white of no light, by which nothing can be divided.
        let below = [[0.0, -0.5], [0.5, 0.5], [1.0, -0.5]];
        assert_eq!(
            Primaries::new(below[0], below[1], below[2], [0.5, 0.0]),
            None
        );
        assert_eq!(Primaries::new(red, green, blue, [f32::NAN, 0.3]), None);
        assert_eq!(
            Primaries::new([f32::INFINITY, 0.3], green, blue, white),
            None
        );

        assert!(Luminances::new(0.0, 80.0, 203.0).is_some());
        for [min, max, white] in [
            [-1.0, 80.0, 80.0],
            [80.0, 80.0, 90.0],
            [1.0, 80.0, 1.0],
            [f32::NAN, 80.0, 80.0],
            [0.0, f32::INFINITY, 80.0],
            [0.0, 80.0, f32::NAN],
        ] {
            assert_eq!(
                Luminances::new(min, max, white),
                None,
                "{min} {max} {white}"
            );
        }
        assert_eq!(Mastering::new(Primaries::SRGB, 5.0, 1.0), None);
        assert_eq!(Mastering::new(Primaries::SRGB, 0.0, f32::NAN), None);
    }

    /// An element, and an item of a display list, hold one each: it must not make them grow.
    #[test]
    fn a_description_takes_a_pointer() {
        assert_eq!(size_of::<ColorDescription>(), size_of::<usize>());
    }
}
