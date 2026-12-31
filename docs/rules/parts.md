# What draws a widget, and who may replace it

Concerns: `crates/uwui/src/behaviour/part.rs`, `crates/uwui/src/behaviour/pieces.rs`, `crates/uwui/src/tree/cascade.rs`, `crates/uwui/src/tree/motion.rs`, `crates/uwui/src/tree/look.rs`, `crates/uwui-testing/tests/parts`

A [widget written on the contract](behaviour.md) is drawn by named *parts*, a slider's rail and its knob, which its [kind](kinds.md) lists. This page says what stays the widget's, and what a [look](themes.md) or a program may
change, from its own crate. How to write each is in the rustdoc of `Parts` and `Piece`.

## What stays the widget's

- **What it does.** Its behaviour, its state, its focus, its keys, what a screen reader says and the area that the pointer hits are the same under every look (owner). Refused: a look that owns the whole widget, as Slint's
  styles do, each of which writes the role and the behaviour again; and values and rules as all that a look may hold, which cannot change a shape.
- **Its parts are drawn alone:** they take no input and mean nothing. What does is a widget of its own, which it holds as a child, as a list to choose from its options, and which has its own parts.
- **The box of each part, a moving one's too:** only the widget knows where its knob is. What it gives is read as it is drawn, so that a value that moves runs no code of the program's.
- **Its own box, which neither a hover nor a press changes,** or one that shrank under the pointer would leave it and come back without end. A rule that would do so of a part is refused at its line; one for a look's own piece is not,
  since the widget is not measured with it. A state of the kind's own that a press sets is taken: uwui cannot know what it means.

## What a sheet says of a part

- **A rule names the part and the states in which it holds,** `select kind=mixer.fader part=knob { states held; }`: those of every element, and those that the kind lists. It replaces, field by field, what the widget draws there, and adds
  no box beside it. Checked by `a_sheet_replaces_a_part_and_never_adds_to_it`.
- **What a kind, a part or a state has not is refused at the rule's line,** as is a field that the part does not read. Checked by `what_a_sheet_writes_wrongly_of_a_part_is_refused_at_its_line`.
- **A widget that draws a part of a name that its kind lacks is stopped,** with its place: the sheets could never reach it.
- **A part that a rule names goes over its transition; another changes at once.** What the widget's own transition moves, each shows at the same frame: one over another would end twice as late.
  Checked by `a_part_follows_its_widget_on_its_way` and `a_part_moves_for_what_its_widget_paints_otherwise_whatever_moves_the_widget`.
- **A part drawn several times, as a scale's marks, is known by its order** among those of its name.

## What a look draws in its place

- **A look gives a kind its *pieces*, whole:** the parts of the kind, those left out not drawn, what lies in its slots, and boxes of the look's own under them or on them. Those that a look gives last for a kind take the
  place of those before, never merged: half of one drawing in half of another suits neither (owner). A kind for which it gives none is drawn as its crate does.
- **They are data, checked as the look's crate is compiled:** a piece that names what the kind has not, or a name taken twice, stops the build. So nothing falls back as the program runs. No code of the look's runs
  when a widget draws or changes state. Refused: a function of the look's that draws, which could read anything, and which neither a sheet nor the live inspector would reach.
- **What a widget draws in no part stays, under the pieces:** what it means to be replaced, it names.
- **A piece of the look's own is placed and sized by the look alone,** in the box of what holds it, and never moves its widget. It takes a background, a border, a shadow, an opacity, a size, margins and a transition; no backdrop, which
  only a layer has.
- **Pieces are mirrored with the widget** from right to left, and what lies around a part is cut and seen through as the part: so a widget cuts its text alone. Checked by
  `a_piece_is_cut_as_the_part_that_it_lies_around`.

## Slots

- **What the program puts in a widget enters by a *slot* that its kind lists,** a child whose key is the slot's name. The widget says where it lies by its own style, and draws around it what it wants; a look too. It is an element like any
  other: it may hold others, take input and have a meaning.
- **It is drawn over every piece, whatever the look names,** so that no look loses what the program shows.
- **A child of another key, in a kind that lists slots, is a [problem](errors.md):** nothing would place it.

## Who may count on it

- **The parts, the states and the slots of a kind are its crate's API,** under its versioning: a look written for one version names them. So each crate makes public the `KindSpec` of each widget that a look may draw, as
  `uwui_components::CHECK_BOX`.
- **uwui's own look is written the same way** as any other.

## What it costs

- **What parts cost in a list, a frame of the benchmark `ui.parts.list`:** a list scrolled by 7 pixels a frame, whose 46 rows that show hold a check box each, takes 2 % longer at most once a sheet styles its parts. Once a look adds
  three pieces to each besides, 138 boxes more to draw, the median frame takes 45 % longer, 6 µs, and that which shows another row 16 %, 9 µs (a machine of GitHub's, three runs in turns, 2026-12-31). All stay under half of
  [the budget](../quality-bar.md#budgets) of a list's frame there. A widget whose kind no look and no rule names a part of pays nothing for them.
- **What a look's pieces draw is made again with the widget alone,** and kept from one frame to the next as [what it draws itself](behaviour.md#which-call-is-made-again).

## Not built yet

- **The ring of the focus around the part named `focus`,** or else around the root, where no look can lose it (owner). Until then a widget or a look draws its own, by the state `FocusVisible`. A game's own way is still to design.
- **What uwui opens itself:** the tooltip, the palette of commands, the notifications, with [1.24](../plan/1.24-palette-notices-prompt.md). Until then they are containers that a look styles by their classes, and
  without a look they draw no box.
- **The kinds of the core have no parts:** each has some as it moves onto the contract. Until then a sheet changes their colours, sizes, corners and icons alone.
- **Pieces in files,** once the engine's mods ask for it, before the engine's Stage 8 ([screens](screens.md#later)).

## See also

- [Themes, tokens and looks](themes.md)
- [Kinds](kinds.md): their names, their states, and what each has of its own
- [Styles](styles.md): which source wins
- [Motion and effects](motion.md)
