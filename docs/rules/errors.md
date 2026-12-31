# Errors and open types

Concerns: `crates/uwui-*/src/error.rs`, `crates/uwui/src/problem.rs`, `crates/uwui`, `crates/uwui-types`, `crates/uwui-hosting`

How uwui's crates tell what went wrong, and how their public types stay open.

## Errors, assertions and the log

- **An error or a panic.** What depends on the environment fails with an error: no display, a file that cannot be read, a
  device that refuses. A broken invariant, which only a bug can bring, panics.
  ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md))
- **Each library crate defines its own error types,** enumerations, so that a caller can match on what went wrong. A
  dependency's error type never appears in a public one: it is kept as the error's `source()`, as a
  `Box<dyn std::error::Error + Send + Sync>`, so that the cause is still printed and the dependency can be replaced. A `DocumentError` has none: it says all that
  `uwui-kdl` told.
  ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md))
- **Errors are derived with `thiserror`,** which shows in no public type. Written by hand: those of a crate that depends on no library of others',
  `uwui-hosting`, `uwui-kdl`, `uwui-types`, `uwui-work`, `uwui-x11` and `uwui-xml`, and `DocumentErrors`, whose message walks a list.
- **An error that whoever writes a program can mend has one form, everywhere:** `file:line:column: what is wrong`, then `  fix: ` and what to write instead, in the log, a test's failure and the
  answer to an agent (owner). The fix is a field that has no default, `Fault`'s in `uwui-kdl`, so that no error of a document comes without one. It is followed as it stands: `tests/error_texts.rs` holds the
  whole text of the likeliest ones.
- **What a program runs on with, and no call told it, is a `Problem`** that the interface keeps, `Ui::problems`: a token that no list declares, a text whose style names no font that is there, a shortcut that runs nothing, [a property that its element lacks, two kinds of one name](kinds.md), [two children of one key](lists.md),
  [a signal read where nothing follows it](state.md), and, in a debug build alone, [a hover that never comes, a class that nothing names](styles.md). Tests tell too of [a widget that ignores each new description](behaviour.md).
  Each is logged once, and stands until what it comes from changes: the look, the fonts, the actions or the shortcuts; one of the code stands as long as the program runs. 64 at most stand. An agent is told none of what is found in [the person's roots](agent-rights.md). A test without a window fails on one, with no way to silence it but its fix (owner). What a call refuses is that call's
  own error alone, since a program may handle it.
- **A document of a later version is told one way,** by `DocumentError::later`, whatever the document, so that a program that writes
  its file never writes over it.
- **`assert!` checks what is cheap enough to keep in a release build; `debug_assert!`, what lies on a hot path.**
  ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md))
- **uwui logs through the crate `tracing`,** by the same levels and with the same fields as
  [the engine](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/errors.md). None of its crates installs what receives the log: that is the application's choice.
  ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md),
  [ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))

## Open enumerations and structures

- **Every public enumeration is `#[non_exhaustive]`,** errors included: after uwui's 1.0, a case added to a closed one would
  break every program that matches it. Each crate turns on `#![warn(clippy::exhaustive_enums)]`, which `scripts/check.sh`
  makes an error. ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md))
- **One whose cases cannot grow stays closed,** as a button pressed or released, with
  `#[allow(clippy::exhaustive_enums, reason = "…")]`, whose reason says why.
  ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md))
- **Whoever matches an open one says what an unknown case does,** beside the known ones: nothing drawn, a plain container
  read, a refusal that says so. This holds for programs, for uwui's own crates and for the engine. No compiler tells them of
  a new case: who adds one follows it through uwui's crates by hand and by their tests.
  ([ADR-0282](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0282-errors-logging-assertions-uwuis-public-enumerations-open-to-new-cases.md))
- **So is every public structure of the core whose fields are all public,** in `uwui` and `uwui-types`: a field added breaks no program.
  One builds it by a constructor or by `Default`, then by methods named as the fields where it is written often, as an
  `Element`'s, and by the fields themselves, which stay public. What uwui alone makes, a glyph, has no constructor. clippy's `exhaustive_structs` holds the
  attribute; the review, the constructor.
- **One whose fields cannot grow stays closed,** a rectangle or the number that names a target, with
  `#[allow(clippy::exhaustive_structs, reason = "…")]`.

## See also

- [Panics and crash reports](crashes.md): what ends an application's run
- [Signals](state.md): a signal whose scope is gone
- [uwui made for the agents that write with it](for-agents.md)
