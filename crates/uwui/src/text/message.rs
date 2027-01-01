//! What a text for a person is: a message, which a translation replaces, or a literal, which none does.

use std::borrow::Cow;
use std::fmt::Write as _;

use super::Locale;

/// A text for a person: a [message](crate::message!), which has an identity that a translation finds it by, or a
/// [`literal`], which is never translated. A widget on [the contract](crate::behaviour) writes no other, so that no
/// text is forgotten once a program is translated.
///
/// uwui has no translations yet: until it has, a message shows the English that it is written in, its numbers
/// written by the [`Locale`].
///
/// ```
/// use uwui::message;
/// use uwui::text::{Locale, Text, literal};
///
/// let save = message!("save-the-playlist", "Save");
/// let file = literal("Évora.flac");
/// let songs = |count: usize| {
///     message!(
///         "playlist-songs",
///         match count { one => "{count} song", other => "{count} songs" },
///         count = count
///     )
/// };
/// let english = Locale::default();
/// assert_eq!(save.written(&english), "Save");
/// assert_eq!(file.written(&english), "Évora.flac");
/// assert_eq!(songs(1).written(&english), "1 song");
/// assert_eq!(songs(12).written(&english), "12 songs");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Text(Said);

#[derive(Clone, Debug, PartialEq)]
enum Said {
    Literal(Cow<'static, str>),
    Message {
        source: &'static Source,
        /// The value of each of its source's arguments, in their order.
        arguments: Box<[Argument]>,
    },
}

/// `text` as it is, in every language: a file's name, a brand, what a person typed, a glyph of an icon. What a
/// translator would write otherwise is a [message](crate::message!).
pub fn literal(text: impl Into<Cow<'static, str>>) -> Text {
    Text(Said::Literal(text.into()))
}

/// A text without a character, which a widget's description starts from before it is given its own.
impl Default for Text {
    fn default() -> Self {
        literal("")
    }
}

/// What a message holds in a place of its own: a number, which the locale writes, or a text, which shows as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Argument(Held);

#[derive(Clone, Debug, PartialEq)]
enum Held {
    Whole(i128),
    Number(f64),
    Rounded(f64, usize),
    Text(Cow<'static, str>),
}

impl Argument {
    /// `value` rounded to `decimals` decimals, all of them written, `0.50`, as [`Locale::rounded`] does.
    pub fn rounded(value: f64, decimals: usize) -> Self {
        Self(Held::Rounded(value, decimals))
    }

    fn write(&self, locale: &Locale, into: &mut String) {
        match &self.0 {
            Held::Whole(value) => {
                let _ = write!(into, "{value}");
            }
            Held::Number(value) => into.push_str(&locale.number(*value)),
            Held::Rounded(value, decimals) => into.push_str(&locale.rounded(*value, *decimals)),
            Held::Text(text) => into.push_str(text),
        }
    }

    /// Whether English says "one song" of it as it is written: of 1 and of -1, unless decimals are written after it.
    fn is_one(&self) -> bool {
        match self.0 {
            Held::Whole(value) => value.unsigned_abs() == 1,
            Held::Number(value) => value.abs() == 1.0,
            // Half goes to the even number, as it is written.
            Held::Rounded(value, 0) => value.round_ties_even().abs() == 1.0,
            Held::Rounded(..) | Held::Text(_) => false,
        }
    }
}

macro_rules! whole {
    ($($whole:ty),*) => {$(
        impl From<$whole> for Argument {
            fn from(value: $whole) -> Self {
                Self(Held::Whole(value as i128))
            }
        }
    )*};
}

whole!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl From<f64> for Argument {
    fn from(value: f64) -> Self {
        Self(Held::Number(value))
    }
}

/// The number that a person reads of it, `0.1`, which a widening would lengthen.
impl From<f32> for Argument {
    fn from(value: f32) -> Self {
        Self(Held::Number(super::widened(value)))
    }
}

impl From<String> for Argument {
    fn from(text: String) -> Self {
        Self(Held::Text(text.into()))
    }
}

impl From<&'static str> for Argument {
    fn from(text: &'static str) -> Self {
        Self(Held::Text(text.into()))
    }
}

/// A message as a program's code writes it, checked as the program is compiled. Only [`message!`](crate::message!)
/// makes one.
#[doc(hidden)]
#[derive(Debug, PartialEq)]
pub struct Source {
    identity: &'static str,
    /// The argument that chooses between `one` and `other`; none for a message of one form.
    counted: Option<usize>,
    one: &'static str,
    other: &'static str,
    arguments: &'static [&'static str],
}

