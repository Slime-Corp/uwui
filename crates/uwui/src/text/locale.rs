//! The language and the region of who uses an application, by which its texts show their numbers.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

/// The language that an application speaks and the region whose customs it follows, as a BCP 47 tag names them,
/// `en`, `fr-CA`, `zh-Hant-TW` ([`Ui::set_locale`](crate::tree::Ui::set_locale)).
///
/// Numbers are read and written by it: their decimals follow a point or a comma, as the Common Locale Data
/// Repository says of the locale. Their digits are not put in groups, and are those of Latin in every language.
///
/// `en-XA` is the fake language of tests, in which every [message](crate::message!) shows changed and longer: what
/// a test shows an interface in to find the texts that no translation would reach, and those without room for one.
///
/// ```
/// use uwui::text::Locale;
///
/// let quebec = Locale::new("fr_ca")?;
/// assert_eq!(quebec.tag(), "fr-CA");
/// assert_eq!(quebec.number(-1234.5), "-1234,5");
/// assert_eq!(quebec.read_number("2,5"), Some(2.5));
/// # Ok::<(), uwui::text::LocaleError>(())
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Locale(Arc<Known>);

/// The most decimals that a number is written with: the least that an `f64` holds has 1,074.
const MOST_DECIMALS: usize = 1_100;

/// What is known of a locale.
#[derive(PartialEq, Eq, Hash)]
struct Known {
    tag: Box<str>,
    decimal: Decimal,
    fake: bool,
}

/// What stands between a number's whole part and its decimals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Decimal {
    Point,
    Comma,
}

impl Decimal {
    /// `number`, as Rust writes one, with its decimals after this.
    pub(crate) fn spelled(self, number: String) -> String {
        match self {
            Self::Point => number,
            Self::Comma => number.replace('.', ","),
        }
    }

    /// `text` as Rust would read its number: a point is read beside a comma, which a keypad or a program types.
    pub(crate) fn plain(self, text: &str) -> String {
        match self {
            Self::Point => text.to_owned(),
            Self::Comma => text.replace(',', "."),
        }
    }
}

/// English, of no region.
impl Default for Locale {
    fn default() -> Self {
        Self(Arc::new(Known {
            tag: "en".into(),
            decimal: Decimal::Point,
            fake: false,
        }))
    }
}

impl fmt::Debug for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Locale").field(&self.tag()).finish()
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag())
    }
}

/// Why a text is no [`Locale`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocaleError(());

impl fmt::Display for LocaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "a locale is a tag of BCP 47: a language, then what makes it more precise, `en`, `fr-CA`, `zh-Hant-TW`",
        )
    }
}

impl Error for LocaleError {}

/// The most bytes that a tag holds, past every one in use.
const TAG_BYTES: usize = 64;

