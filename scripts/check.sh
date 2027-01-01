#!/usr/bin/env bash
# Runs every automated check that a merge asks (AGENTS.md, "Done"); CONTRIBUTING.md, "Checks", says what
# they are. CI runs it unchanged, inside the development shell, each part a job, side by side:
#
#     nix develop --no-update-lock-file -c scripts/check.sh [lint|headless|windowed|web|docs|--fast]
#
# - `lint`: what reads the code and the documents without running anything, and compiles uwui for the
#   systems that it does not run on here, Windows, macOS and Android.
# - `headless`: the build, the tests, and the benchmarks' counters, without a compositor.
# - `windowed`: the desktop host's example, and X11's connection, in headless Yuna compositors.
# - `web`: the canvas and the display lists drawn with a browser's WebGPU, for which it enters the
#   shell `.#web`.
# - `docs`: the documents' checks alone, which `lint` does too, with lychee and Python alone.
# Without an argument, it runs all of them, one after the other. The series of compositors is apart:
# scripts/compositors.sh.
#
# `--fast` is for the work under way, before each commit: what can tell most within two minutes, once the
# workspace is built. It ends by naming what it left out, and never says that a change is ready to merge.
set -euo pipefail
cd "$(dirname "$0")/.."

part=${1:-all}
case "$part" in
    all | lint | headless | windowed | web | docs | --fast) ;;
    *)
        echo "usage: scripts/check.sh [--fast|lint|headless|windowed|web|docs]" >&2
        exit 2
        ;;
esac
# The development shell sets this variable (flake.nix). Without the shell, the GPU's tests would fail
# only after minutes of other checks.
[ "$part" = docs ] || : "${SLIME_LAVAPIPE_ICD:?run this script inside nix develop}"
# The checks render on lavapipe, which VK_DRIVER_FILES names: a choice of drivers that the user's
# environment makes, as `VK_LOADER_DRIVERS_SELECT=*radeon*`, would hide it from the Vulkan loader.
unset VK_LOADER_DRIVERS_SELECT VK_LOADER_DRIVERS_DISABLE

# Whether the part named runs.
runs() { [ "$part" = all ] || [ "$part" = "$1" ]; }

step() { printf '\n==> %s\n' "$*"; }

# The commit that the change starts from: where it left main, and on main itself, the merge before.
before_the_change() {
    local since
    since=$(git merge-base origin/main HEAD) || return
    [ "$since" != "$(git rev-parse HEAD)" ] || since=$(git rev-parse HEAD^1)
    echo "$since"
}

windows=x86_64-pc-windows-msvc
mac=aarch64-apple-darwin
web=wasm32-unknown-unknown
android=aarch64-linux-android

# A private runtime directory keeps the compositors, and the sockets of the tests' programs, apart from
# those of the developer's session; its path stays short, as a socket's is limited to 108 bytes.
runtime=$(mktemp -d)
# The compositors and the input's servers, ended with the script.
started=()
# Ends the web's browser and its driver, which outlive the tests' runner when it is killed. The
# script's directory tells them: the browser keeps its profile there, and writes over its own
# environment, which is all that tells its driver.
end_browser() {
    pkill -KILL -f -- "--user-data-dir=$runtime/" || true
    grep -slzxF "TMPDIR=$runtime" /proc/[0-9]*/environ | cut -d / -f 3 | xargs -r kill -KILL
}
# `kill` fails when a process has already exited; that must not skip the rest of the cleanup.
trap 'kill "${started[@]}" 2>/dev/null || true; end_browser 2>/dev/null || true; rm -rf "$runtime"' EXIT

# `start_yuna`, with `$runtime` and `started` above.
. scripts/yuna.sh
# Serves a person's keys and pointer on the Yuna whose socket the first argument names, through its
# virtual keyboard and pointer, on the socket that the second argument names, which
# `SLIME_COMPOSITOR_INPUT` gives the tests (scripts/compositor-input.py).
serve_input() {
    local pid
    XDG_RUNTIME_DIR=$runtime WAYLAND_DISPLAY=$1 scripts/compositor-input.py serve yuna "$2" \
        >"$runtime/input.log" 2>&1 &
    pid=$!
    started+=("$pid")
    # Longer than the server waits for its devices, 10 s, as scripts/compositors.sh waits.
    for _ in $(seq 200); do
        [ -S "$2" ] && return
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    echo "the input's server did not start:"
    cat "$runtime/input.log"
    exit 1
}

# Serves an input method that a test drives, in the Yuna whose socket is `$1`, on the socket
# `$runtime/method`, which `SLIME_INPUT_METHOD` gives the tests.
serve_method() {
    local pid
    XDG_RUNTIME_DIR=$runtime WAYLAND_DISPLAY=$1 scripts/compositor-input.py method yuna "$runtime/method" \
        >"$runtime/method.log" 2>&1 &
    pid=$!
    started+=("$pid")
    for _ in $(seq 200); do
        [ -S "$runtime/method" ] && return
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    echo "the input method did not start:"
    cat "$runtime/method.log"
    exit 1
}

