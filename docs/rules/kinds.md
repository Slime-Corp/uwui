# The kinds that sheets name, and what each has of its own

Concerns: `crates/uwui/src/behaviour.rs`, `crates/uwui/src/behaviour/properties.rs`, `crates/uwui/src/style/properties.rs`, `crates/uwui/src/tree/bases.rs`, `crates/uwui/src/tree/tell.rs`,
`crates/uwui-macros/src/properties.rs`

How a [style sheet](styles.md) reaches [a widget](behaviour.md) of any crate as it reaches uwui's own. A *kind* is what a rule selects, `select kind=mixer.knob`; its crate writes it once, a `KindSpec`.

## Its name

- **It carries its crate's prefix,** `mixer.knob`, or its `static` does not compile: the core's names have none, so that no crate takes one. A widget that leaves the core keeps its name, `CheckBox`, so that the sheets
  written before still reach it; a program that takes that name cannot declare uwui's.
- **A program declares a crate's kinds before it gives its sheets,** `Ui::declare_kinds`, or with its host's look, `Look::kinds`. Refused: a registry that fills itself as the program is linked, which the web lacks and
  which hides what a program holds.
- **Two of one name are an error at the start,** which gives both places: a sheet could not tell which it selects. Checked by `two_kinds_of_one_name_are_refused_at_the_start`.
- **A sheet that names a kind that is not declared is refused at its line,** even once an element of it shows: the same sheet would else read or not by the moment. An element that shows under the name of another kind is a
  [problem](errors.md).

## What a rule sets of it

- **A kind names each part of the style that it reads** (`KindSpec::reads`), with the role that a colour takes where nothing sets it. A rule that names the kind and sets anything else is refused at its
  line.
- **What it has of its own is a struct of its crate's,** `#[derive(Properties)]`: lengths, numbers, colours and times, each with its value at rest or a token. A sheet sets them under `own`, `own sweep=200`; code, by
  `s.own(KnobLook::SWEEP, 200.0)`; the widget reads them whole, `World::own`.
- **They follow [the order of every field](styles.md#which-source-wins).** Checked on random rules and code by `random_rules_and_code_set_the_properties_as_the_mask_order_says`.
- **Their colours move in a transition; the numbers and the times change at once.** A size that moved would lay the interface out at each frame.
- **One that the widget is measured with is marked `lays_out`,** and a hover or a press written in code that sets it does not compile, as for [a style's fields](styles.md#an-elements-own-style-in-code). uwui cannot
  see which field a measure used, so that a widget measured with one that is not marked fails its tests, by `Ui::check_behaviours`, once a sheet or code sets it; what code writes for a hover or a press, without one. Checked by
  `a_widget_measured_with_a_property_that_is_not_marked_fails_its_test`.
- **One set in code on an element that lacks it is a [problem](errors.md),** and so is a token that a kind names and no list declares: the first sets nothing, the second takes its fallback whatever the themes give, and no call tells it.

## What else it lists

- **Its states beside the core's,** `KindSpec::states`, as `held` or `open`: the widget says when each holds (`set_state`, of the contexts that write), as it does whether it is checked, and a rule selects by them as by `Hovered`. A rule that names
  one that the kind lacks is refused at its line, and a widget that sets one is stopped. Checked by `a_rule_selects_by_the_states_that_a_widget_says`.
- **Its [parts](parts.md) and its slots,** what a sheet and a look reach of its drawing.
- **A list on the kind, not a call at the start:** a sheet is read, and refused, before any widget shows.

## See also

- [A widget written on the contract](behaviour.md)
- [Themes, tokens and looks](themes.md): the values that rules and code name
- [Screens in Rust; in files for games](screens.md)
