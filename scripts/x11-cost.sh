#!/usr/bin/env bash
# What a message of X11's costs through uwui-x11, beside x11rb: `references/x11/examples/cost.rs`, whose server is
# played in memory. The machine must be at rest for the times alone; the rest hardly changes from a run to the next, but
# for uwui-x11's instructions, which move by some 25 with the folder that it is built in.
#
#   nix shell --inputs-from . nixpkgs#valgrind -c nix develop -c scripts/x11-cost.sh
#
# For each case, of a server alone, of uwui-x11 and of x11rb: the instructions of a message, the blocks and the bytes
# that it takes from the heap, the most that the heap held at once, and the nanoseconds of a message, the median of 21
# runs and their range; then how many times a message waited for the stream, wrote to it and read from it. The server's
# part is in the two others; what it holds alone says nothing, and is left out.
set -euo pipefail
shopt -s inherit_errexit
cd "$(dirname "$0")/.."

cargo build -q --release --locked --manifest-path references/x11/Cargo.toml --example cost
cost=${CARGO_TARGET_DIR:-references/x11/target}/release/examples/cost

# The C library copies much at once by one instruction, `rep movsb`, which valgrind counts once for each byte: a library
# that copies by large pieces would seem to cost ten times more. This has it copy by its loops, which are counted alike.
export GLIBC_TUNABLES=glibc.cpu.x86_rep_movsb_threshold=0x10000000:glibc.cpu.x86_rep_stosb_threshold=0x10000000

# <tool> <what its line begins with> <column of the figure> <arguments of the program>
count() {
    local tool=$1 line=$2 column=$3
    shift 3
    valgrind "--tool=$tool" "--$tool-out-file=/dev/null" "$cost" "$@" 2>&1 |
        awk -v line="$line" -v column="$column" '
            index($0, line) { gsub(",", ""); print $column; found = 1 }
            END { if (!found) { print "x11-cost: valgrind gave no \"" line "\"" > "/dev/stderr"; exit 1 } }'
}

# What one message more adds: the program's start is in both runs.
each() {
    local once twice
    once=$(count "$1" "$2" "$3" "$4" "$5" "$6")
    twice=$(count "$1" "$2" "$3" "$4" "$5" $(($6 * 2)))
    awk -v once="$once" -v twice="$twice" -v messages="$6" 'BEGIN { printf "%.1f", (twice - once) / messages }'
}

row='%-10s %-7s %13s %7s %10s %10s   %-22s %s\n'
# shellcheck disable=SC2059 # The one format of every row.
printf "$row" case who instructions blocks bytes 'most held' 'ns (range)' 'waits writes reads'
for case in orders events questions answers property; do
    messages=6400
    [ "$case" = property ] && messages=320
    declare -A runs=()
    # In turn, so that what changes meanwhile changes all three.
    for _ in $(seq 21); do
        for who in server ours theirs; do
            runs[$who]+="$(env -u GLIBC_TUNABLES "$cost" "$who" "$case" $((messages * 100)))"$'\n'
        done
    done
    for who in server ours theirs; do
        instructions=$(each cachegrind 'I refs:' 4 "$who" "$case" "$messages")
        blocks=$(each dhat 'Total:' 6 "$who" "$case" "$messages")
        bytes=$(each dhat 'Total:' 3 "$who" "$case" "$messages")
        held=-
        [ "$who" = server ] || held=$(count dhat 'At t-gmax:' 4 "$who" "$case" "$messages")
        times=$(printf %s "${runs[$who]}" | sort -n |
            awk '{ at[NR] = $1 } END { print at[(NR + 1) / 2] " (" at[1] "-" at[NR] ")" }')
        calls=$(printf %s "${runs[$who]}" | awk 'NR == 1 { print $2, $3, $4 }')
        # shellcheck disable=SC2059
        printf "$row" "$case" "$who" "$instructions" "$blocks" "$bytes" "$held" "$times" "$calls"
    done
done