/// Each refuses, as the program is compiled, what [`message!`](crate::message!) says that it does.
#[allow(
    clippy::missing_panics_doc,
    reason = "it runs as the program is compiled"
)]
impl Source {
    pub const fn new(
        identity: &'static str,
        source: &'static str,
        arguments: &'static [&'static str],
    ) -> Self {
        assert!(
            is_name(identity),
            "a message's identity is a letter, then letters, digits, `-` and `_`: \"playlist-songs\""
        );
        check_arguments(source, arguments);
        Self {
            identity,
            counted: None,
            one: source,
            other: source,
            arguments,
        }
    }

    pub const fn counted(
        identity: &'static str,
        by: &'static str,
        [one, other]: [&'static str; 2],
        arguments: &'static [&'static str],
    ) -> Self {
        assert!(
            is_name(identity),
            "a message's identity is a letter, then letters, digits, `-` and `_`: \"playlist-songs\""
        );
        check_places(one, arguments);
        check_arguments(other, arguments);
        let counted = place_of(by.as_bytes(), arguments);
        assert!(
            counted.is_some(),
            "a message chooses its form by one of its own arguments: `match count` takes `count = n`"
        );
        Self {
            identity,
            counted,
            one,
            other,
            arguments,
        }
    }
}

/// Whether Fluent, the system of translation that uwui is to read, takes `name` for a message or an argument.
const fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut valid = !bytes.is_empty() && bytes[0].is_ascii_alphabetic();
    let mut at = 0;
    while at < bytes.len() {
        valid &= bytes[at].is_ascii_alphanumeric() || bytes[at] == b'-' || bytes[at] == b'_';
        at += 1;
    }
    valid
}

/// The place of `name` among `arguments`.
const fn place_of(name: &[u8], arguments: &[&str]) -> Option<usize> {
    let mut place = 0;
    while place < arguments.len() {
        let argument = arguments[place].as_bytes();
        let mut same = argument.len() == name.len();
        let mut at = 0;
        while same && at < name.len() {
            same = argument[at] == name[at];
            at += 1;
        }
        if same {
            return Some(place);
        }
        place += 1;
    }
    None
}

/// Refuses a `source` with a place that none of `arguments` fills; gives those which fill one, a bit for each.
const fn check_places(source: &str, arguments: &[&str]) -> u64 {
    let bytes = source.as_bytes();
    let mut filled = 0;
    let mut at = 0;
    while at < bytes.len() {
        assert!(
            bytes[at] != b'}',
            "a message has a closing brace without an opening one: a brace to show is an argument, as a text"
        );
        if bytes[at] == b'{' {
            let start = at + 1;
            while at < bytes.len() && bytes[at] != b'}' {
                at += 1;
            }
            assert!(
                at < bytes.len(),
                "a message has an opening brace that nothing closes: a brace to show is an argument, as a text"
            );
            let name = bytes.split_at(at).0.split_at(start).1;
            match place_of(name, arguments) {
                Some(place) => filled |= 1 << place,
                None => {
                    panic!(
                        "a message has a place that no argument fills: give `count = n` after it"
                    )
                }
            }
        }
        at += 1;
    }
    filled
}

/// Refuses a `source` whose places and `arguments` are not the same.
const fn check_arguments(source: &str, arguments: &[&str]) {
    assert!(arguments.len() < 64, "a message takes 63 arguments at most");
    let mut at = 0;
    while at < arguments.len() {
        assert!(
            is_name(arguments[at]),
            "the name of a message's argument is a letter of English, then letters, digits and `_`: `count = n`"
        );
        at += 1;
    }
    assert!(
        check_places(source, arguments) == (1 << arguments.len()) - 1,
        "a message has an argument that none of its places shows"
    );
}

impl Text {
    /// Only [`message!`](crate::message!) makes one.
    #[doc(hidden)]
    pub fn of_source(source: &'static Source, arguments: Box<[Argument]>) -> Self {
        Self(Said::Message { source, arguments })
    }

