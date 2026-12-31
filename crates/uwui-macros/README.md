# uwui-macros

uwui's derive macros. `Declare` makes the typed *declarations* of uwui's styles: for a struct of a
style, an enum with one variant per field, an array's by element, which is what a rule of a style
sheet, or an element's own style, sets of it
([ADR-0229](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0229-styles-typed-as-declarations.md),
[ADR-0231](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0231-an-elements-own-style-written-in-code.md)), and the code that reads
them from a style sheet's nodes of KDL. The cascade applies a rule's declarations in order to a
`Style`; no reflection runs when an element is styled or a sheet read. It numbers a style's leaves,
for the cascade's mask order, and says which lay out, which a hover or a press written in code may
not set. It lists a style's colors, which transitions move, and their paths, which uwui's tests
read. `Identifiers` lists an enum's variants by their names and reads one from its name. `Properties`, the
one that programs and crates of widgets use, makes a struct of theirs the properties that a kind has of its
own ([the rules](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/behaviour.md#what-a-sheet-reaches)).

## Role

- `#[derive(Declare)]` on a struct of named fields; `#[declare(nested)]` on a field whose type is
  a struct that derives it too; `#[declare(lays_out)]` on a field, nested or not, that lays out
  what it styles; `#[declare(color)]` on a field, not nested, that holds a color, which a field
  whose type names `Color` may not lack. The rustdoc of `derive_declare` lists what it
  generates and what it refuses.
- `#[declare(length)]`, `#[declare(duration)]` or `#[declare(number)]` on a field whose type names
  `f32`, which it may not lack: what its numbers measure, as a style sheet writes them.
- `#[derive(Identifiers)]` on an enum of unit variants, which a style sheet names by an
  identifier, `direction=Column`.
- `#[derive(Properties)]` on a struct of named fields, numbers, colors and times, each with
  `#[property(…)]`. `uwui::behaviour::Properties` re-exports it, and its rustdoc says how it is written. Its
  code names `::uwui` alone, by what the crate shows or hides from its documentation.
- The code of `Declare` and `Identifiers` names `crate::style::Same`, `crate::style::Colors`, `crate::theme::sheet`,
  `uwui_kdl` and `crate::color::Color`: it serves uwui's own styles alone, and its items are
  `pub(crate)`. It reads style sheets in KDL
  ([ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md)).

## Dependencies

`proc-macro2`, `quote` and `syn`, which `slime-reflect-derive` already takes
([`docs/dependencies.md`](https://github.com/Slime-Corp/uwui/blob/main/docs/dependencies.md)).

## What it must not do

- Depend on any crate of the engine.
- Read a document's text itself: `uwui-kdl` reads it, and the generated code reads its nodes.
