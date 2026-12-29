# uwui's repository, licence, launch and names

Concerns: `crates/uwui`, `LICENSE-MIT`, `LICENSE-APACHE`, `logo`, `SECURITY.md`

**Not checked yet: where the two differ, [the ADRs rule](README.md#pages-not-checked-yet).**

uwui is the user-interface library that the engine, its games and the owner's applications draw with. This page says on which
terms it is public, what its crates are called, and what waits for its *public launch*, the stage that comes after its 1.0.

## Its repository

- **uwui has a repository of its own,** [`Slime-Corp/uwui`](https://github.com/Slime-Corp/uwui), public but not announced. A fact is
  in this one or in the engine's, and the other links to it.
  ([ADR-0197](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0197-uwuis-repository-public-from-now.md))
- **The crates that it holds** are those named `uwui…`; every `slime-*` crate is the engine's. ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))
- **`uwui-types` holds the types that the core, `uwui`, shares with what stands beside or below it,** and nothing else, as its README
  says. It depends on the standard library alone. `uwui` gives its modules again, `uwui::color`, `uwui::input`,
  `uwui::preferences`, `uwui::time` and `uwui::window`, so that a component's crate names `uwui` alone. The windowing layer and the engine's `slime-platform` name `uwui-types`, without
  building the interface.
  ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))

- **The core shows no type of another crate but `uwui-types`,** or its 1.0 would tie its versions to that crate's: a `uwui-kdl` error or a
  layout's type stays inside. What it shows of `uwui-agent` stands behind the feature `unstable-agents`, meant for hosts, whose name says
  that no version promises it. Checked by `scripts/shown.py`.
  ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))
- **`cargo-semver-checks` tells what a change of `uwui` or `uwui-types` breaks since `main`,** in the lint part of `scripts/check.sh`. It
  finds some breaks, not all: reviews still look. A report until the old way closes, since each milestone before breaks the API on
  purpose. Refused: `cargo public-api`, which needs a nightly Rust.
  ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))

## Its licence and its logo

- **uwui is under MIT OR Apache-2.0,** at the user's choice, so that programs under GPL-2.0 and GPL-3.0 can use it too. The fonts and
  icons that it ships keep their own licences. What it depends on must let it ship so. How a crate says its licence, and which code
  of the engine may pass under uwui's, are in [The engine's licence](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/licence.md).
  ([ADR-0181](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0181-uwuis-scope.md),
  [ADR-0214](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0214-the-engine-under-a-licence-of-its-own-with-a-royalty.md))
- **The logo is not under the code's licences:** its author keeps its rights. It may be shown, unchanged, to refer to uwui. It may
  not be the logo of another project, a fork included, nor suggest that a project is uwui or endorsed by it. The note beside it
  says so, and the README names the exception. ([ADR-0183](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0183-uwuis-logo.md))

## On crates.io

- **No version of uwui that works is on crates.io before the public launch.** Until then, a program names uwui by one exact commit, a
  release's own once there are releases.
  ([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md))
- **Its names are kept there** by a version 0.0.0 each, which holds no code and says so: `uwui`, `uwui-app`, `uwui-types`,
  `uwui-render`, `uwui-desktop`, `uwui-windowing`, `uwui-accesskit`, `uwui-agent`, `uwui-agent-channel`, `uwui-mcp`, `uwui-kdl`,
  `uwui-macros` and `uwui-system-preferences`. Any other publication waits for the owner's go. crates.io forbids holding a name for
  long without development behind it. ([ADR-0290](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0290-uwuis-crate-names-kept-on-crates-io-once-m6d10-names-them.md),
  [ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))

## What comes from outside

- **uwui takes nothing from outside before its public launch.** In its repository, issues are not taken, and a pull request of code is
  closed without review, as its template says.
  ([ADR-0289](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0289-a-private-channel-for-vulnerabilities-now-the-rest-when-contributions-open.md),
  [ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md))
- **A vulnerability is the exception:** it is reported privately, through GitHub, as `SECURITY.md` says in each repository. Before
  1.0, `main` alone is supported.
  ([ADR-0289](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0289-a-private-channel-for-vulnerabilities-now-the-rest-when-contributions-open.md))

## Not built yet

### From uwui's first stage to its 1.0

- **Four crates are born in Stage 1 under these names** (owner): `uwui-components`; `uwui-testing`, which tests a program without a window;
  `uwui-dbus`, which Yuna uses too; `uwui-dev`, the tool that shows a theme's change at once. Refused: a name without `uwui` for the
  client of D-Bus, an exception to the rule above for a crate that needs no other of uwui's. Their names are not held on crates.io yet.
- **`uwui-system-preferences` reads the system's preferences,** from the first stage on. uwui's hosts and `slime-platform` name it, never
  an application. `uwui::preferences` stays [what the person chose](preferences.md), which comes before the system's.
  ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))
- **The 1.0 freezes `uwui` and `uwui-types`,** which reach it together; the renderer, the hosts and the components keep versions of
  their own. Before it, what `uwui` shows of `uwui-agent` leaves for a crate above the core, and `cargo-semver-checks` refuses
  what it finds, from [the milestone that closes the old way](../plan/1.25-the-old-way-closes.md) on.
  ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md))

### At the public launch

The 1.0 is for the owner's own projects. The launch is a stage of its own after it
([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)), and
brings:

- **The first real versions on crates.io, the announcement, and contributions from outside,** taken under MIT OR Apache-2.0 without an
  agreement. With them come a code of conduct, templates of issues, and what
  [the engine's repository gains](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/licence.md) to check a change without Nix.
  ([ADR-0214](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0214-the-engine-under-a-licence-of-its-own-with-a-royalty.md),
  [ADR-0289](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0289-a-private-channel-for-vulnerabilities-now-the-rest-when-contributions-open.md),
  [ADR-0292](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0292-a-quick-check-without-nix-when-contributions-open.md))
- **The documentation:** a site whose demonstrations run in the browser, a book from nothing to a whole application, small finished
  applications to read and copy. A compact reference and a skill, written for agents, are decided too, without a date.
  ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md),
  [ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md))
- **Three tools:** `uwui new` makes an application from a template, with its `AGENTS.md`; `uwui doctor` checks the environment;
  `uwui bundle` makes each package through the tool that exists for it, uwui bringing their common configuration only.
  ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md),
  [ADR-0199](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0199-uwuis-targets-tools-and-references-narrowed.md),
  [ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md))
- **Three comparisons:** a gallery of the market's mock-ups, chosen with the owner, each reproduced and judged against its mock-up; one
  small whole application written with each rival and measured on the owner's machines; the *test of signature*, where judges guess
  which applications share a library, and must do no better than chance. ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md),
  [ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md),
  [ADR-0215](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0215-the-engine-measured-against-the-market.md))
- **The *agent bench*:** the same tasks given to the same agents with uwui and with six rivals, run again at each release. Each figure
  names the models, their versions and its date. The goal, provisional: at least as many successes as with the best rival, on fewer
  tokens. ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md))
- **Patronage,** through GitHub Sponsors or Open Collective. uwui has no other paid offer for now.
  ([ADR-0214](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0214-the-engine-under-a-licence-of-its-own-with-a-royalty.md))

## See also

- [uwui's repository: its rules, its checks, its numbers](repository.md)
- [How the engine follows uwui](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/following.md): its commit, moved by the engine alone
- [uwui's stages to its 1.0](stages.md), and [what it offers an application](offer.md)
- [An application started in one call](start.md): `uwui-app`, the crate that an application names
