# Contributing to uwui

How to set up, run, check and measure. The rules of the project are in [`AGENTS.md`](AGENTS.md), written for AI agents, which do most of the development, but binding for everyone, and on the
[pages of rules](docs/rules/README.md), one for each topic: `scripts/rules.py <path>` names those that concern a file.

uwui takes nothing from outside before its public launch, after its 1.0: neither issues nor pull requests. A vulnerability alone is reported, privately, as [`SECURITY.md`](SECURITY.md) says.

## Development environment

uwui is developed on Linux and Windows, x86_64, and tested by CI on both and on macOS. The Rust toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml): an exact stable version, with the
standard libraries of the systems that the code is compiled for from Linux.

### On Linux, with Nix (recommended)

```sh
nix develop
```

The shell holds the pinned toolchain and the tools of the checks: `cargo-deny` (dependencies' licences and security advisories), `cargo-semver-checks` (what a change breaks in the programs that use the core), `lychee` (links between documents), mold (links programs, set through
`CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS`), lavapipe (Vulkan on the CPU), Vulkan's validation layers, AT-SPI, Yuna and sway (Wayland compositors without a screen). It puts the libraries of
windows on the loader's path. [`flake.lock`](flake.lock) pins them all, so that everyone and CI have the same.

- Yuna has no binary cache: the first `nix develop`, and the first after Yuna or nixpkgs is raised, builds it from its source, a few minutes. CI keeps its build.
- Nix only sees the files that git tracks: `git add` a new file before a command that reads it through the flake.
- Four more shells hold what a part alone needs: `.#web`, a browser; `.#fuzz`, a nightly compiler and `cargo fuzz`; `.#compositors`, the series; `.#hello-<name>`, a framework of
  [`references/hello-world`](references/hello-world/README.md).

### On Linux, without Nix