    /// The identity of a message; none for a literal.
    pub fn identity(&self) -> Option<&'static str> {
        match &self.0 {
            Said::Literal(_) => None,
            Said::Message { source, .. } => Some(source.identity),
        }
    }

    /// Whether it shows no character, whatever the language.
    pub fn is_empty(&self) -> bool {
        match &self.0 {
            Said::Literal(text) => text.is_empty(),
            Said::Message { source, .. } => source.other.is_empty(),
        }
    }

    /// The text as a person of `locale` reads it. A widget gives its [`Text`] to its context, which writes it in the
    /// application's own locale; this is for what takes a string alone, which is then written again at each
    /// [change of locale](crate::tree::Ui::set_locale) by who asked it.
    pub fn written(&self, locale: &Locale) -> Cow<'_, str> {
        let (source, arguments) = match &self.0 {
            Said::Literal(text) => return Cow::Borrowed(text),
            Said::Message { source, arguments } => (source, arguments),
        };
        let one = (source.counted).is_some_and(|counted| arguments[counted].is_one());
        let form = if one { source.one } else { source.other };
        if arguments.is_empty() && !locale.is_fake() {
            return Cow::Borrowed(form);
        }
        let mut written = String::with_capacity(form.len() * 2);
        let mut left = form;
        while let Some((before, after)) = left.split_once('{') {
            write_words(before, locale, &mut written);
            // Both are there: the source was checked as it was compiled.
            let (name, after) = after.split_once('}').unwrap_or((after, ""));
            let place = place_of(name.as_bytes(), source.arguments);
            if let Some(argument) = place.and_then(|place| arguments.get(place)) {
                argument.write(locale, &mut written);
            }
            left = after;
        }
        write_words(left, locale, &mut written);
        if locale.is_fake() {
            return Cow::Owned(super::fake::longer(&written));
        }
        Cow::Owned(written)
    }
}

/// Writes `words`, which are a message's own.
fn write_words(words: &str, locale: &Locale, into: &mut String) {
    if locale.is_fake() {
        into.extend(words.chars().map(super::fake::changed));
    } else {
        into.push_str(words);
    }
}

/// A [`Text`](crate::text::Text) that a translation replaces: its identity, which names it in every language, then
/// the English that it shows until there is one, whose places in braces its arguments fill.
///
/// An identity stays as long as what the message says: once its English says something else, it takes another, or its
/// translations go on saying what it said. It names what the text is for, `delete-playlist`, rather than its words.
/// That of a crate that others use starts with the crate's name, as `uwui-picker-hue`, so that two never have the
/// same.
///
/// A number among the arguments shows as the [`Locale`](crate::text::Locale) writes it, and
/// [`Argument::rounded`](crate::text::Argument::rounded) gives it decimals; a text shows as it is. Where the words
/// depend on a number, `match` chooses between the two forms of English:
///
/// ```
/// use uwui::message;
/// use uwui::text::Argument;
///
/// # let (songs, name, gain) = (3_usize, "Évora".to_owned(), 0.5);
/// let save = message!("save", "Save");
/// let renamed = message!("renamed", "{name} is its name now", name = name);
/// let gain = message!("gain", "{gain} dB", gain = Argument::rounded(gain, 1));
/// let deleted = message!(
///     "songs-deleted",
///     match count { one => "One song deleted", other => "{count} songs deleted" },
///     count = songs
/// );
/// ```
///
/// A message is never put together from pieces, since another language orders them otherwise: what it is about is
/// one of its arguments.
///
/// What is wrong in one is refused as the program is compiled: an identity or an argument's name that no translation
/// could hold,
///
/// ```compile_fail
/// uwui::message!("save.the.song", "Save");
/// ```
///
/// ```compile_fail
/// uwui::message!("songs", "{_count} songs", _count = 3);
/// ```
///
/// a place that no argument fills, or an argument that no place shows.
///
/// ```compile_fail
/// uwui::message!("songs", "{count} songs");
/// ```
///
/// ```compile_fail
/// uwui::message!("songs", "Songs", count = 3);
/// ```
#[macro_export]
macro_rules! message {
    (
        $identity:literal,
        match $by:ident { one => $one:literal, other => $other:literal $(,)? }
        $(, $name:ident = $value:expr)* $(,)?
    ) => {
        $crate::text::Text::of_source(
            const {
                &$crate::text::Source::counted(
                    $identity,
                    ::core::stringify!($by),
                    [$one, $other],
                    &[$(::core::stringify!($name)),*],
                )
            },
            ::std::boxed::Box::new([$($crate::text::Argument::from($value)),*]),
        )
    };
    ($identity:literal, $source:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::text::Text::of_source(
            const {
                &$crate::text::Source::new(
                    $identity,
                    $source,
                    &[$(::core::stringify!($name)),*],
                )
            },
            ::std::boxed::Box::new([$($crate::text::Argument::from($value)),*]),
        )
    };
}

