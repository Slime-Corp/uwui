#!/usr/bin/env bash
# Measures what a program on uwui compiles: the crates that it builds, its build time from nothing and
# after a change of its own code, in debug, in release and as it ships, and the size of its binary. The
# program is the desktop host's example, `application`, built in a package of its own, out of the
# workspace, as a person's own program is, so that the tests' dependencies do not count: it depends only
# on what the example uses. Its lock file and its profiles are the workspace's, so that it builds the
# same versions the same way. It says too whether it compiles the compiler of shaders, which Linux alone
# needs, and what serves agents.
#
#     scripts/uwui-program.sh [--features agents]
#
# `--features agents` builds the channel for agents in, which a program holds only if it asks. Every
# build runs from an empty directory of its own under `target/uwui-program`, with every core of the
# machine, or `CARGO_BUILD_JOBS`: run it in the development shell, on a machine at rest. It writes the
# load that it found: above a core or so, other work slowed the builds, and they are to be timed again.
set -euo pipefail
# A build that fails inside `$(…)` stops the script.
shopt -s inherit_errexit
cd "$(dirname "$0")/.."
root=$PWD

features=
while [ $# -gt 0 ]; do
    case $1 in
        --features)
            features=${2?--features needs a list}
            shift
            ;;
        *)
            echo "usage: scripts/uwui-program.sh [--features agents]" >&2
            exit 2
            ;;
    esac
    shift
done

work=$root/target/uwui-program
rm -rf "$work"
# The example reads the look of uwui's tests three directories above its own: `uwui/tests/look` lies
# there beside the package.
mkdir -p "$work/program/src" "$work/uwui/tests"
cp crates/uwui-desktop/examples/application.rs "$work/program/src/main.rs"
cp -r crates/uwui-desktop/examples/application "$work/program/src/"
cp -r crates/uwui/tests/look "$work/uwui/tests/"
cp Cargo.lock "$work/program/"
features_list=$(printf '%s' "$features" | sed 's/[^,][^,]*/"&"/g')
cat >"$work/program/Cargo.toml" <<EOF
[package]
name = "uwui-program"
version = "0.0.0"
edition = "2024"
publish = false

[features]
agents = ["uwui-desktop/agents"]

[dependencies]
uwui = { path = "$root/crates/uwui" }
uwui-desktop = { path = "$root/crates/uwui-desktop" }
$(grep -E '^tracing = ' "$root/Cargo.toml")

# Out of the workspace, which holds the directory.
[workspace]

EOF
# The workspace's profiles, which a package outside it does not inherit.
sed -n '/^\[profile\./,/^$/p' "$root/Cargo.toml" | grep -v '^#' >>"$work/program/Cargo.toml"
cd "$work/program"
# The workspace's lock, adjusted for this package alone, offline: no version changes.
cargo metadata --offline --format-version 1 >/dev/null

# The package itself is not counted.
crates=$(cargo tree --offline -e normal,build --prefix none --format '{p}' --features "$features" |
    sed 's/ (.*//; s/ (\*)//' | sort -u | grep -v '^uwui-program ')
echo "features: ${features:-none}"
echo "crates compiled: $(printf '%s\n' "$crates" | wc -l)"
echo "  of uwui's: $(printf '%s\n' "$crates" | grep -c -E '^uwui')"
for crate in naga uwui-agent-channel uwui-mcp; do
    printf '  %s: ' "$crate"
    printf '%s\n' "$crates" | grep -q "^$crate " && echo compiled || echo "not compiled"
done
# uwui's crates are members of the workspace, which `[profile.dev.package."*"]` leaves unoptimised;
# here they are not, and would be optimised with the dependencies.
for crate in $(printf '%s\n' "$crates" | grep -E '^uwui' | cut -d' ' -f1); do
    printf '\n[profile.dev.package.%s]\nopt-level = 0\n' "$crate" >>Cargo.toml
done

seconds() { python3 -I -c 'import sys, time; print(f"{time.monotonic():.3f}")'; }
build() {
    local start end
    start=$(seconds)
    cargo build --offline --quiet --features "$features" "$@"
    end=$(seconds)
    python3 -I -c "print(f'{$end - $start:.1f} s')"
}
echo "load before: $(cut -d' ' -f1 /proc/loadavg), of $(nproc) cores; jobs: ${CARGO_BUILD_JOBS:-all}"
for profile in dev release shipping; do
    rm -rf target
    time=$(build --profile "$profile")
    echo "$profile, from nothing: $time"
    touch src/main.rs
    time=$(build --profile "$profile")
    echo "$profile, after a change of its own code: $time"
    [ "$profile" != dev ] || continue
    binary=target/$profile/uwui-program
    strip -o target/stripped "$binary"
    echo "$profile binary: $(stat -c %s "$binary") bytes, stripped: $(stat -c %s target/stripped)"
done