impl Locale {
    /// The locale that `tag` names, its parts after `-` or `_`, in small letters or capitals. One of a language
    /// that uwui does not know is a locale too, whose decimals follow a point.
    ///
    /// # Errors
    ///
    /// [`LocaleError`], where `tag` has not the form of BCP 47.
    pub fn new(tag: &str) -> Result<Self, LocaleError> {
        let parts: Vec<&str> = tag.split(['-', '_']).collect();
        let (language, others) = parts.split_first().ok_or(LocaleError(()))?;
        let is_language = (2..=8).contains(&language.len())
            && language.bytes().all(|byte| byte.is_ascii_alphabetic());
        let is_part = |part: &&str| {
            (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
        };
        // A part of one character begins an extension, which one more part follows.
        let ends_short = others.last().is_some_and(|part| part.len() == 1);
        if tag.len() > TAG_BYTES || !is_language || !others.iter().all(is_part) || ends_short {
            return Err(LocaleError(()));
        }
        let language = language.to_ascii_lowercase();
        let named = others.iter().take_while(|part| part.len() > 1);
        let named: Vec<String> = named.map(|part| in_case(part)).collect();
        let extensions = others[named.len()..]
            .iter()
            .map(|part| part.to_ascii_lowercase());
        let decimal = decimal_of(&language, &named);
        let fake = language == "en" && named == ["XA"];
        let parts: Vec<String> = [language]
            .into_iter()
            .chain(named)
            .chain(extensions)
            .collect();
        Ok(Self(Arc::new(Known {
            tag: parts.join("-").into(),
            decimal,
            fake,
        })))
    }

    /// Its tag, in the letters that BCP 47 recommends, `zh-Hant-TW`.
    pub fn tag(&self) -> &str {
        &self.0.tag
    }

    /// `value` as its texts write it: every digit that Rust's shortest form has, after a point or a comma.
    pub fn number(&self, value: f64) -> String {
        self.0.decimal.spelled(value.to_string())
    }

    /// `value` rounded to `decimals` decimals, all of them written, 1,100 at most: no number has more.
    pub fn rounded(&self, value: f64, decimals: usize) -> String {
        let decimals = decimals.min(MOST_DECIMALS);
        self.0.decimal.spelled(format!("{value:.decimals$}"))
    }

    /// The finite number that `text` reads as, blanks around it left out; none for another text. Where decimals
    /// follow a comma, a point is read too, as a keypad types one.
    pub fn read_number(&self, text: &str) -> Option<f64> {
        let number: f64 = self.0.decimal.plain(text.trim()).parse().ok()?;
        number.is_finite().then_some(number)
    }

    pub(crate) fn decimal(&self) -> Decimal {
        self.0.decimal
    }

    /// Whether it is the fake language of tests.
    pub(crate) fn is_fake(&self) -> bool {
        self.0.fake
    }
}

/// The number that a person reads of `value`, `0.1`, whose own digits in an `f64` are more.
pub(crate) fn widened(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

/// `part` of a tag after its language: a writing system `Hant`, a region `TW`, anything else in small letters.
fn in_case(part: &str) -> String {
    let small = part.to_ascii_lowercase();
    let letters = part.bytes().all(|byte| byte.is_ascii_alphabetic());
    match part.len() {
        2 if letters => small.to_ascii_uppercase(),
        4 if letters => small[..1].to_ascii_uppercase() + &small[1..],
        _ => small,
    }
}

/// What the decimals of `language` follow, in the region and the writing system of `named`.
fn decimal_of(language: &str, named: &[String]) -> Decimal {
    let among = |list: &str, name: &str| list.split_ascii_whitespace().any(|each| each == name);
    let others = OTHER.iter().find(|(of, _)| *of == language);
    let other = others.is_some_and(|(_, others)| named.iter().any(|part| among(others, part)));
    if among(COMMA, language) == other {
        Decimal::Point
    } else {
        Decimal::Comma
    }
}

/// The languages whose decimals follow a comma; in every other, they follow a point. As the Common Locale Data
/// Repository 47 has them (`decimal` of each locale's `latn` symbols; Unicode-3.0), read through Babel 2.18.
const COMMA: &str = "\
    af agq ast az bas be bg blo br bs ca cs cv da de dsb dua dyo el eo es et eu ewo ff fi fo fr fy \
    gl hr hsb ht hu hy ia id ie is it jgo jv ka kab kea kgp kk kkj kl ksf ku ky lb lij lld ln lo \
    lt lu lv mgh mk mua nb nl nmg nn nnh no nr pl ps pt rn ro ru rw sah sc se seh sg shi sk sl smn \
    sq sr ss su sv tg tk tok tr ts tt tzm uk uz ve vec vi wo yav yrl zgh";
/// The regions and the writing systems where a language takes the other of the two, from the same data.
const OTHER: &[(&str, &str)] = &[
    ("ar", "DZ LB LY MA MR TN"),
    ("az", "Arab Cyrl"),
    ("de", "CH LI"),
    (
        "en",
        "AT BE CZ DE DK ES FI FR HU ID IT NL NO PL PT RO SE SI SK ZA",
    ),
    ("es", "419 BR BZ CU DO GT HN MX NI PA PE PR SV US"),
    ("ff", "Adlm"),
    ("it", "CH"),
    ("kk", "Arab"),
    ("ms", "BN ID"),
    ("qu", "BO"),
    ("sw", "CD"),
];

#[cfg(test)]
mod tests {
    use super::{Decimal, Locale};

    fn of(tag: &str) -> Locale {
        Locale::new(tag).expect("a tag")
    }

    #[test]
    fn a_locale_writes_its_decimals_as_its_region_does() {
        for tag in [
            "en",
            "en-GB",
            "ja",
            "zh-Hant-TW",
            "de-CH",
            "es-MX",
            "ar-EG",
            "xx",
            "fr-x-de",
        ] {
            let point = Decimal::Point;
            let expected = if tag.starts_with("fr") {
                Decimal::Comma
            } else {
                point
            };
            assert_eq!(of(tag).decimal(), expected, "{tag}");
        }
        for tag in [
            "fr", "de", "de-AT", "es", "es-AR", "pt-BR", "en-ZA", "en-DE", "ar-MA", "ru-RU",
        ] {
            assert_eq!(of(tag).decimal(), Decimal::Comma, "{tag}");
        }
        // What an extension holds is no region.
        assert_eq!(of("en-u-rg-dezzzz").decimal(), Decimal::Point);
    }

    #[test]
    fn a_tag_is_told_in_one_form_and_one_that_is_none_is_refused() {
        for (given, tag) in [
            ("FR_ca", "fr-CA"),
            ("zh-hant-tw", "zh-Hant-TW"),
            ("es-419", "es-419"),
            ("sl-Rozaj", "sl-rozaj"),
            ("en-U-CA-Buddhist", "en-u-ca-buddhist"),
        ] {
            assert_eq!(of(given).tag(), tag);
            assert_eq!(of(given), of(tag));
        }
        let long = format!("en{}", "-abcdefgh".repeat(1000));
        for none in [
            "",
            "-",
            "e",
            "C",
            "fr-",
            "fr--CA",
            "fr_FR.UTF-8",
            "français",
            "en u",
            "en-x",
            "123",
            &long,
        ] {
            assert!(Locale::new(none).is_err(), "{none}");
        }
        assert_eq!(Locale::default(), of("en"));
    }

    #[test]
    fn a_number_reads_back_as_it_was_written() {
        for tag in ["en", "fr"] {
            let locale = of(tag);
            for value in [0.0, -0.1, 1234.5, 1e21, 5e-324, f64::MAX] {
                assert_eq!(
                    locale.read_number(&locale.number(value)),
                    Some(value),
                    "{tag}"
                );
            }
        }
        assert_eq!(of("fr").rounded(0.5, 2), "0,50");
        assert_eq!(of("fr").read_number(" 2.5 "), Some(2.5));
        assert_eq!(of("en").read_number("2,5"), None);
        assert_eq!(of("de").read_number("1.000,5"), None);
        for none in ["", "NaN", "inf", "1e999", "1 2"] {
            assert_eq!(of("fr").read_number(none), None, "{none}");
        }
    }
}
