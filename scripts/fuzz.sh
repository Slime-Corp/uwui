#!/usr/bin/env bash
# Runs the fuzz targets of fuzz/, or those named, each for as many seconds as asked, 60 by default:
#
#   nix develop .#fuzz -c scripts/fuzz.sh [seconds [target...]]
#
# A target starts from its seeds (fuzz/seeds/) and keeps what it finds of new under fuzz/target/, so
# that a second run goes on from the first. One that crashes stops the script: libFuzzer names the
# input's file, under fuzz/artifacts/. That input then joins the seeds, which `cargo test` runs, with
# the fix.
set -euo pipefail
cd "$(dirname "$0")/.."

: "${UWUI_FUZZ:?run this script inside the fuzz shell: nix develop .#fuzz -c scripts/fuzz.sh}"
seconds="${1:-60}"

# On a line of its own: a failure inside the loop's words would pass for no target.
targets="${*:2}"
: "${targets:=$(cargo fuzz list)}"
: "${targets:?fuzz/ has no target}"
for target in $targets; do
    printf '\n==> %s, %s s\n' "$target" "$seconds"
    found="fuzz/target/corpus/$target"
    mkdir -p "$found"
    # 8 KiB: longer than what programs send but a long list, which says nothing more. 10 s and 1 GiB: an
    # input takes milliseconds, and its size bounds its memory; but other work may hold the machine
    # for seconds.
    cargo fuzz run "$target" "$found" "fuzz/seeds/$target" -- \
        -max_total_time="$seconds" -print_final_stats=1 -max_len=8192 -timeout=10 -rss_limit_mb=1024
done