# The packages that the change not committed yet touches, one a line.
changed_packages() {
    local file directory
    # Without quotes around a name of other letters than ASCII's, which would name no file.
    { git -c core.quotePath=false diff --name-only HEAD
      git -c core.quotePath=false ls-files --others --exclude-standard; } | while read -r file; do
        directory=$(dirname "$file")
        while [ "$directory" != . ] && [ ! -f "$directory/Cargo.toml" ]; do
            directory=$(dirname "$directory")
        done
        # Not those of `references/`, which are no members of the workspace.
        case "$directory" in crates/* | benches | benches/agents) ;; *) continue ;; esac
        sed -n '/^\[package\]/,/^\[/s/^name = "\(.*\)"/\1/p' "$directory/Cargo.toml"
    done | sort -u
}

if [ "$part" = --fast ]; then
    step "Formatting"
    cargo fmt --all --check

    step "Clippy, for Linux"
    CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets --features uwui-desktop/agents,uwui-desktop/testing --locked -- -D warnings

    step "The unit tests of the packages changed since the last commit"
    packages=$(changed_packages)
    if [ -n "$packages" ]; then
        echo "${packages//$'\n'/ }"
        # A library, programs, or both: cargo fails on `--lib` where no package asked has a library.
        mapfile -t targets < <(cargo metadata --no-deps --format-version 1 --locked | python3 -I -c '
import json, sys
changed, kinds = set(sys.argv[1:]), set()
for package in json.load(sys.stdin)["packages"]:
    held = {kind for target in package["targets"] if target["test"] for kind in target["kind"]}
    held = {"--bins" if kind == "bin" else "--lib" for kind in held if kind == "bin" or kind.endswith("lib") or kind == "proc-macro"}
    if package["name"] in changed and held:
        kinds |= held
        print("--package=" + package["name"])
print("\n".join(sorted(kinds)))' $packages)
        if [ -n "${targets[*]}" ]; then
            cargo test --locked "${targets[@]}"
        else
            echo "no library nor program among them"
        fi
    else
        echo "none is changed"
    fi
fi

if runs lint; then
    # `CARGO_BUILD_WARNINGS=deny` makes Cargo's lints errors too, as `-D warnings` does rustc's and
    # clippy's: among them, a `[dependencies]` entry that neither the library nor a program uses, even
    # if an example or a test does, which belongs in dev-dependencies. CONTRIBUTING.md, "Dependencies",
    # says what to do when it is wrong.
    export CARGO_BUILD_WARNINGS=deny
    lint() { cargo clippy --locked "$@" -- -D warnings; }

    step "Formatting"
    cargo fmt --all --check

    step "Clippy"
    lint --workspace --all-targets
    # The desktop host with its channel for agents.
    lint --workspace --all-targets --features uwui-desktop/agents,uwui-desktop/testing
    # `--all-targets` leaves out the test targets marked `test = false`, so they are named here, in a
    # separate command: cargo ignores `--test` when `--all-targets` is given.
    lint -p uwui-desktop --features agents --test rest
    lint -p uwui-windowing --test x11 --test x11_clipboard
    lint -p uwui-agent-bench --test tasks
    # The renderer with each system's interface, as a program of that system builds it: elsewhere than on
    # its system, a feature brings nothing and breaks nothing.
    lint -p uwui-render --features vulkan --all-targets
    lint -p uwui-render --features d3d12 --all-targets
    lint -p uwui-render --features metal --all-targets
    # The desktop host as a program builds it: without its tests, whose dependencies would turn on
    # features that it lacks.
    lint -p uwui-desktop --lib

    step "The judge of X11's messages, a workspace of its own"
    cargo fmt --manifest-path references/x11/Cargo.toml --check
    lint --manifest-path references/x11/Cargo.toml --all-targets
    # Marked `test = false` too: it needs a server.
    lint --manifest-path references/x11/Cargo.toml --test connection

    step "Clippy for Windows (compiles the Windows code paths without a Windows machine)"
    lint --workspace --all-targets --target $windows
    lint --workspace --all-targets --features uwui-desktop/agents,uwui-desktop/testing --target $windows
    lint -p uwui-desktop --features agents --test rest --test windows --target $windows
    lint -p uwui-windowing --test tsf --target $windows
    lint -p uwui-render --features d3d12 --all-targets --target $windows
    lint -p uwui-render --features vulkan,d3d12 --all-targets --target $windows
    lint -p uwui-desktop --lib --target $windows

    step "Clippy for macOS (without a Mac)"
    lint --workspace --all-targets --features uwui-desktop/agents,uwui-desktop/testing --target $mac
    lint -p uwui-desktop --features agents --test macos --target $mac
    lint -p uwui-render --features metal --all-targets --target $mac
    lint -p uwui-render --features vulkan,metal --all-targets --target $mac
    lint -p uwui-desktop --lib --target $mac

    step "Clippy for Android's phones: the core, its meaning for screen readers, and the renderer on Vulkan"
    # What Android's host will stand on (docs/ROADMAP.md, Stage 5); nothing runs there yet.
    lint -p uwui -p uwui-accesskit -p uwui-render --features uwui-render/vulkan --target $android

    step "Rustdoc"
    # With the desktop host's channel for agents, whose items it documents.
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --features uwui-desktop/agents,uwui-desktop/testing --no-deps --locked
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked -p uwui-render --features vulkan
    # And with Direct3D 12, which Windows' build alone holds, and Metal, which macOS's alone does.
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked -p uwui-render --features d3d12 --target $windows
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked -p uwui-render --features metal --target $mac

    step "The core shows no type of another crate but uwui-types"
    # rustdoc's JSON is no promise of stable Rust, which this variable has it write all the same.
    RUSTC_BOOTSTRAP=1 cargo rustdoc --locked -p uwui --lib -- -Zunstable-options --output-format json
    python3 -I scripts/shown.py "${CARGO_TARGET_DIR:-target}/doc/uwui.json" uwui_types

    step "The bridge to screen readers shows no type of AccessKit's"
    # Here, then on Windows and macOS, whose adapters differ, with what the documentation hides, which a
    # program may use too. The core's types that it shows are written where they are defined,
    # `uwui-types`' among them.
    for target in "" $windows $mac; do
        RUSTC_BOOTSTRAP=1 cargo rustdoc --locked -p uwui-accesskit --lib ${target:+--target "$target"} -- \
            -Zunstable-options --output-format json --document-hidden-items
        python3 -I scripts/shown.py "${CARGO_TARGET_DIR:-target}/${target:+$target/}doc/uwui_accesskit.json" uwui uwui_types
    done

    step "What breaks the programs that use the core, since main: a report, which refuses nothing yet"
    # Each milestone of Stage 1 breaks the core's API on purpose, until the old way closes
    # (docs/plan/1.25-the-old-way-closes.md): from then on, a break is refused here. The features whose
    # names begin with `unstable-` are left out.
    since=$(before_the_change)
    status=0
    breaks=$(cargo semver-checks --color never --package uwui --package uwui-types \
        --baseline-rev "$since" --release-type minor 2>&1) || status=$?
    # The places without the paths of this machine.
    breaks=$(sed -E "s|[^ ]*/semver-checks/[^ ]*/crates/|crates/|; s|$PWD/||" <<< "$breaks")
    case $status in
        0) echo "nothing that it finds" ;;
        100) grep -E '^(--- failure|  [A-Za-z]|     Summary)' <<< "$breaks" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}" ;;
        *)
            echo "$breaks"
            echo "cargo semver-checks compared nothing"
            exit 1
            ;;
    esac

    step "Dependencies (licences, advisories, sources)"
    cargo deny --locked check
    cargo deny --locked --manifest-path references/x11/Cargo.toml --config deny.toml check

    step "No kept copy of a family's version changed"
    # A family's kept copy, `families/<family>.<version>.txt`, holds what its version held when it was
    # raised: each one tracked, in the working tree, must hold what it held in the commit that first
    # added it at its path. A slip reverted passes, as does a crate that moves; a kept copy removed is
    # not checked here, but its family's test fails while its version's is missing. The history is read,
    # so a shallow clone, which lacks it, is refused: CI's lint job fetches it whole.
    if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
        echo "a shallow clone holds too little history to check the kept copies: fetch it whole"
        exit 1
    fi
    # Read first, so that a failure of git stops the check rather than passing it.
    kept_copies=$(git ls-files -- ':(glob)crates/*/families/*.[0-9]*.txt')
    [ -n "$kept_copies" ] || { echo "no kept copy is found: the check would pass on any"; exit 1; }
    changed=()
    while IFS= read -r kept_copy; do
        added=$(git log --diff-filter=A --no-renames --reverse --format=%H -- "$kept_copy")
        added=${added%%$'\n'*}
        # A kept copy added in the working tree alone has nothing to be compared with.
        [ -n "$added" ] || continue
        status=0
        git diff --quiet "$added" -- "$kept_copy" || status=$?
        case $status in
            0) ;;
            1) changed+=("$kept_copy, added by $added") ;;
            *) exit "$status" ;;
        esac
    done <<< "$kept_copies"
    if [ "${#changed[@]}" -gt 0 ]; then
        printf '%s\n' "${changed[@]}"
        echo "the kept copies above changed since they were added: a version's kept copy is never"
        echo "edited; restore it, and raise the family's version, whose test writes a new one"
        exit 1
    fi
