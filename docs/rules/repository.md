# uwui's repository: its rules, its checks, its numbers

Concerns: `crates/uwui`, `scripts/check.sh`, `.github/workflows`

How this repository is ruled, checked and documented, since uwui's code came here from SlimeEngine's on 2026-12-28. What the
repository is, and on which terms, is [another page](public.md).

## Its rules

- **A repository of its own, apart from the engine's** (owner), looked at again and kept on 2026-12-28. uwui breaks its API for Pluto before the engine is
  ported, and most commits that touched both sides that month were the work of parting them, now done.
  ([ADR-0399](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0399-pluto-on-its-three-platforms-before-the-engines-editor-and-yuna-move-onto-uwui.md))
- **Its [`AGENTS.md`](../../AGENTS.md) stands alone,** in at most 1,200 words, and sends nobody to the engine's rules. Its rules of code
  came from the engine's, and are uwui's own since its Stage 1 was cut: each repository changes its own.
  ([ADR-0396](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0396-uwuis-rules-for-agents-its-own-and-short-written-as-its-code-arrives.md))
- **Some rules are written in both repositories:** a change that both need is made twice. A decision that binds both is written where
  the check that holds it is; the other links to it.
  ([ADR-0391](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0391-an-adr-that-moves-keeps-its-number-uwuis-own-start-at-5001.md), [ADR-0396](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0396-uwuis-rules-for-agents-its-own-and-short-written-as-its-code-arrives.md))
- **`main` is never rewritten,** and a branch that brings another history joins it by a merge, never squashed: a commit that the engine
  names must stay there to be fetched.
  ([ADR-0276](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0276-the-engine-follows-uwui-by-one-exact-commit-until-its-1-0.md))
- **A fix that SlimeEngine needs before its port is written on the branch `slime-engine`** (owner), since the engine keeps the uwui of its
  move, `33f09623`, while `main` goes on. The branch starts there, is made with the first fix and protected as `main` is, receives nothing
  but those fixes, and goes away at the port. A fault that `main` has too is corrected there as well.
  ([how the engine follows uwui](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/following.md))
- **GitHub merges nothing into `main` whose `all checks` did not pass** (owner). That last job of CI fails if one of the others failed or was
  cancelled. So `main` moves by pull requests alone, and a test that fails by chance is run again before the merge. A branch need not hold
  the last `main`: that would run everything again after each merge.

## Its documents

- **A dependency that both repositories use is written in both** `docs/dependencies.md`.
  ([ADR-0396](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0396-uwuis-rules-for-agents-its-own-and-short-written-as-its-code-arrives.md))
- **No ADR came with the code** (owner). SlimeEngine's repository keeps them all, as history; a page here names one by an absolute link.
  Split in two, they would need two numberings and links both ways, for texts that no longer change. The comments of the code name
  them by the path that they have there, `docs/adr/…`.
- **A page that nobody checked says so:** for its topic, the ADRs rule.

## The check that CI alone runs

- **It sets the machine's clock through `sudo`,** to test the system's notice of a resume from sleep. It asks for
  `UWUI_TEST_SETS_CLOCK=1`, which CI's `headless` job sets, and which is never set on a person's machine. On GitHub, that part fails if
  this check did not run.
  ([ADR-0315](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0315-a-resume-told-by-the-kernels-own-notice-and-given-to-the-program-as-an-action.md))

## Its checks on macOS

- **CI tests uwui on GitHub's hosted Macs:** every crate of uwui's, its desktop host with its channel for
  agents included.
  ([ADR-0338](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0338-m6d7d-cut-in-four-uwuis-crates-tested-on-a-hosted-mac-the-channels-sockets-in-the-users-folder.md))
- **The tests run on macOS 26,** since most people run it or its successor; in the weekly run, on macOS 15 instead, the oldest
  that uwui supports, which tells when the code calls what an older system lacks.
  ([ADR-0342](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0342-m6d7d2-cut-in-two-uwuis-layer-on-appkit-a-size-drawn-within-its-change-macos-15-at-least.md))
- **`scripts/check.sh lint` compiles and lints the same crates for macOS on Linux,** so that what breaks macOS shows before a
  push. `cargo deny` checks the crates that they use there too.
  ([ADR-0338](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0338-m6d7d-cut-in-four-uwuis-crates-tested-on-a-hosted-mac-the-channels-sockets-in-the-users-folder.md))

## See also

- [uwui's repository, licence, launch and names](public.md)
- [Where a fact is written; how decisions are kept](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/documentation.md): SlimeEngine's own rules, and its ADRs
- [The quality bar](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/quality-bar.md): in which repository a budget and its benchmark live
- [What works in each compositor](../platforms.md#in-each-compositor), and [why each repository keeps a series](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/compositors.md)
- [How the engine follows uwui](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/following.md), and [uwui's platforms](platforms.md)