Install [rustup](https://rustup.rs), which reads `rust-toolchain.toml`. A program on uwui loads at run time libwayland-client and libxkbcommon for Wayland; libxcb and libxkbcommon-x11 for X11; the
Vulkan loader and a driver; libfontconfig, if it asks for the system's fonts. Most desktops have them. `scripts/check.sh` needs Nix: run cargo's commands by hand.

### On Windows and macOS

Install rustup, and the Visual Studio Build Tools with the workload "Desktop development with C++", or Xcode's command-line tools. Run cargo's commands: `scripts/check.sh` is for Linux. On Windows, the
tests of `uwui-render`'s feature `d3d12` need Direct3D's debug layer: install "Graphics Tools", one of Windows' optional features.

## Commands

Run at the repository's root.

```sh
nix develop                                               # enter the shell
scripts/check.sh --fast                                   # before each commit
scripts/check.sh                                          # every check, before a merge
scripts/check.sh [lint|headless|windowed|web|docs]        # one part
cargo test --workspace
cargo test -p uwui-desktop --features testing --test application    # the example tested without a window, as a program on uwui tests itself; UWUI_TEST_REPORT=1 before it and -- --nocapture after it write each test's interface as text and its picture's path
XDG_STATE_HOME=<a directory> cargo run -p uwui-desktop --example application   # an application on uwui's desktop host; it keeps its crash reports and the person's grants to agents in that directory, else the user's; with --features agents, its button Agents lets agents ask to attach

# Each in a compositor, a server or a machine of its own, never in the person's session: they move the pointer and type.
cargo test -p uwui-desktop --test rest                    # the example at rest, its losses, its panics and its ends, in the Wayland compositor that WAYLAND_DISPLAY names; build the examples `application` and `blank` first; with --features agents on both commands, an agent attached by a click too
nix develop .#compositors -c scripts/compositors.sh yuna|sway|kwin|mutter|niri|x11   # the example in a compositor of the series, against docs/platforms.md; one at a time on a machine
scripts/screen-reader-check.sh <the example's program>    # read and use it through AT-SPI, as a screen reader does
cargo test -p uwui-desktop --test windows -- --test-threads=1 --skip _through_touch_   # on Windows; build the examples first
cargo test -p uwui-desktop --test windows -- --test-threads=1 _through_touch_   # then the touch tests, last: the touch keyboard that Windows starts wakes the next tests' examples
cargo test -p uwui-windowing --test tsf -- --test-threads=1   # on Windows, an input method that the test plays
cargo test -p uwui-desktop --features agents --test macos -- --test-threads=1   # on macOS; build the example first, with the same feature

cargo test -p uwui-render --features vulkan|d3d12|metal   # the canvas and the display lists drawn by one interface, on its system; for Metal, the variables to set are in crates/uwui-render/README.md
cargo test -p uwui-render --test shaders_d3d12 -- --ignored                    # after a change of the canvas's shader, write its files for Direct3D 12 again (same README)
cargo test -p uwui-render --features metal --test shader_metal -- --ignored    # on a Mac with Xcode, its files for Metal (same README)
UWUI_DESCRIBE=write cargo test -p uwui-agent --lib described                   # write the families' descriptions again, and the kept copy of a version raised
UWUI_KDL_SEED=<seed> cargo test -p uwui-kdl --test hostile                     # replay the random inputs that failed the reader of KDL, from the seed it printed
UWUI_XML_SEED=<seed> cargo test -p uwui-xml --test hostile                     # replay the random inputs that failed the reader of XML, from the seed it printed
UWUI_DBUS_SEED=<seed> cargo test -p uwui-dbus random_messages                  # replay the random messages that failed the client of D-Bus, from the seed it printed
nix develop .#fuzz -c scripts/fuzz.sh [<seconds> [<target>...]]   # the fuzz targets (fuzz/), each for a minute by default: before a change of what reads D-Bus or X11
UWUI_X11_SEED=<seed> cargo test -p uwui-x11 --test hostile                     # the same for X11's messages
cargo test -p uwui-x11 --test connection                                        # X11's connection beside a server that lies
cargo run -p uwui-x11-generator                                                # write X11's messages again, in the Nix shell (crates/uwui-x11-generator/README.md)
cargo test --manifest-path references/x11/Cargo.toml                           # judge them beside x11rb's (references/x11/README.md)
nix shell --inputs-from . nixpkgs#valgrind -c nix develop -c scripts/x11-cost.sh   # what a message costs beside x11rb's: instructions, memory, times
scripts/subset-fonts.sh <noto> <noto-cjk> <noto-emoji>    # make the fonts of the tests again (crates/uwui/tests/fonts/README.md)

cargo run --release -p uwui-benches -- [<name>...]        # the benchmarks (benches/README.md)
cargo run -p uwui-benches -- --counters                   # their counters, as CI checks them
scripts/agent-bench.py check [<task>...]                  # the hidden tests of the bench of agents (benches/agents/README.md); after a change of the API
scripts/uwui-program.sh [--features agents]               # what a program on uwui compiles: crates, build times, binary
scripts/host-cost.py [--gpu] [--starts <count>] [--keep <directory>]   # what the example costs above a blank window
scripts/measure.py --help                                 # measure any application from outside
```

### The GPU

- uwui draws with Vulkan on Linux, Direct3D 12 on Windows, Metal on macOS and WebGPU in a browser.
- **The checks draw on lavapipe,** Mesa's Vulkan driver on the CPU, to give the same result on every machine. To do as they do:
  `env -u VK_LOADER_DRIVERS_SELECT -u VK_LOADER_DRIVERS_DISABLE VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" cargo test …`, inside `nix develop`. Without `VK_DRIVER_FILES`, the tests take your own GPU.
- **A debug build turns on the validation** of Vulkan or Direct3D where it is installed, and tells what it says by `tracing`; the tests fail on any message. In the shell,
  `VK_ADD_LAYER_PATH="$SLIME_VULKAN_LAYERS"` names Vulkan's. On macOS, `MTL_DEBUG_LAYER=1` has Metal check each call.
- `UWUI_POWER_PREFERENCE=high` has the fastest GPU draw, rather than the one that uses the least power.
- **Reference images,** `crates/uwui-render/tests/reference/`, hold each graphics interface to lavapipe's drawing with Vulkan, which must draw them again to the byte; the limits of the other
  drivers, and why, are in `crates/uwui-render/tests/common/references.rs`. A test that fails prints the path of what it drew: compare the two by eye. After a change of the drawing made on purpose, write them again,
  look at each, and commit them with it:

  ```sh
  SLIME_UPDATE_REFERENCE_IMAGES=1 VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" \
      cargo test -p uwui-render --features vulkan --test canvas_vulkan --test drawing_vulkan as_in_the_references
  ```

- **The fixtures of verdicts,** `crates/uwui/tests/reference/verdicts/`, are what the readers that uwui's readers of KDL replaced read from random documents; nothing writes them again. A test that fails on one is a
  reader that reads otherwise: change the reader, not the fixture, unless the owner decides that its behaviour changes. A type or a field renamed edits the fixture in the same commit, line for line.

### Looking at a window without a display

Start Yuna in a runtime directory of its own, start the program in it, wait for its window, and copy its screen with [grim](https://gitlab.freedesktop.org/emersion/grim):

```sh
cargo build -p uwui-desktop --example application
grim=$(nix build --no-link --print-out-paths --inputs-from . nixpkgs#grim)/bin/grim
runtime=$(mktemp -d)
XDG_RUNTIME_DIR=$runtime yuna --headless --agent-seat >"$runtime/yuna.env" 2>"$runtime/yuna.log" &
until grep -q YUNA_SOCKET "$runtime/yuna.env"; do
    kill -0 $! || { cat "$runtime/yuna.log"; break; }
    sleep 0.1
done
(
    set -a && . "$runtime/yuna.env" && XDG_RUNTIME_DIR=$runtime && XDG_STATE_HOME=$runtime && VK_DRIVER_FILES=$SLIME_LAVAPIPE_ICD
    target/debug/examples/application &
    yuna msg wait-window --pid $! --timeout 60 && sleep 2 && "$grim" target/window.png
    kill $!
)
kill %%
```

An agent whose tool has Yuna's MCP server (`yuna mcp`) does the same with its `spawn`, `windows` and `capture`.

### Checking Windows on a hosted machine

What no test keeps is checked by hand on GitHub's `windows-2025`, by the milestone that changes it:

1. On a throwaway branch, `try/<name>`, replace the workflows by one that builds the program, starts it from a PowerShell step, and uploads what the step wrote. Its log and its captures are public while the
   branch and the run last.
2. In that step, act as a person would: keys by their scan codes and the pointer through `SendInput`, as `crates/uwui-desktop/tests/windows.rs` does; elements found by their names through UI Automation. The
   display starts at 1024 × 768: `ChangeDisplaySettingsW` makes it larger.
3. Read each result in a capture (`Graphics.CopyFromScreen`), a window's title, `UWUI_TRACE`'s frames or the log, never in the script's own word.
4. For a check of many steps, let the job fetch its next script from a second throwaway branch, each a few minutes at most: one build serves them all.
5. Delete the branches. What must hold from then on becomes a test of CI's Windows jobs.

### Measuring

A change that claims a gain shows the figures before and after, from the same machine, driver and build, at rest. A budget's latest figure goes to [the quality bar](docs/quality-bar.md#budgets), in the place of the one before, with its date and machine;
one that justifies a rule, to the rule's page. The commit's message says the command and the spread: no file keeps a log.

- **[The benchmarks](benches/README.md),** `uwui-benches`: times, read by a person, and counters, which CI compares with [`benches/counters.txt`](benches/counters.txt).
- **[The bench of agents](benches/agents/README.md):** how well agents write programs with uwui. It spends its starter's subscriptions.
- **[`scripts/host-cost.py`](scripts/host-cost.py)** runs a blank window, then the example `application`, in one headless sway at 240 Hz: start, memory, binary, rest, input to present and to shown. The last column is
  what the example adds; a program that other work disturbed is marked so.
- **[`scripts/windows-host-times.ps1`](scripts/windows-host-times.ps1)** compares, on Windows with a graphics card, the frames drawn on the display's signal and just in time: two minutes, the pointer left alone. The artifact
  `uwui-application-windows` of a CI run holds it, with the program that it runs.
- **[`scripts/uwui-program.sh`](scripts/uwui-program.sh)** builds the example in a package apart: the crates that a program on uwui compiles, its builds from nothing and after a change, its binary.
- **[`scripts/measure.py`](scripts/measure.py)** measures any application from outside, and [`scripts/market.sh`](scripts/market.sh) runs it on those of the market: [how](docs/rules/measures.md).
- **A trace,** which `UWUI_TRACE=<file>` has the desktop host write, holds its frames, when each image showed and each input to present; [Perfetto](https://ui.perfetto.dev) opens it.

## Checks

One script runs every check of Linux, and CI runs it unchanged. Its comments say what each step checks, and why.

| Part | What it runs |
|---|---|
| `lint` | what reads the code without running it: formatting; clippy for Linux, Windows, macOS and Android; rustdoc; what the core's API shows, and, as a report, what it breaks since `main`; `cargo deny`, which needs the network; who may depend on whom; the documents |
| `headless` | the build, the tests, and the benchmarks' counters |
| `windowed` | the example in headless Yuna compositors: at rest, its losses, an agent let in, an input method, a screen reader; and X11's connection beside x11rb's |
| `web` | what uwui draws with a browser's WebGPU, in a Chromium without a screen; it enters the shell `.#web` by itself |
| `docs` | the documents alone, which `lint` checks too: the links, the form of the pages of rules, the tests that [`docs/platforms.md`](docs/platforms.md) names, the scripts |

**`--fast`** runs what tells most within two minutes once the workspace is built, and ends by naming what it left out: a change is ready to merge only once the whole script passed.

### What CI runs

- **[`ci.yml`](.github/workflows/ci.yml)**: on every push to `main`, every pull request, and every Monday. The parts above; the tests on Windows and on hosted Macs; the example built for Windows, to run by hand.
- **[`compositors.yml`](.github/workflows/compositors.yml)**: [the series](docs/platforms.md#in-each-compositor), where the desktop host or the series changes, and every Wednesday.
- **[`docs.yml`](.github/workflows/docs.yml)**: `scripts/check.sh docs` alone, for a change of Markdown files outside `crates/`, whose READMEs are rustdoc and run as tests.
- **`all checks`**, the last job of a pull request, speaks for all the others: GitHub requires it before a merge. One that failed by chance is run again: `gh run rerun <id> --failed`; so is a Mac job "not acquired by Runner", which has not run.
- **A failed image test** publishes what it drew, as an artifact named `image-test-failures-…`.
- **A merge refused "without `workflow` scope"**: the pull request and `main` both changed a file of `.github/workflows/`. Merge `main` into the branch, push it, and wait for its checks.
- **`UWUI_TEST_SETS_CLOCK=1`** is for CI's headless job alone: it sets the machine's clock through `sudo`.

## Making a change

1. One logical change for each commit, its subject in the imperative; its body says why. No secret, no personal data, no path of one's own machine.
2. The documents that it affects change in the same commit.
3. What fails `scripts/check.sh --fast` is not committed; what fails `scripts/check.sh` is not merged.
4. A reader of what comes from outside, a document, a message, has tests that damage its input, through [`crates/uwui-kdl/tests/common/damage.rs`](crates/uwui-kdl/tests/common/damage.rs) for a document: an error, never a panic, a hang or memory
   exhausted.
5. A change of the messages for agents writes their description again, `families/<family>.txt`, with the command [above](#commands). Where their test fails on what the version held, raise the family's version: the same
   command writes its new kept copy, which is never edited.
6. A field added to `Ui` or `Node`, which every part of the interface reaches, says why it is there in [`scripts/fields.txt`](scripts/fields.txt).

## Dependencies

A new one waits for the owner: say why it is needed, what else was considered, and its licence. [`deny.toml`](deny.toml) holds the licences allowed. Its version is declared once, in the root `Cargo.toml`, and its reason
in [`docs/dependencies.md`](docs/dependencies.md), in the same change.

Cargo does not choose a version published more recently than the age that [`.cargo/config.toml`](.cargo/config.toml) sets: a broken or malicious release is often found within that time. For an urgent fix, take the newer
version for that crate alone, and say why in the commit:

```sh
CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>
```

Cargo refuses a `[dependencies]` entry that neither the library nor a program of its package uses, even if a test does: it belongs in `[dev-dependencies]`. One kept only to pin another crate's version goes under
`[target.'cfg(false)'.dependencies]`.