fi

if runs lint || [ "$part" = --fast ]; then
    step "No file nor function too long, but those listed, which may only shrink"
    python3 -I scripts/lengths.py

    step "No new field in \`Ui\` nor \`Node\` without its reason"
    since=$(before_the_change)
    python3 -I scripts/fields.py "$since"

    step "Each crate says uwui's licences and holds their texts"
    for manifest in crates/*/Cargo.toml benches/Cargo.toml benches/agents/Cargo.toml; do
        grep -q '^license = "MIT OR Apache-2.0"$' "$manifest" || { echo "$manifest does not say MIT OR Apache-2.0"; exit 1; }
    done
    for crate in crates/*/; do
        for file in LICENSE-MIT LICENSE-APACHE; do
            cmp "$file" "$crate$file" || { echo "$crate holds no $file, or another"; exit 1; }
        done
    done

    step "Who depends on whom (docs/ARCHITECTURE.md)"
    # Every edge, on every platform and with every feature, at any depth, tests' too unless a line says
    # otherwise. Each tree searched for what must not be there is read into a variable first, on a line
    # of its own: a failure of cargo then stops the check, where an empty tree would pass it.
    tree() { cargo tree --locked --target "${on:-all}" --prefix none "$@"; }
    whole=(-e normal,build,dev --all-features)
    # `refuse <why> <pattern> <arguments of tree>…`: no line of that tree starts with a crate that the
    # pattern names. `on=<target>` before it reads the tree for that target alone.
    refuse() {
        local why=$1 pattern=$2 found
        shift 2
        found=$(tree "$@")
        [ -n "$found" ] || { echo "cargo tree gave nothing for: $*"; exit 1; }
        if grep -E "^($pattern) " <<< "$found"; then
            echo "$why"
            exit 1
        fi
    }
    workspace=$(tree --workspace "${whole[@]}")
    # Proves that the trees are read as `refuse` reads them.
    grep -q -E '^uwui ' <<< "$workspace" || { echo "cargo tree is not read as this script reads it"; exit 1; }
    refuse "uwui depends on SlimeEngine's crates above" 'slime-[a-z-]+|hunnawood[a-z-]*' \
        --workspace "${whole[@]}"
    refuse "uwui depends on wgpu's crates above: it draws with each system's own graphics interface" \
        'wgpu[a-z-]*' --workspace "${whole[@]}"
    # Nor do its sources, their comments and their documents, but in an ADR's name.
    if git grep -n -i wgpu -- crates benches | sed -E 's|adr/[0-9]{4}-[a-z0-9-]+\.md||g' | grep -i ':.*:.*wgpu'; then
        echo "the lines above name wgpu, which uwui left"
        exit 1
    fi

    # The core runs without a window and without a GPU.
    window_and_gpu='winit|naga|ash|raw-window-handle|wayland-[a-z]+|xkbcommon-dl|x11rb|x11-dl|smithay-client-toolkit|objc2-app-kit|objc2-metal'
    refuse "uwui's core depends on the libraries of windows or of the GPU above: only its hosts and its renderer may" \
        "$window_and_gpu" -p uwui "${whole[@]}"
    # fontique, which finds the system's fonts, takes Windows' bindings; the core itself, none.
    refuse "uwui's core speaks to a system through the crates above" 'windows|windows-sys|windows-core|rustix|libc|objc2[a-z-]*' \
        -p uwui --depth 1 "${whole[@]}"
    # What lays text out is named in one module of the core, so that uwui's own takes its place there.
    if git grep -n -E '\b(parley|fontique)(::| as )|^ *(pub.* )?(use|extern crate) [^"]*\b(parley|fontique)\b' \
        -- '*.rs' ':!crates/uwui/src/text/shaping.rs'; then
        echo "the lines above name the library that lays text out: only crates/uwui/src/text/shaping.rs may"
        exit 1
    fi
    # A component is written as any crate's widget would be, on the core alone, which names none.
    components=$(tree -p uwui-components --depth 1 "${whole[@]}")
    if grep -v -E '^uwui(-components)? ' <<< "$components" | grep -E '^[a-z]'; then
        echo "uwui-components depends on the crates above"
        exit 1
    fi
    refuse "uwui's core depends on uwui-components" 'uwui-components' -p uwui "${whole[@]}"
    # The types that the core shares depend on nothing.
    types=$(tree -p uwui-types "${whole[@]}")
    if grep -v '^uwui-types ' <<< "$types" | grep -E '^[a-z]'; then
        echo "uwui-types depends on the crates above"
        exit 1
    fi
    # Those of X11 neither, and no crate of uwui's holds them yet but the generator's tool, which reads XML.
    messages=$(tree -p uwui-x11 "${whole[@]}")
    if grep -v '^uwui-x11 ' <<< "$messages" | grep -E '^[a-z]'; then
        echo "uwui-x11 depends on the crates above"
        exit 1
    fi
    refuse "a crate of uwui's depends on uwui-x11 or its generator, which no program uses yet" 'uwui-x11(-generator)?' \
        --workspace --exclude uwui-x11 --exclude uwui-x11-generator "${whole[@]}"
    # Yuna builds the contract by which it hosts uwui without uwui, nor a binding to Vulkan.
    contract=$(tree -p uwui-hosting "${whole[@]}")
    if grep -v -E '^uwui-(hosting|types) ' <<< "$contract" | grep -E '^[a-z]'; then
        echo "uwui-hosting depends on the crates above"
        exit 1
    fi
    # The core for agents, and its channel, are linked by a tool without uwui's text and layout.
    refuse "uwui-agent depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent-channel|desktop|kdl|macros|mcp|render|types|windowing)' \
        -p uwui-agent -e normal --all-features
    refuse "uwui-agent-channel depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|desktop|macros|mcp|render|types|windowing)' \
        -p uwui-agent-channel -e normal --all-features
    # Yuna is to use the client of D-Bus without uwui.
    refuse "uwui-dbus depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|kdl|macros|mcp|render|types|windowing|xml)' \
        -p uwui-dbus "${whole[@]}"
    if git grep -n -E '\b(zbus|serde)::' -- crates/uwui-dbus/src ':!crates/uwui-dbus/src/wire.rs'; then
        echo "the lines above of uwui-dbus name what encodes its messages: only wire.rs may"
        exit 1
    fi
    # SlimeEngine's host reads the system's preferences without uwui's interface nor its window.
    refuse "uwui-system-preferences depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|kdl|macros|mcp|render|testing|windowing|xml|x11)' \
        -p uwui-system-preferences "${whole[@]}"
    # A program without uwui's interface nor its window asks the system through these too. What they share knows none of them.
    refuse "uwui-file-dialogs depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|kdl|macros|mcp|render|testing|windowing|xml|x11)' \
        -p uwui-file-dialogs "${whole[@]}"
    refuse "uwui-one-instance depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|file-dialogs|kdl|macros|mcp|notifications|render|testing|tray|windowing|xml|x11)' \
        -p uwui-one-instance "${whole[@]}"
    refuse "uwui-notifications depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|file-dialogs|kdl|macros|mcp|one-instance|render|testing|tray|windowing|xml|x11)' \
        -p uwui-notifications "${whole[@]}"
    refuse "uwui-tray depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|file-dialogs|kdl|macros|mcp|notifications|one-instance|render|testing|windowing|xml|x11)' \
        -p uwui-tray "${whole[@]}"
    refuse "uwui-system depends on the crates of uwui's above" \
        'uwui|uwui-(accesskit|agent|agent-channel|desktop|file-dialogs|kdl|macros|mcp|notifications|one-instance|render|testing|tray|windowing|xml|x11)' \
        -p uwui-system "${whole[@]}"
    # The desktop host's platform layer knows neither the interface nor the GPU, and the host alone is
    # built on it.
    refuse "uwui-windowing depends on uwui's interface or the GPU above: only the host above it may" \
        'uwui|uwui-render|naga|ash' -p uwui-windowing "${whole[@]}"
    # The bench of agents holds programs, which are built on the host as any is.
    refuse "a crate but uwui-desktop depends on uwui-windowing, which is public nowhere, or on the host" \
        'uwui-windowing|uwui-desktop' \
        --workspace --exclude uwui-desktop --exclude uwui-windowing --exclude uwui-agent-bench "${whole[@]}"
    refuse "uwui-testing reaches the GPU by the crates above: its host gives it the pictures" \
        'uwui-render|naga|ash|objc2-metal' -p uwui-testing "${whole[@]}"
    # AccessKit is named in one crate, so that uwui's own bridges to screen readers take its place there
    # alone. The same tree with that crate names it, or the check would pass on any.
    refuse "a crate but uwui-accesskit names AccessKit, whose crates are above" 'accesskit(_[a-z]+)?' \
        --workspace --exclude uwui-accesskit --depth 1 "${whole[@]}"
    grep -q '^accesskit_unix ' <<< "$(tree -p uwui-accesskit --depth 1 "${whole[@]}")" ||
        { echo "uwui-accesskit names no adapter of AccessKit's: the check above would pass on any"; exit 1; }
    # The host speaks no platform itself: its layer does. It calls the GPU's interfaces alone, each
    # within one module of its own: Vulkan by `ash`, Direct3D 12 by `windows`, whose features say which
    # interfaces it names, the GPU's and the events that a wait for it sleeps on, and Metal by Apple's
    # bindings, of the window's view and its layer too.
    host_direct=$(tree -p uwui-desktop -e normal --depth 1)
    if grep -E '^(wayland-client|wayland-backend|wayland-protocols|wayland-sys|xkbcommon-dl|rustix|ctrlc|x11rb|windows-core|windows-sys|objc2|objc2-[a-z-]+) ' \
        <<< "$host_direct" \
        | grep -v -E '^objc2(-app-kit|-core-foundation|-core-graphics|-foundation|-metal|-quartz-core)? '; then
        echo "uwui-desktop speaks a platform through the crates above: only its layer may"
        exit 1
    fi
    host_features=$(cargo tree --locked -p uwui-desktop -e normal,features --target $windows --all-features \
        --depth 1 --prefix none)
    if grep '^windows feature ' <<< "$host_features" |
        grep -v -E '"(std|Win32_(Foundation|Graphics_(Direct3D|Direct3D12|Dxgi|Dxgi_Common)|Security|System_Threading))"'; then
        echo "uwui-desktop speaks to Windows through the features above: only its layer may, but for the GPU"
        exit 1
    fi
    for module in 'ash:vulkan' 'windows:direct3d' 'objc2[a-z_]*:metal'; do
        if git grep -n -E "(^|[^a-z0-9_:])${module%:*}::" -- crates/uwui-desktop/src \
            ":!crates/uwui-desktop/src/gpu/${module#*:}.rs" ":!crates/uwui-desktop/src/gpu/${module#*:}/"; then
            echo "the lines above of uwui-desktop call the GPU's bindings: only gpu/${module#*:} may"
            exit 1
        fi
    done

    step "What enters no program on uwui"
    # naga, which turns the canvas's shader into the forms that the interfaces read, is built for
    # Vulkan's alone, the others being kept compiled, and for the tests.
    refuse "a program on uwui holds the compiler of shaders above" 'naga(-types)?' \
        --workspace -e normal --all-features
    refuse "uwui-render builds the compiler of shaders above for shaders that are kept compiled" 'naga(-types)?' \
        -p uwui-render -e normal,build --features d3d12,metal,webgpu
    for target in $windows $mac x86_64-apple-darwin; do
        on=$target refuse "uwui-desktop builds the compiler of shaders above for $target, whose shaders are kept compiled" \
            'naga(-types)?' -p uwui-desktop -e normal,build --all-features
    done
    # An MCP server is a program of its own: rmcp is under Apache-2.0 alone. The library is where the
    # trees look for it, or they would pass on any.
    refuse "an application on uwui holds the crates of an MCP server above" 'uwui-mcp|rmcp' \
        -p uwui-desktop -e normal --all-features
    grep -q '^rmcp ' <<< "$(tree -p uwui-mcp -e normal)" || { echo "uwui-mcp holds no rmcp: the check above would pass on any"; exit 1; }
    # The driver of tests is for the tests: the same tree with the feature `testing` holds it.
    refuse "an application on uwui without the feature \`testing\` holds the crates above" 'uwui-testing' \
        -p uwui-desktop -e normal --features agents
    grep -q '^uwui-testing ' <<< "$(tree -p uwui-desktop -e normal --features testing)" ||
        { echo "uwui-desktop with \`testing\` holds no driver of tests: the check above would pass on any"; exit 1; }
    # An application that did not ask for agents holds nothing of theirs. The same tree with the
    # feature `agents` holds it, or the check would pass on any.
    refuse "an application on uwui without the feature \`agents\` holds the crates above" \
        'uwui-agent|uwui-agent-channel' -p uwui-desktop -e normal
    grep -q '^uwui-agent-channel ' <<< "$(tree -p uwui-desktop -e normal --features agents)" ||
        { echo "uwui-desktop with \`agents\` holds no channel: the check above would pass on any"; exit 1; }

    step "Nobody here opens uwui-render's door to SlimeEngine, its feature \`parts\`"
    # What it opens is no contract, and goes once the engine draws by itself. No manifest turns it on, by
    # its name alone or after the name of a dependency, itself optional or not. The last search is for an
    # import that names the module on a line of its own, or under another name.
    if git grep -n -E "[\"']([A-Za-z0-9_-]+\??/)?parts[\"']" -- '*Cargo.toml' ||
        git grep -n -E 'uwui_render.*\bparts\b' -- '*.rs' ':!crates/uwui-render/' ||
        git grep -n -E -e '\bparts(::| as\b)' --and --not -e '\bparts as ([iuf][0-9]+|[iu]size)\b' \
            -- '*.rs' ':!crates/uwui-render/'; then
        echo "the lines above open uwui-render's feature \`parts\`"
        exit 1
    fi
