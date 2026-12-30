# uwui made for the agents that write with it

Concerns: `crates/uwui`, `crates/uwui-testing`, `benches/agents`, `scripts/agent-bench.py`, `scripts/agent_runs.py`, `scripts/agent_sandbox.py`, `docs/ideal-code`

Agents write most programs on uwui. What uwui does so that they write them right, and how that is known.

- **A program is tested without a window,** whole, as a person uses it: `uwui_desktop::testing::open` starts the program itself, and `uwui-testing` finds an element by its role and its name, then clicks and
  types where a person would (owner). Refused: to call the program's own functions or read its state, since what a person cannot reach would pass. Time is simulated, so that a test says
  the same on every machine; it waits on the real clock for one thing, what a thread of the program does, by the text that is to show (`wait_to_show`), never by the wake, which may come first.
- **One command, `cargo test`, gives the errors, the tree and an image:** a test that fails tells the interface as text and where each window's picture is; `UWUI_TEST_REPORT=1` has those that pass tell them.
  Checked by `a_failure_gives_the_error_the_tree_and_a_picture`.
- **The errors have one form, with their fix,** in the tests, in the log and to agents, who ask for them with `interface/problems`: [errors](errors.md). The obvious way to silence an error is its fix.
- **[A bench of 20 tasks](../../benches/agents/README.md) judges all this,** by hidden tests that use the program as a person does, each tried first on the mistakes that it is there to see: a change that agents misread is seen before
  programs are written on it. It shows large differences alone: three runs of a task are few. The bench against the rivals stays at the launch. `scripts/agent-bench.py check` holds the tests; a milestone that breaks them mends them.
- **DeepSeek alone runs the bench from now on, without asking** (owner): `contacts`, `task_board`, `tag_field`, `sort_songs` and `full_order` after 1.10, 1.18 and 1.25, the 20 tasks at 1.32, three runs each. It costs a fiftieth of
  Claude Code's price, and it alone failed tasks; its runs met an error about as often as Claude Code's. Claude Code and Codex ran it once, as Stage 1 started; they do so again only where DeepSeek shows a clear fall, and with the owner's go, since they spend the owner's subscriptions. What is
  given up: a change that hinders one of those two alone is not seen.
- **The errors met and the tokens are read as much as the tasks passed:** nearly all are passed already, 58 of 60 by DeepSeek ([figures](../measurements.md#the-bench-of-agents-its-first-run-2026-12-30)), so that a harder API shows there first.

## Not built yet

It comes from the start of [Stage 1](stages.md), before Pluto is written, not at [the public launch](public.md) alone, once the API is frozen (owner).

- **What compiles and stays silent is closed before the contract settles:** refused by the compiler, else a `Problem`, with the file, the line and the fix, on which a test without a window fails. Where nothing is said, an agent believes that all is well.
  Those met before Stage 1 are closed, and [those that signals open](state.md); those that the contract itself opens are closed with it.
- **A short reference ships with the crate, for its exact version:** an index, examples that compile, and a page of traps for who comes from React, Flutter or Dioxus.
- **Refused:** the reference without the bench, a guess left unchecked; a language or a markup of its own for agents; a whole manual given at once; and a skill as the only carrier, which agents often do not open.

## See also

- [Widgets](widgets.md), and [errors](errors.md)
- [What an agent may do](agent-acts.md) in a program that runs
