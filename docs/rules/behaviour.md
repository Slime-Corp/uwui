# A widget written on the contract

Concerns: `crates/uwui/src/behaviour.rs`, `crates/uwui/src/behaviour`, `crates/uwui/src/tree/behaviour.rs`, `crates/uwui/src/tree/behaviour`, `crates/uwui-components`

What a [widget](widgets.md) that measures, draws or takes input for one element promises, and what it is promised, whoever writes it. The code is `uwui::behaviour`, whose documentation holds
each call; `uwui-components` holds uwui's own, the check box alone until its [Stage 1](stages.md) moves the others.

## What it is made of

- **A behaviour is one public trait, `Behaviour`,** beside the core's closed kinds. The program gives its *description*, a value compared by `==`, at each build or by closures that follow
  [signals](state.md); the tree keeps its *state*, from `mount` to `unmount`.
- **Each call reaches the world through its context alone:** no other element, nothing of the GPU. What it asks, to tell the program a value or to be checked, is done once the call has ended, in
  order. A call that measures, draws or says what it means has no way to ask nor to write its state.
- **The state is lent through a handle that notices the first write.** Refused: a change that the widget declares; one forgotten leaves an old image without a word.
- **Whether it is checked is its element's, not its state's,** read by `World::checked` and written by a context's `set_checked`: the program writes it too (`Ui::set_state`), as it refuses a turn, and a
  copy would then show another than the widget means.
- **A crate's components use nothing that a program's lack.** `scripts/check.sh` has `uwui-components` depend on `uwui` alone.

## Which call is made again

- **The tree writes down what each call read:** the parts of the style, the scale, the direction, each state of the element that `World` gives, its box, and the signals read by their own `get`. Once one of these
  changed, or the description, or the state, the calls that read it are made again, and no other. Checked by `a_call_is_made_again_once_what_it_read_changed_and_no_other_is`, on every call and
  every thing read. Fonts registered since make every call again.
- **A measure is kept for each room it was asked in,** six at most; one that gives the same size as before lays nothing out.
- **What it draws is kept from its box's corner:** a widget that only moves, in a scroll, is not drawn again.
- **What tells of no change is forbidden to these calls:** a clock, a cell, a static. `Ui::check_behaviours`, on in every test through `uwui-testing`, makes each call kept again after each frame,
  and panics, with the widget's path and the fix, where it gives something else. Off elsewhere: it costs every call at every frame.
- **The calls that make the state and take a description read nothing of the world:** the style that they would find is not the one that the next frame gives, and neither runs again. The contexts of
  `mount` and `given` lack it; a signal read there is a [`Problem`](errors.md).

## Input, and who acts

- **What reaches a behaviour passed the core's checks first:** disabled, [guarded](agent-acts.md), behind a modal root. An act says who does it, and what the widget tells the program
  [goes on because of them](causes.md).
- **A press ends once,** by `Released` or by `PressLost`, whatever took the pointer: a drag, a touch given up, the element disabled or hidden, a modal root opened over it, its root moved to another window, a second
  press; or by `unmount` alone, where the element goes. One lost lets go of the pointer: enabled again under it, the element is not pressed by the release, nor dragged. Checked on random uses by
  `widgets_used_at_random_keep_their_word`.
- **What is taken from a widget comes of who took it,** found at the moment that the widget is told: the agent that changed something since the last frame in its root, or, where a
  guard ends the press, in its window, else the program, which may have answered the person; and where the widget still takes input, who acts then. Refused: a cause given
  by each place that tells it: some forgot. Checked by `a_press_taken_from_a_widget_is_told_once_because_of_who_took_it` and `a_focus_taken_from_a_widget_is_told_because_of_who_took_it`.
- **What a widget tells as something is taken from it is the act of who wrote what it held** since it last told a value committed, whoever takes it: an agent if one did, else the person, else the program. What the program does of it
  comes of who took it too. So its state holds what it has not told, and a call that tells a value committed begins no other. Refused: the taker's act, which a guard drops; the person's always, which named them for an agent's draft. Checked by
  `what_a_widget_tells_as_an_agent_takes_it_is_the_persons_and_its_answer_the_agents` and, on random uses, `what_a_widget_tells_at_the_end_is_of_who_wrote_it`.
- **A press that a guard ends commits nothing,** since the person began it for what stood there before; the widget still tells that its value changed back, or the program would keep another. Checked by `a_press_that_a_guard_ends_commits_nothing_and_comes_of_the_agent_that_uncovered_it`.
- **What a widget does by itself as a signal changes comes of who wrote it,** or of the agent that had the widget made; never of whom a frame measured it for. Checked by
  `what_a_widget_does_of_its_box_frames_later_comes_of_who_changed_it`.
- **A press that a behaviour refuses is the program's,** as a button's. One that it keeps, while the element has an `on_press` that never runs, is told at the first press.

## What a sheet reaches

- **A kind names each part of the style that it reads** (`KindSpec::reads`), with the role that a colour takes where nothing sets it. A rule that names the kind and sets anything else is refused at its
  line.
- **A program declares a crate's kinds before it gives its sheets,** `Ui::declare_kinds`, or with its host's look, `Look::kinds`; else a sheet that names one is refused. Refused: a registry that fills itself as the program
  is linked, which the web lacks and which hides what a program holds.

## What it costs

- **A widget on the contract costs 1.2 µs more than a kind of the core at each frame that changes it, 0.12 µs more where it is given again the same:** 2.8 and 1.6 µs a check box, each laid out by nobody and
  drawn again, 0.52 and 0.40 the same (Ryzen 7 7800X3D, 2026-12-31). [The budget](../quality-bar.md#budgets) is what the prototype took. Half of what is left is the measures made again, since the tree does not know that a
  check box's size ignores whether it is checked. Refused: the widget says so itself, as it would declare a change.

## Not built yet

- **What each milestone of [Stage 1](stages.md) adds to the contract:** names with the crate's prefix and properties of its own, at [1.9](../plan/1.09-kinds-of-any-crate.md); a panic held, at
  [1.10](../plan/1.10-kit-of-tests.md); parts, at [1.11](../plan/1.11-parts-and-looks.md); the wheel, the pointer's shape, its device and its button, at [1.14](../plan/1.14-pointers.md); typing, a wake at a given
  time and the clipboard, at [1.15](../plan/1.15-field-moves.md); rows and the view of what scrolls, at [1.17](../plan/1.17-one-list.md); a layer, at [1.19](../plan/1.19-layers.md); acts of its own, named, and whether it is selected or open, at
  [1.21](../plan/1.21-simple-controls.md). Until then a widget that needs one stays a kind of the core.

## See also

- [Widgets](widgets.md): what every widget keeps, and tells
- [The tree of elements](tree.md): what a frame does again
- [Styles](styles.md): which source wins