fi

if runs headless; then
    step "Build"
    cargo build --workspace --all-targets --features uwui-desktop/agents,uwui-desktop/testing --locked

    step "Tests (the GPU's on lavapipe, the Vulkan driver that renders on the CPU, as in CI)"
    # The channel for agents listens in the user's runtime folder: the tests' programs listen in the
    # script's own, which CI's runners may lack, and which keeps their sockets apart from the
    # developer's. With Vulkan's validation layer, any message of which fails a test.
    XDG_RUNTIME_DIR="$runtime" VK_ADD_LAYER_PATH="$SLIME_VULKAN_LAYERS" VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" \
        cargo test --workspace --features uwui-desktop/agents,uwui-desktop/testing --locked
    # The canvas and the display lists as a program on Vulkan builds them, without what the workspace's
    # other crates turn on; and the shader kept for Metal is still what naga writes: the one check of
    # that path that needs no Mac.
    VK_ADD_LAYER_PATH="$SLIME_VULKAN_LAYERS" VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" \
        cargo test --locked -p uwui-render --features vulkan
    cargo test --locked -p uwui-render --features metal --test shader_metal

    step "X11's messages beside x11rb's"
    cargo test --locked --manifest-path references/x11/Cargo.toml

    # A clock set is the one way short of a suspend to make the kernel cancel the notice of a resume,
    # and it needs root: CI's throwaway runners alone run it, never a person's machine. It fails unless
    # the test ran, since a filter that matches no test passes; and on GitHub, wherever this step lies,
    # unless it was asked, so that a workflow reshaped cannot skip it in silence.
    if [ "${UWUI_TEST_SETS_CLOCK:-}" = 1 ]; then
        step "The kernel's notice of a resume, from the clock set to now through sudo (CI alone)"
        clock_test=wait::tests::a_clock_set_ends_the_wait_and_leaves_the_notice_watching
        cargo test --locked --workspace --features uwui-desktop/agents,uwui-desktop/testing --lib -- --ignored --exact "$clock_test" 2>&1 |
            tee "$runtime/clock-set.log"
        if [ "$(grep -cxF "test $clock_test ... ok" "$runtime/clock-set.log")" != 1 ]; then
            echo "the kernel's notice of a resume: its test did not run once and pass" >&2
            exit 1
        fi
    elif [ "${GITHUB_ACTIONS:-}" = true ]; then
        echo "check.sh $part runs on GitHub without UWUI_TEST_SETS_CLOCK=1: the kernel's notice of a resume would go untested" >&2
        exit 1
    fi

    step "The benchmarks' counters"
    # Each scenario that gives counters runs once: they must equal those that benches/counters.txt
    # records, and their ratios keep within their targets.
    cargo run --locked -p uwui-benches -- --counters

    step "The bench of the agents: its hidden tests pass on its answers, and fail on wrong ones"
    scripts/agent-bench.py check
