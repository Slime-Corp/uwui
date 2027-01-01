# uwui's repository, licence, launch and names

Concerns: `crates/uwui`, `crates/uwui-types`, `LICENSE-MIT`, `LICENSE-APACHE`, `logo`, `SECURITY.md`

uwui is the user-interface library that the engine, its games and the owner's applications draw with. This page says on which
terms it is public, what its crates are called, and what waits for its *public launch*, the stage that comes after its 1.0.

## Its repository

- **uwui has a repository of its own,** [`Slime-Corp/uwui`](https://github.com/Slime-Corp/uwui), public but not announced. A fact is
  in this one or in the engine's, and the other links to it.
- **The crates that it holds** are those named `uwui…`; every `slime-*` crate is the engine's.
- **`uwui-types` holds the types that the core, `uwui`, shares with what stands beside or below it,** and nothing else, as its README
  says. It depends on the standard library alone. `uwui` gives its modules again, `uwui::color`, `uwui::input`,
  `uwui::preferences`, `uwui::time` and `uwui::window`, so that a component's crate names `uwui` alone. The windowing layer and the
  engine's `slime-platform` name `uwui-types`, without building the interface.
- **The core shows no type of another crate but the standard library's and `uwui-types`',** or its 1.0 would tie its versions to that crate's: a `uwui-kdl` error or a
  layout's type stays inside. What it shows of `uwui-agent` stands behind the feature `unstable-agents`, meant for hosts, whose name says
  that no version promises it. A derive of `uwui-macros` that it gives again is no type, and passes (owner): Rust has it written in a crate apart, how it is written is the core's own contract, and a widget's crate
  names `uwui` alone. Refused: a program that names `uwui-macros` too. Checked by `scripts/shown.py`.
- **`cargo-semver-checks` tells what a change of `uwui` or `uwui-types` breaks since `main`,** in the lint part of `scripts/check.sh`. It
  finds some breaks, not all: reviews still look. It does not follow what `uwui` gives again from `uwui-types`: a module moved there is
  told missing, and one no longer given again is not told. A report until the old way closes, since each milestone before breaks the API on
  purpose. Refused: `cargo public-api`, which needs a nightly Rust.

## Its licence and its logo

- **uwui is under MIT OR Apache-2.0,** at the user's choice, so that programs under GPL-2.0 and GPL-3.0 can use it too. The fonts and
  icons that it ships keep their own licences. What it depends on must let it ship so. How a crate says its licence, and which code
  of the engine may pass under uwui's, are in [The engine's licence](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/licence.md).
- **The logo is not under the code's licences:** its author keeps its rights. It may be shown, unchanged, to refer to uwui. It may
  not be the logo of another project, a fork included, nor something close to it, nor suggest that a project is uwui or endorsed by it. The note beside it
  says so, and the README names the exception.

## On crates.io

- **No version of uwui that works is on crates.io before the public launch.** Until then, a program names uwui by one exact commit, a
  release's own once there are releases.
- **Its names are kept there** by a version 0.0.0 each, which holds no code and says so: `uwui`, `uwui-app`, `uwui-types`,
  `uwui-render`, `uwui-desktop`, `uwui-windowing`, `uwui-accesskit`, `uwui-agent`, `uwui-agent-channel`, `uwui-mcp`, `uwui-kdl`,
  `uwui-macros` and `uwui-system-preferences`; `uwui-xml`, `uwui-dbus`, `uwui-x11`, `uwui-x11-generator`, `uwui-hosting`, `uwui-work`, `uwui-system`, `uwui-file-dialogs`, `uwui-one-instance`, `uwui-notifications` and `uwui-tray` came after, and their names are not held. Any other publication waits for the owner's go. crates.io forbids holding a name for
  long without development behind it.

## What comes from outside

- **uwui takes nothing from outside before its public launch.** In its repository, issues are not taken, and a pull request of code is
  closed without review, as its template says.
- **A vulnerability is the exception:** it is reported privately, through GitHub, as `SECURITY.md` says in each repository. Before
  1.0, `main` alone is supported.

## Not built yet

### From uwui's first stage to its 1.0

- **Four crates are born in Stage 1 under these names** (owner): `uwui-components`; `uwui-testing`, which tests a program without a window;
  `uwui-dbus`, which Yuna uses too; `uwui-dev`, the tool that shows a theme's change at once. `uwui-testing`, `uwui-dbus` and `uwui-components` are there. Refused: a name without `uwui` for the
  client of D-Bus, an exception to the rule above for a crate that needs no other of uwui's. Their names are not held on crates.io yet.
- **`uwui-system-preferences` reads the system's preferences;** it is there, on Linux and Windows. uwui's hosts and `slime-platform` name it, never
  an application. `uwui::preferences` stays [what the person chose](preferences.md), which comes before the system's.
- **The 1.0 freezes `uwui` and `uwui-types`,** which reach it together; the renderer, the hosts and the components keep versions of
  their own. Before it, what `uwui` shows of `uwui-agent` leaves for a crate above the core, and `cargo-semver-checks` refuses
  what it finds, from [the milestone that closes the old way](../plan/1.25-the-old-way-closes.md) on.

### At the public launch

The 1.0 is for the owner's own projects. The launch is a stage of its own after it, and brings:

- **The first real versions on crates.io, the announcement, and contributions from outside,** taken under MIT OR Apache-2.0 without an
  agreement. With them come a code of conduct, templates of issues, and, in both repositories, `scripts/check.sh quick`, which checks a
  change without Nix, with rustup alone.
- **The documentation:** a site whose demonstrations run in the browser, a book from nothing to a whole application, small finished
  applications to read and copy. The [reference for agents](for-agents.md) comes before it, in Stage 1; a skill for them is decided too, without a date.
- **Three tools:** `uwui new` makes an application from a template, with its `AGENTS.md`; `uwui doctor` checks the environment;
  `uwui bundle` makes each package through the tool that exists for it, uwui bringing their common configuration only.
- **Three comparisons:** a gallery of the market's mock-ups, chosen with the owner, each reproduced and judged against its mock-up; one
  small whole application written with each rival and measured on the owner's machines; the *test of signature*, where judges guess
  which applications share a library, and must do no better than chance.
- **The *agent bench*:** the same tasks given to the same agents with uwui and with six rivals, run again at each release. Each figure
  names the models, their versions and its date. The goal, provisional: at least as many successes as with the best rival, on fewer
  tokens.
- **Patronage,** through GitHub Sponsors or Open Collective. uwui has no other paid offer for now.

## See also

- [uwui's repository: its rules, its checks, its numbers](repository.md)
- [How the engine follows uwui](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/following.md): its commit, moved by the engine alone
- [uwui's stages to its 1.0](stages.md), and [what it offers an application](offer.md)
- [An application started in one call](start.md): `uwui-app`, the crate that an application names
