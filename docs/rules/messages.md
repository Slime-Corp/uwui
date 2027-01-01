# Messages and the locale

Concerns: `crates/uwui/src/text/message.rs`, `crates/uwui/src/text/locale.rs`, `crates/uwui/src/text/fake.rs`, `crates/uwui-testing/src/kit/texts.rs`

What a text for a person is, so that a program can be translated, and the language and the region that it is written by.

- **A text that a widget shows or means is a message or a literal** (owner), never a bare string: `Text`, which `message!` and `literal` make. A
  message has an identity, by which a translation finds it, and arguments, which a plural or a name needs; a literal is marked as one, for what
  nobody translates: a file's name, what a person typed. Found again one by one once translations come, the texts would cost far more. A widget's contexts
  take no other, so that the compiler refuses a string in `uwui-components`; the core's old kinds keep theirs until
  [they move](widgets.md), and `uwui-testing`'s `Kit::check_texts` finds one that a widget is composed of.
- **A message shows the English in its code until there are translations,** with the two plural forms of English. An identity, and what its
  places take, is checked as the program is compiled, their names in the form that Fluent reads.
- **An application has a locale** (owner), `Ui::set_locale`, by which its texts are written and its numbers read: every call of a widget is made
  again once it changes, and a field of numbers respells its own. Decimals follow a point or a comma as Unicode's repository of locales says; digits
  are not put in groups.
- **Where decimals follow a comma, a point reads too,** from a keypad, an agent or a screen reader; a number typed so shows with its comma once
  committed, so that who meant a thousand by `1.000` sees `1`. A semicolon then stands between a function's arguments, as in a spreadsheet.
  A program reads a number as a number, never in the text that shows it: `Meaning::number`. An agent still [reads the text alone](../debt.md).
- **A fake language runs in CI** (owner): in `en-XA`, each message shows with accents, between brackets and longer, by as much as a
  translation may be. `crates/uwui-testing/tests/texts.rs` shows each of uwui's widgets in it and fails where a text stays as it was, is
  cut, or goes past its box, those that hold it or the window; a kind without its case fails too.

## Not built yet

- **Fluent, a system of translation, comes before uwui's 1.0 (owner),** with its catalogues and the tools that extract messages: every language's
  plurals, the formats of dates and numbers, the language changed live. Its crates are put to the owner then, as a dependency.
- **Each of the core's old kinds takes a text as [it moves](widgets.md):** until then it shows the string that it is given, whatever the locale, and
  the core's own words, such as the names in the picker of colors, stay English.
- **The host gives the person's own locale,** read from the system. Until then a program gives it, and uwui starts in English.
