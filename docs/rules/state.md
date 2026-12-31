# Signals

Concerns: `crates/uwui/src/signals.rs`, `crates/uwui/src/signals`, `crates/uwui/src/tree/live.rs`, `crates/uwui/src/tree/live`, `crates/uwui/src/tree/children.rs`

How an application's state changes its interface. The code is `uwui::signals`.

## What they do

- **State changes the interface through signals.** A *signal* is a value that knows what reads it. A program's view, `Ui::view`, runs once. A closure given where a value would be, a text, a class, a number,
  changes that part of its element alone when a signal that it read changes. Where the elements themselves depend on a signal, the program adds [a child made again](tree.md), `Children::live`. Checked by
  `one_label_changed_draws_one_element_and_the_view_runs_once`.
- **Each runs once for all that changed,** what is around before what is inside, so that nothing runs for a part about to go; effects come last, once the elements are there; what an effect made or viewed waits for that effect, where both are to run, and so does what another, a button or an effect, viewed since in the same place. What is around is looked up at each turn, never a depth kept, which a panel built again makes false; where it went, the turn waits for what may take its place, an effect included, then comes if nothing did. Checked by
  `in_a_tree_of_any_shape_nothing_runs_before_what_is_around_it_and_all_is_up_to_date`. It runs before the next frame, `Ui::settle`, and asks for one only
  where what it gives is another value. `set` tells nothing for an equal value; `update` always tells.
- **Each signal, memo, effect and closure belongs to a *scope*,** what made it: the view, a child made again, an element. `Children::once` makes one time what lasts as long as its element, `Ui::in_scope` what lasts as long as the interface. Nothing is
  to be cleaned by hand. A scope that goes stops its closures at once; its values can still be read by the handlers of what went with it, until all is still. What a handler makes lasts as long as its element:
  an effect made at each press piles up.
- **An *effect* is a closure that runs again as its signals change,** for what is outside the elements. What it made goes when it runs again. A *memo* is a value worked out when it is asked for; an equal one stops the change there.
- **A handler takes an element's actions,** `Element::on_press`, `Element::on_action`, in place of the program's queue, which keeps the others, a shortcut's action, Escape and an Enter that presses nothing among them, whatever holds the focus; each that takes one runs. It reads the values of the moment and follows none. It acts as who did the action, and [the cause goes on](causes.md) with all that it writes,
  since a program would forget to say so. A field that goes still gives its handler what was typed, its window closed or the run ending too. A handler that does, without an end, an action that it takes itself panics, with its line
  and its fix: it writes the signal that the element follows.
- **The tree holds the graph of its signals.** Another interface's signal read by a closure panics: each would wait for the other's frames.
- **A signal whose scope is gone:** `get` panics, and names where the signal was made and where it was read. `try_get` gives none. A late write is dropped, with a message. Its going is a change for what stays and read it, which runs again: a stale value would
  hide the fault.
- **A list is fed by its changes,** `SignalList`: an entry added, moved, taken out or changed costs that entry and a part of the order, not the list. What reads one entry follows it alone.
- **What compiles and would stay silent is a [`Problem`](errors.md),** with its line and its fix: a signal read by a view, which does not run again; the same builder of a live child given again, that would build
  something else than the first, which stays (one written elsewhere in the code takes its place); a press awaited from what gives none; the rows of a list, or the tab chosen, asked by a view. The second is found in a debug build alone, which runs each later builder once more beside what is there, then the first where they differ: their writes to signals and
  their effects do nothing then. A value that it captured for a handler alone is not seen. Refused: to tell of a closure that follows no signal, since a component is often given a constant.
- **Refused: a view that says it changed, messages, and a view built again by its keys,** each tried on the screens of reference (Ryzen 7 5800X, November 2026). Opium's songs scrolled from end to end took signals 3.6 s of
  processor, the others 5.0 to 5.6; one line out of sight that changes, 4 µs against 29 to 45, since the others run more of the program again. Each model has silent mistakes of its own; those of signals are the problems above. Signals pay as a screen opens, 12,100
  allocations against some 1,200 for Slatty's library, and in memory, 38 MB against 12 for a document of 100,000 lines, a signal each.
- **They cost little at rest and by change:** a signal of 8 bytes holds 149, a memo 401, an effect 376, and nothing once its screen is closed. One label changed among 162 elements runs one closure and draws one element, in 34 µs on a busy
  Ryzen 7 7800X3D (2026-12-30). Of these, 13 to 21 bytes and, on 2026-12-31, 2.5 % of a frame that changes 1,000 labels tell who caused each change; 5 % was allowed. CI counts it, by the benchmark [`ui.signals`](../../benches/README.md).
- **uwui builds its own signals,** one of [the parts that it writes](independence.md).

## Not built yet

All of it comes with uwui's [Stage 1](stages.md).

- **One that a widget reads by its own `get`,** within a call of the tree's, is written down too: its change makes that call again, and no other.
- **A widget's state is lent through a handle that notices the first write:** nobody declares a change, since a declaration forgotten leaves an old image without a word.
- **What a view keeps has a name that its author gives,** found by what is shown, as a thread's, not by a place in the tree. Two words tell two things: kept for a [reload](reload.md), and kept
  on disk with the window's state, at Stage 4. The same view shown twice names each.

## See also

- [Live values, tasks and other threads](tasks.md)
- [The tree of elements](tree.md): what runs a builder
- [Code and files reloaded in development](reload.md): what a reload keeps of signals
