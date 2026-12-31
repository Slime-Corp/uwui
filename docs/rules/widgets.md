# Widgets, uwui's and a program's

Concerns: `crates/uwui/src/tree.rs`, `crates/uwui/src/tree`

What a *widget*, a piece of an interface that shows something or takes input, keeps and tells the program; and what a program does for one
that uwui lacks.

## What a widget is

- **A widget is an element of a closed set of kinds** (`Kind`), whose layout, drawing, input and meaning are uwui's private code. A
  program puts kinds together, and adds none until [a public path](#not-built-yet) opens. For what no kind does, it draws an image of its
  own in a surface.
- **Its actions come from its kind,** and from being draggable: the program declares none for [screen readers](accessibility.md) and
  [agents](agent-interface.md). It may give a name, and a role except to a field for [a secret](fields.md).

## What it keeps, and tells

- **What the person changed stays until the program changes its mind.** A program gives a value at each build; it replaces the widget's
  only where it differs from the one that the program gave before. Checked by
  `a_check_box_keeps_what_the_user_toggled_until_the_program_changes_it`, `a_slider_keeps_its_value_until_the_program_changes_it` and
  `the_programs_choice_replaces_the_users_only_when_it_changes`. A field of text has [rules of its own](fields.md).
- **The handle between two panels is the exception:** `Kind::Splitter` keeps no share. The program, which lays out both sides, reads it
  and gives it back at its next build.
- **A value is told twice:** `ActionKind::Changed` while it moves, `ActionKind::Committed` once settled. A program shows the first and
  records the second: a drag is then one step of its undo.
- **What concerns the interface alone tells the program nothing:** a section or a floating panel folded, a tab chosen, the share of a
  `Kind::Split`, a scroll. The widget keeps it, and the program may set it (`Ui::set_open`, `Ui::choose_tab`, `Ui::set_share`). Checked by
  `a_section_folds_what_it_holds_and_opens_by_its_header`, `a_tab_chosen_by_the_pointer_or_the_keys_shows_its_panel` and
  `a_split_shares_its_length_and_its_handle_is_dragged_and_moved_by_the_keys`.
- **A bar of tabs and the chosen panel are siblings,** which the program builds; choosing a tab runs again the builder that made the bar.
  Refused: a container of pages, whose unchosen tabs a screen reader would not see, and tabs that hold their panels.
- **A section's header takes a box that the program fills** (`Element::section_header`), whose presses do not fold it. Refused: a fixed
  list of parts, to lengthen at each need. Checked by `a_sections_header_holds_its_box_at_its_end_whose_presses_do_not_fold_it`.
- **A field of numbers reads an expression,** by a small reader of uwui's (`evaluate`), and its number is always in the base unit of its
  family (`Units`), whatever the person typed. Refused: a crate of expressions, far more than a field needs. Checked by
  `a_field_of_numbers_reads_an_expression_and_shows_its_result_once_committed` and
  `a_field_of_lengths_shows_meters_and_converts_what_is_typed`.

## What uwui builds for every program

- **The palette of commands, the sheet of shortcuts, the notifications, the tooltips and the colour picker are uwui's,** so that no
  program writes them, nor their accessibility, again. The first two read [the declared actions](actions.md). Checked by
  `crates/uwui/tests/palette.rs` and `crates/uwui/tests/color.rs`. Refused: a crate to rank the palette's lines.
- **The program gives the text of a tooltip** (`Element::tooltip`, `Element::help`), even where it takes it from its types' documentation:
  uwui reads no type of the program's.

## Trees and drags

- **A tree is a list whose rows the program flattens,** each with its level and whether it opens (`Role::Tree`, `Role::TreeItem`,
  `Element::level`, `Element::expandable`), so that only the rows [in sight](lists.md) are built. Checked by
  `a_tree_s_items_mean_their_levels_and_whether_they_open`.
- **Any element is dragged onto any other** that says so (`Element::draggable`, `Element::drop_target`). uwui tells where over the target
  the pointer is (`Ui::dragging`); whether that means before, after or into is the program's to say, and to show. An agent drops by
  `Ui::drop`. Checked by `a_draggable_element_drops_on_a_target_and_agents_drop_it_too`.
- **What a drag does, keys do too.** A screen reader has no drag: the program gives an action for each effect. No test holds it.

## What a program draws itself

- **A surface shows an image that the program draws, and gives it the pointer** (`Element::surface`). A button pressed over it holds the
  pointer until it is let go; the plain keys then reach the program. Checked by `crates/uwui/tests/surface.rs`.
- **A surface reads as an image that takes no action.** So a program offers otherwise, by elements or by [declared actions](actions.md),
  what is done in it.

## Not built yet

uwui's [Stage 1](stages.md) opens one public path, tried on a prototype. Until then every rule above holds. The calls, and what the
prototype did not try, are in
[ADR-0401](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0401-uwuis-widgets-composed-or-one-public-trait-its-own-kinds-on-it-ui-build-closed-at-its-first-stage.md);
what the other frameworks do, read on 2026-12-26, is [in Git](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/survey-writing-an-application.md#11-what-an-element-is-a-programs-widget-an-items-identity-what-is-drawn-again).

- **What a widget of uwui's can do, a program's can** (owner). A faster path inside uwui must be measured, and give uwui's widgets nothing
  that a program's lack. On the prototype, a check box and a list to choose from written outside took 1.6 to 1.8 µs more each time that they changed, 0.2 to 0.3 where they did not, on a Ryzen 7 7800X3D.
- **Most widgets are composed:** a function puts elements together. An element may then declare its role, name, value and actions, the
  keys that it claims, and a layer that it opens. `Children::once` makes a signal or a task one time for each place that shows the widget.
- **One that measures, draws or takes input is a *behaviour*,** the public trait `Behaviour`. The program gives its *description* at each
  build, the tree keeps its *state*. A call reaches the world through its context alone, never another element. Refused: one large trait
  for every widget, composition alone, and a trait for programs while uwui's kinds stay as they are.
- **The contract is placed beside `Kind`, and the kinds move one at a time** (owner). A kind that moves leaves the old way in the same
  milestone, but where another part of the core is still made of it, as the palette is of a field: its old form then stays for that part alone (owner), closed to
  programs, until its last user leaves, at 1.24 at the latest. CI holds the list of these forms, which only shortens. Refused: what is made of others moved first, on the old kinds,
  then written again, some two milestones more. `Kind` ends with a box, a text, an image and a behaviour. Refused: a new core beside the old one; and `Ui` cut first, since layers, seats and the field would be cut twice.
- **The core stays small** (owner): every other kind, the text field included, and what uwui builds for every program leave for a crate of
  components, free to change after the 1.0. Stage 1 does not end while the core names one component.
- **The colour picker, and the units and expressions of the field of numbers, leave uwui for a time** (owner), at [1.15](../plan/1.15-field-moves.md):
  Pluto needs none. They come back on the contract before the engine's editor, from Git. Refused: to move them before Pluto.
- **A surface declares its actions,** as it declares its role and name. A choice gives its option's key, not its place.

## See also

- [Styles](styles.md) and [parts](parts.md): what a style sheet reaches in a widget
- [Layers](layers.md)
- [What uwui offers](offer.md): heavy components
