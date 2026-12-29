# uwui made for the agents that write with it

Concerns: `crates/uwui`, `docs/ideal-code`

Agents write most programs on uwui. What uwui does so that they write them right, and how that is known.

## Not built yet

It comes from the start of [Stage 1](stages.md), before Pluto is written, not at [the public launch](public.md) alone, once the API is frozen (owner).

- **What compiles and stays silent is closed before the contract settles:** refused by the compiler, else told with the file, the line and the fix, and a test without a window fails on it. Where nothing is said, an agent believes that all is well.
  The obvious way to silence an error is its fix.
- **A program is tested without a window:** act by role and name, read the tree as text, assert. One command gives the errors, the tree and an image.
- **The errors have one form,** in the tests and to agents. Tests hold the text of the likeliest ones.
- **A short reference ships with the crate, for its exact version:** an index, examples that compile, and a page of traps for who comes from React, Flutter or Dioxus.
- **A bench of 20 tasks judges it:** Claude Code, Codex and a cheaper model, three runs each, by hidden tests tried on wrong answers. It is run as Stage 1 starts, then after a large change of the API or of the reference. It shows large
  differences alone. The bench against the rivals stays at the launch.
- **Refused:** all this without the bench, a guess left unchecked; a language or a markup of its own for agents; a whole manual given at once; and a skill as the only carrier, which agents often do not open.

## See also

- [Widgets](widgets.md), and [errors](errors.md)
- [What an agent may do](agent-acts.md) in a program that runs