fi

if runs windowed; then
    step "The desktop host's example in headless Wayland compositors (Yuna), drawn with lavapipe"
    # Built first, with the features of the runs below, so that `timeout` bounds the runs alone.
    cargo build --locked -p uwui-desktop --features agents --example application --example blank
    cargo test --locked --no-run -p uwui-desktop --features agents --test rest
    # On its own Yuna, given a person's keys and pointer, at 1920 by 1080 and a scale of 1, the output that
    # scripts/compositor-input.py counts in: every test of crates/uwui-desktop/tests/rest.rs, which says
    # what each checks. One at a time: each test of rest watches a window alone in its compositor. Any
    # message of Vulkan's validation layer fails them.
    start_yuna yuna_input 1920x1080@60,1
    serve_input "$yuna_input" "$runtime/input"
    in_yuna() { # <bound, in seconds> <the tests>...
        env -u DISPLAY XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$yuna_input" VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" \
            VK_ADD_LAYER_PATH="$SLIME_VULKAN_LAYERS" SLIME_COMPOSITOR_INPUT="$runtime/input" UWUI_TEST_SETS_SCALE=1 \
            timeout -k 10 "$1" cargo test --locked -p uwui-desktop --features agents --test rest -- --test-threads=1 "${@:2}" ||
            { cat "$runtime/yuna_input.log"; exit 1; }
    }
    in_yuna 300 --skip _icon_
    # The icon in the tray, which waits for a bar that does not come back.
    in_yuna 90 _icon_
    # The same example written in through an input method. Yuna gives its method to an agent alone:
    # scripts/compositor-input.py drives it as one. The series does the same in sway and KWin.
    serve_method "$yuna_input"
    env -u DISPLAY XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$yuna_input" \
        VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" VK_ADD_LAYER_PATH="$SLIME_VULKAN_LAYERS" \
        SLIME_SERIES=yuna SLIME_INPUT_METHOD="$runtime/method" \
        timeout -k 10 60 cargo test --locked -p uwui-desktop --features agents --test rest -- --test-threads=1 --exact \
        an_input_method_writes_in_a_field a_composition_left_is_kept_and_nothing_of_it_comes_late \
        a_field_that_takes_text_rests ||
        { cat "$runtime/method.log" "$runtime/yuna_input.log"; exit 1; }
    # The same example read and used as a screen reader does, through AT-SPI, on a private D-Bus
    # (scripts/screen-reader-check.sh).
    env -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$yuna_input" \
        VK_DRIVER_FILES="$SLIME_LAVAPIPE_ICD" timeout -k 10 180 scripts/screen-reader-check.sh \
        target/debug/examples/application ||
        { cat "$runtime/yuna_input.log"; exit 1; }

    step "X11's connection beside x11rb's, each on an Xwayland of its own in a headless Yuna"
    cargo test --locked --no-run --manifest-path references/x11/Cargo.toml --test connection
    start_yuna yuna_x11 1920x1080@60,1
    env -u DISPLAY XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$yuna_x11" \
        timeout -k 10 120 cargo test --locked --manifest-path references/x11/Cargo.toml --test connection ||
        { cat "$runtime/yuna_x11.log"; exit 1; }
