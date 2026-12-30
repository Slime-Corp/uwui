# uwui made for the agents that write with it

Concerns: `crates/uwui`, `crates/uwui-testing`, `docs/ideal-code`

Agents write most programs on uwui. What uwui does so that they write them right, and how that is known.

- **A program is tested without a window,** whole, as a person uses it: `uwui_desktop::testing::open` starts the program itself, and `uwui-testing` finds an element by its role and its name, then clicks and
  types where a person would (owner). Refused: to call the program's own functions or read its state, since what a person cannot reach would pass. Time is simulated, so that a test says
  the same on every machine; it waits on the real clock for one thing, what a thread of the program does, by the text that is to show (`wait_to_show`), never by the wake, which may come first.
- **One command, `cargo test`, gives the errors, the tree and an image:** a test that fails tells the interface as text and where each window's picture is; `UWUI_TEST_REPORT=1` has those that pass tell them.
  Checked by `a_failure_gives_the_error_the_tree_and_a_picture`.
- **The errors have one form, with their fix,** in the tests, in the log and to agents, who ask for them with `interface/problems`: [errors](errors.md). The obvious way to silence an error is its fix.

## Not built yet

It comes from the start of [Stage 1](stages.md), before Pluto is written, not at [the public launch](public.md) alone, once the API is frozen (owner).

- **What compiles and stays silent is closed before the contract settles:** refused by the compiler, else a `Problem`, with the file, the line and the fix, on which a test without a window fails. Where nothing is said, an agent believes that all is well.
  Five are closed; those that the contract itself opens are closed with it.
- **A short reference ships with the crate, for its exact version:** an index, examples that compile, and a page of traps for who comes from React, Flutter or Dioxus.
- **A bench of 20 tasks judges it:** Claude Code, Codex and a cheaper model, three runs each, by hidden tests tried on wrong answers. It is run as Stage 1 starts, then after a large change of the API or of the reference. It shows large
  differences alone. The bench against the rivals stays at the launch.
- **Refused:** all this without the bench, a guess left unchecked; a language or a markup of its own for agents; a whole manual given at once; and a skill as the only carrier, which agents often do not open.

## See also

- [Widgets](widgets.md), and [errors](errors.md)
- [What an agent may do](agent-acts.md) in a program that runs