#[cfg(test)]
mod tests {
    use super::{Argument, Locale, Text, literal};

    fn french() -> Locale {
        Locale::new("fr-FR").expect("a tag")
    }

    fn songs(count: impl Into<Argument>) -> Text {
        message!(
            "songs",
            match count {
                one => "{count} song of {name}",
                other => "{count} songs of {name}",
            },
            name = "Évora",
            count = count.into(),
        )
    }

    #[test]
    fn a_message_shows_its_english_its_numbers_written_by_the_locale() {
        let gain = message!("gain", "{gain} dB", gain = -1.5);
        assert_eq!(gain.written(&Locale::default()), "-1.5 dB");
        assert_eq!(gain.written(&french()), "-1,5 dB");
        let share = message!("share", "{share}", share = 0.1_f32);
        assert_eq!(share.written(&Locale::default()), "0.1");
        let rounded = message!("gain", "{gain} dB", gain = Argument::rounded(2.0 / 3.0, 2));
        assert_eq!(rounded.written(&french()), "0,67 dB");
        // What is no number of the message's is left as it is.
        let version = message!("version", "Version 1.2 of {file}", file = "song.1.flac");
        assert_eq!(version.written(&french()), "Version 1.2 of song.1.flac");
    }

    #[test]
    fn a_number_chooses_the_form_as_english_does() {
        let written = |count: Argument| songs(count).written(&Locale::default()).into_owned();
        assert_eq!(written(1.into()), "1 song of Évora");
        assert_eq!(written((-1).into()), "-1 song of Évora");
        assert_eq!(written(0_u8.into()), "0 songs of Évora");
        assert_eq!(
            written(u64::MAX.into()),
            format!("{} songs of Évora", u64::MAX)
        );
        assert_eq!(written(1.0.into()), "1 song of Évora");
        assert_eq!(written(1.5.into()), "1.5 songs of Évora");
        assert_eq!(written(Argument::rounded(1.0, 1)), "1.0 songs of Évora");
        // As it is written, and not as it was.
        for tenths in -40..=40 {
            let value = f64::from(tenths) / 10.0;
            let shown = format!("{value:.0}");
            let songs = match shown.as_str() {
                "1" | "-1" => "song",
                _ => "songs",
            };
            assert_eq!(
                written(Argument::rounded(value, 0)),
                format!("{shown} {songs} of Évora"),
                "{value}"
            );
        }
        assert_eq!(
            written("1".into()),
            "1 songs of Évora",
            "a text is no number"
        );
    }

    #[test]
    fn a_literal_is_the_same_in_every_language() {
        for tag in ["en", "fr", "en-XA"] {
            let locale = Locale::new(tag).expect("a tag");
            assert_eq!(literal("Save 1.5").written(&locale), "Save 1.5");
        }
        assert_eq!(literal("Save").identity(), None);
        assert_eq!(songs(1).identity(), Some("songs"));
    }

    #[test]
    fn the_fake_language_changes_a_messages_words_and_none_of_its_arguments() {
        let fake = Locale::new("en-XA").expect("a tag");
        let file = message!("open", "Open {file}", file = "one.flac");
        let written = file.written(&fake);
        assert!(written.starts_with("[\u{2060}Ópéñ one.flac "), "{written}");
        assert!(written.ends_with(']'), "{written}");
    }

    #[test]
    fn two_texts_are_the_same_where_a_person_would_read_the_same() {
        assert_eq!(songs(2), songs(2));
        assert_ne!(songs(2), songs(3));
        assert_ne!(literal("Save"), message!("save", "Save"));
        assert!(Text::default().is_empty());
        assert!(!songs(0).is_empty());
    }
}
