<p align="center">
  <img src="logo/uwui.svg" alt="uwui's logo: a blue drop with eyes and a smile, above the name uwui" width="192">
</p>

# uwui

uwui is a UI framework in Rust, drawn by the GPU, for Linux, Windows, Android phones and the web at its
1.0; macOS whole, televisions, iOS and tvOS come after it. It is embedded in a host that calls it, runs
without a window or a GPU when tested, looks the same on every platform, and is read and driven by
agents. It is the base of the interfaces of
[SlimeEngine](https://github.com/Slime-Corp/SlimeEngine), its editor and games, and of applications.

## State

- uwui is in development and not usable yet: its API changes without notice. Nothing is announced; the versions
  0.0.0 on crates.io, `uwui` and `uwui-…`, only keep its crates' names.
- An application on its desktop host opens windows, draws, reads and types text, answers the mouse, the keyboard, screen
  readers and agents, on Linux and Windows; on macOS, it opens and draws them without a keyboard yet. No host for Android nor for
  the web exists. [`docs/platforms.md`](docs/platforms.md) says it function by function, with the test that
  proves each.
- Its 1.0 is for its owner's own projects. It is announced after, and outside contributions open
  then; until then, issues and pull requests from others are not taken. A vulnerability is reported privately, as [`SECURITY.md`](SECURITY.md) says.

## Trying it

On Linux, with [Nix](https://nixos.org), or with the libraries that [`CONTRIBUTING.md`](CONTRIBUTING.md#development-environment) names:

```sh
nix develop
XDG_STATE_HOME=$(mktemp -d) cargo run -p uwui-desktop --example application
```

## Where to read next

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): the crates, in one page, and where to start reading the code.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): how to set up, run, check and measure.
- [`docs/rules/`](docs/rules/README.md): the rules that a change respects, a page for each topic.
- [`docs/ROADMAP.md`](docs/ROADMAP.md): what uwui is, its quality bar, its open decisions and its
  stages; [`docs/PLAN.md`](docs/PLAN.md), the work in progress; [`docs/debt.md`](docs/debt.md), what is missing or wrong.
- [`docs/measurements.md`](docs/measurements.md): what the programs of uwui's pilots and their
  rivals measured, on its screens of reference; [`benches/`](benches/README.md), uwui's own benchmarks.
- [`docs/survey-writing-an-application.md`](docs/survey-writing-an-application.md): what other
  frameworks do on how an application is written, read for the decisions still open; and
  [`docs/ideal-code/`](docs/ideal-code/README.md), each screen of reference as an author would want
  to write it.
- [`scripts/measure.py`](scripts/measure.py) and the tools beside it, which measure any application from outside, without a
  probe in its code; [`references/hello-world/`](references/hello-world/README.md), the screen "Hello, World!" in ten
  frameworks, frozen.

uwui was written in SlimeEngine's repository until 2026-12-28; its history came with it.

## Licence

uwui is under the MIT licence or the Apache licence 2.0, at your choice:
[`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE). The fonts that its tests and its example use keep their own,
beside them. Its logo is not under the code's licences: its author keeps its rights, and [`logo/README.md`](logo/README.md) says
how it may be shown.