fi

if runs web; then
    step "The core, compiled for the web, its tests of tasks among it"
    CARGO_BUILD_WARNINGS=deny cargo clippy --locked -p uwui --lib --test web --target $web -- -D warnings

    step "The renderer on WebGPU, compiled for the web, and for Linux, where it adds nothing"
    CARGO_BUILD_WARNINGS=deny cargo clippy --locked -p uwui-render --features webgpu --all-targets --target $web -- -D warnings
    CARGO_BUILD_WARNINGS=deny cargo clippy --locked -p uwui-render --features webgpu --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked -p uwui-render --features webgpu --target $web
    # It reaches WebGPU through a module of JavaScript of its own: web-sys, whose WebGPU changes with
    # its versions, is not downloaded with a page. The tree is read first, so that a failure of cargo
    # stops the check rather than passing it.
    web_tree=$(cargo tree --locked -p uwui-render --features webgpu -e normal --target $web --prefix none)
    if grep '^web-sys ' <<< "$web_tree"; then
        echo "uwui-render depends on web-sys on the web"
        exit 1
    fi

    step "The core's tasks, and the renderer on its WebGPU on the CPU, SwiftShader, in Chromium without a screen"
    # The browser is in a shell of its own (flake.nix), which this enters unless it runs there.
    web_shell=()
    [ -n "${SLIME_WEB:-}" ] || web_shell=(nix develop --no-update-lock-file .#web --command)
    # The browser writes its settings and its caches in the script's folder, never in the person's.
    mkdir "$runtime/browser"
    "${web_shell[@]}" env -u WAYLAND_DISPLAY -u DISPLAY \
        -u XDG_CONFIG_HOME -u XDG_CACHE_HOME -u XDG_DATA_HOME -u XDG_STATE_HOME \
        HOME="$runtime/browser" TMPDIR="$runtime" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" \
        sh -c "cargo test --locked -p uwui --target $web --test web &&
            cargo test --locked -p uwui-render --features webgpu --target $web --test canvas_webgpu --test drawing_webgpu"
fi

if runs lint || [ "$part" = docs ] || [ "$part" = --fast ]; then
    step "Documentation links"
    # Tracked and new, non-ignored Markdown files. External links are not checked: they fail for
    # reasons unrelated to the change being checked. One removed in the working tree alone is still
    # listed: it is not checked.
    mapfile -t markdown < <(git ls-files --cached --others --exclude-standard '*.md' |
        while read -r file; do [ ! -f "$file" ] || echo "$file"; done)
    lychee --offline --include-fragments --no-progress "${markdown[@]}"

    step "The pages of rules, the platforms' page, and the length of what every session reads"
    python3 -I scripts/rules.py
    python3 -I scripts/platforms.py

    step "The tests that the scripts and the workflows ask for by their names are there"
    python3 -I scripts/named_tests.py

    step "The scripts: their syntax, and their tests"
    for script in scripts/*.sh; do
        bash -n "$script"
    done
    python3 -I -c 'import ast, sys; [ast.parse(open(f).read(), f) for f in sys.argv[1:]]' scripts/*.py
    python3 -I -B -m unittest discover --start-directory scripts --pattern "test_*.py"
fi

case "$part" in
    all) step "All checks passed" ;;
    --fast)
        step "The quick checks passed. Left out: clippy for Windows, macOS, Android and the web, for each feature of uwui-render alone and for the tests marked \`test = false\`, rustdoc, cargo deny, the families' kept copies, the integration tests and those in the documentation, the unit tests of the packages not changed, and all that the parts headless, windowed and web run. Before a merge: scripts/check.sh"
        ;;
    *) step "The checks of the part $part passed" ;;
esac
