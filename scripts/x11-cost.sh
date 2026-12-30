#!/usr/bin/env bash
# What a message of X11's costs through uwui-x11, beside x11rb: `references/x11/examples/cost.rs`, whose server is
# played in memory. The machine must be at rest for the times alone; the rest is the same at each run.
#
#   nix shell --inputs-from . nixpkgs#valgrind -c nix develop -c scripts/x11-cost.sh
#
# For each case, of a server alone, of uwui-x11 and of x11rb: the instructions of a message, the blocks and the bytes
# that it takes from the heap, the most that the heap held at once, and the nanoseconds of a message, the median of 21
# runs and their range. The server's part is in the two others; what it holds alone says nothing, and is left out.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -q --release --locked --manifest-path references/x11/Cargo.toml --example cost
cost=references/x11/target/release/examples/cost

# <tool> <what its line begins with> <column of the figure> <arguments of the program>
count() {
    local tool=$1 line=$2 column=$3
    shift 3
    valgrind "--tool=$tool" "--$tool-out-file=/dev/null" "$cost" "$@" 2>&1 |
        awk -v line="$line" -v column="$column" 'index($0, line) { gsub(",", ""); print $column }'
}

# What one message more adds: the program's start is in both runs.
each() {
    local once twice
    once=$(count "$1" "$2" "$3" "$4" "$5" "$6")
    twice=$(count "$1" "$2" "$3" "$4" "$5" $(($6 * 2)))
    awk -v once="$once" -v twice="$twice" -v messages="$6" 'BEGIN { printf "%.1f", (twice - once) / messages }'
}

printf '%-10s %-7s %13s %7s %10s %10s   %s\n' case who instructions blocks bytes 'most held' 'ns (range)'
for case in orders events questions answers property; do
    messages=6400
    [ "$case" = property ] && messages=320
    declare -A times=()
    # In turn, so that what changes meanwhile changes all three.
    for _ in $(seq 21); do
        for who in server ours theirs; do
            times[$who]+="$("$cost" "$who" "$case" $((messages * 100)))"$'\n'
        done
    done
    for who in server ours theirs; do
        held=-
        [ "$who" = server ] || held=$(count dhat 'At t-gmax:' 4 "$who" "$case" "$messages")
        printf '%-10s %-7s %13s %7s %10s %10s   %s\n' "$case" "$who" \
            "$(each cachegrind 'I refs:' 4 "$who" "$case" "$messages")" \
            "$(each dhat 'Total:' 6 "$who" "$case" "$messages")" \
            "$(each dhat 'Total:' 3 "$who" "$case" "$messages")" \
            "$held" \
            "$(printf %s "${times[$who]}" | sort -n | awk '{ at[NR] = $1 } END { print at[(NR + 1) / 2] " (" at[1] "-" at[NR] ")" }')"
    done
done
