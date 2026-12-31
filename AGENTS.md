# AGENTS.md

For AI agents, and binding for everyone who contributes. How to set up, run and check in detail: [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Project

uwui, a UI framework in Rust, drawn by the GPU, for its owner's applications on Linux, Windows, Android phones and the web, and for SlimeEngine's editor and games. Not usable yet:
[`README.md`](README.md) says what works today. It is public, under MIT OR Apache-2.0, and its owner alone decides direction, architecture and look; AI agents do most of the work. You remember no
past session: the repository tells what you need.

## What to read

- [`docs/PLAN.md`](docs/PLAN.md): what to do now. Then the milestone's own file, in `docs/plan/`.
- [`docs/rules/`](docs/rules/README.md): the rules in force, a page for each topic. `scripts/rules.py <path>` names the pages that concern a file: read them before you change it. Some are not
  checked yet, and say so: there, the ADRs that they cite rule.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): the crates and the main flows, in one page. Before a crate, its `README.md`.
- [`docs/debt.md`](docs/debt.md): what is missing or wrong, and why. Search it before you report a fault.
- To measure: [`docs/quality-bar.md`](docs/quality-bar.md), the budgets and the latest figure of each. To plan only: [`docs/ROADMAP.md`](docs/ROADMAP.md).

The code and its checks are the truth. Where a document and the code disagree, follow the code and say so, unless the document says that the rule is not built yet. A session does one milestone of the
plan, or what the owner asks; an idea outside it is written down, not done on the side.

uwui was written in SlimeEngine's repository until 2026-12-28. A path `docs/adr/…` in a comment of the code names a decision kept in
[that repository](https://github.com/Slime-Corp/SlimeEngine/tree/main/docs/adr): why, never what is in force. No new one is written; a comment that you touch gives the reason itself in the path's place.

## Commands

```sh
nix develop
scripts/check.sh --fast                              # before each commit; says what it skipped
scripts/check.sh                                     # every check, as CI on Linux; before a merge
scripts/check.sh [lint|headless|windowed|web|docs]   # one part
cargo test -p <crate> <test>
XDG_STATE_HOME=<a directory> cargo run -p uwui-desktop --example application
cargo run -p uwui-benches -- --counters
```

The others are in [`CONTRIBUTING.md`](CONTRIBUTING.md#commands), where new ones go. Tests draw on lavapipe, a Vulkan driver on the CPU. CI runs them on Windows and macOS too.

Traps:

- **The example `application`** keeps its crash reports and the person's grants to agents in `XDG_STATE_HOME`: give it another. Run it in a headless Yuna, the owner's compositor, off the desktop.
- **`--test rest`, `windows`, `macos`, `x11` and `tsf`** move the pointer and type: in a compositor, a server or a machine of their own, never in the person's session.
- **A reference image** is written again only for a change of drawing made on purpose, on lavapipe, and looked at; never so that a test passes.

## Architecture

- **No crate of SlimeEngine's,** nor wgpu: uwui knows none of its users.
- **The core runs without a window, a GPU, a clock or a thread of its own.** Its host gives it the events, the times and the size, and calls it.
- **Only `uwui-windowing` names a platform's windows and input,** and only `uwui-render` and `uwui-desktop`'s `gpu/` a graphics interface, each in one module; `uwui-agent-channel` names a system's
  sockets and pipes, and `uwui-accesskit` its screen readers. A window never shown, by which Windows reaches a program, is allowed in the crate on `uwui-system` that needs it (owner). A program on uwui writes no line for one system.
- **No line for one maker of GPUs:** ask the device what it can do.
- **Nothing at rest:** no frame, no wake-up, no polling while nothing changes.
- Dependencies between crates go one way, as [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md#who-may-depend-on-whom) says; `scripts/check.sh` holds it.

## Code

These are uwui's own; SlimeEngine, where they began, changes its own apart.

- Before a helper, a type or a pattern, search the workspace for one. One way to do a thing: unify two that you find, or report them.
- An abstraction needs a gain today: reuse, or a dependency, an invariant or a test kept apart. Delete dead code and unused parameters. Nothing is stable before the 1.0.
- What comes from outside, a file, a message, an event, never panics, hangs or exhausts memory; an error is never hidden. The user's files are never lost.
- Every `unsafe` block has a `// SAFETY:` comment; the first of a crate waits for the owner.
- A fix comes with a test that fails without it. No check is weakened to pass, a skipped test, a wider tolerance, a silenced lint, without the owner's go.
- Plain words, names that say what things are, comments that say why, for a competent Rust developer new to the project: no past session nor conversation.

## Documents and commits

- **A fact has one home:** a public item's contract in its rustdoc, a rule on its page, a crate's role in its README, a budget and its latest figure in `docs/quality-bar.md`, a figure
  that justifies a rule beside the rule, how it was taken in the commit's message. Elsewhere, a sentence and a link.
- A page changes in the commit that changes its rule. Everything in the repository is in English.
- One logical change for each commit, its subject in the imperative; its body says why. No secret, no personal data, no path of one's own machine.

## What others count on

- **`main` is never rewritten:** SlimeEngine names one commit of it, and Yuna and the owner's programs will.
- **accesskit and rmcp, which SlimeEngine uses too,** are raised here first, then there.
- **The families of messages for agents have versions:** a kept copy, `families/<family>.<version>.txt`, is never edited.
- A rule that both repositories need is written in both; a change of it is made twice.

## Done

- `scripts/check.sh` passes before the merge, CI after the push, and the example was run and did what was expected.
- New behaviour has a test. [`docs/platforms.md`](docs/platforms.md) says what now works, where, and names it.
- The [budgets](docs/quality-bar.md#budgets) and the counters that the change touches are measured; one missed is debt.
- The pages of rules, the README of the crate and the rustdoc say what is now true; what is left is in `docs/debt.md`.
- `docs/PLAN.md` is up to date. The milestone's file is deleted, once what it alone says is on a page or in the debt.

## Stop and ask

Before a change of architecture, format, look or platform; a new dependency; a request against a rule marked `(owner)` or against the roadmap; a milestone larger than expected or a plan that turns out wrong;
deleting or rewriting much code. Give two or three options in plain terms and a recommendation, one decision at a time. Tags, releases and anything published on crates.io wait for the owner.

The report, in French, says plainly what was done and chosen, what was not verified and why, the figures, and what comes next.
