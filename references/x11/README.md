# The judge of uwui-x11

[x11rb](https://crates.io/crates/x11rb-protocol) reads and writes the same messages as [`uwui-x11`](../../crates/uwui-x11/README.md), on
random values: the bytes and the values must be the same. Then each opens a connection to an Xwayland of its own and makes the same
requests: the ids, the answers, the events and the errors must be the same. A workspace of its own, with its own `Cargo.lock`, so that no program on uwui
holds x11rb because of it ([why](../../docs/rules/independence.md#the-proof)). `scripts/check.sh` runs it, the connection in its part `windowed`.

```sh
cargo test --manifest-path references/x11/Cargo.toml
UWUI_X11_SEED=<seed> cargo test --manifest-path references/x11/Cargo.toml   # replay the values of a failure, from the seed it printed
cargo test --manifest-path references/x11/Cargo.toml --test connection   # in a headless compositor, which WAYLAND_DISPLAY names
```

## The messages

- `tests/messages/theirs.rs` gives what x11rb has uwui-x11's names, and `pairs.rs` compares the types member by member. A message, a member,
  a number or an error of uwui-x11's that is not there does not build, nor a member that x11rb alone has; an event fails the tests.
- A list that claims more elements than there are bytes is given to uwui-x11 alone where its count has 4 bytes: x11rb reserves what is
  claimed before it reads it, and the program ends where the system refuses.
- So are compared each request's answer, or that it has none, and each extension's name and version.
- The bytes read are laid out by hand from the protocol's specification, in `crates/uwui-x11/tests/common/shapes.rs`, by neither of the two.
- `tests/messages/differences.rs` holds where the two differ on purpose, and why.

## The connection

- `tests/connection/twins.rs` holds two servers, which start alike and are given the same requests in the same order, one through each
  library, with another program beside, the same code on both. It compares x11rb's raw packets, read by uwui-x11's types, and leaves out
  the times, and the notice that the keyboard changed, which comes when the server likes.
- Where the two differ on purpose: uwui-x11 asks for the extensions and their versions as it opens, x11rb when the program does; and a
  `KeymapNotify` that a client made up makes x11rb lose its place among the answers, so uwui-x11 alone is given it.

## What a message costs

`examples/cost.rs` gives both libraries the same bytes, from a server that it plays in memory, and `scripts/x11-cost.sh` counts the
instructions, the memory and the time of a message.

On 2026-12-30, `uwui-x11` at `455ec8c` and x11rb 0.14.0, in release, on a Ryzen 7 7800X3D, by Valgrind 3.28 in a shell that has it, `nix shell --inputs-from . nixpkgs#valgrind -c nix develop -c scripts/x11-cost.sh`.
Each figure is of one message, the server's own part taken away, the time the median of 21 runs:

| | Instructions: uwui-x11 / x11rb | Time | Taken from the heap |
|---|---|---|---|
| An order, `ConfigureWindow`, 64 sent at once, then an event read | 373 / 1,508 | 18 / 81 ns | nothing / 38 bytes in 3 blocks |
| An event, `ConfigureNotify`, 64 come at once | 431 / 858 | 37 / 55 ns | nothing / 79 bytes in 1.1 |
| A question, `InternAtom`, and its answer, one at a time | 792 / 2,120 | 41 / 439 ns | nothing / 136 bytes in 3 |
| The same, 64 at once | 566 / 1,804 | 29 / 98 ns | nothing / 87 bytes in 2.1 |
| A property of 64 KiB, asked and read | 11,053 / 12,748 | 0.8 / 2.3 µs | 197 KB in 2 / 131 KB in 5 |

The most that the heap held at once, the server's bytes and a buffer of 4 KiB to read the stream among it: 5 to 11 KB with `uwui-x11`, 22 to 33 KB with x11rb, which keeps a buffer of 16 KiB to write; 202 and 218 KB
for the property.

The calls to the stream, which a real one makes calls to the system, and which no figure above holds:

| | uwui-x11 | x11rb |
|---|---|---|
| 64 orders, then an event read | 1 write, 2 reads | 65 waits, 1 write, 2 reads |
| 64 events | 2 reads | 2 reads |
| A question and its answer | 1 write, 2 reads | 3 waits, 1 write, 2 reads |
| 64 questions at once | 1 write, 2 reads | 66 waits, 1 write, 2 reads |
| The property | 1 write, 18 reads | 3 waits, 1 write, 3 reads |

- For orders, events and questions, `uwui-x11` takes half to a quarter of the instructions, less time, and nothing from the heap.
- For a long property, the instructions are about equal. Valgrind counts the C library's large copies as loops; with the library as it is, the processor itself counted 7,894 for `uwui-x11` and 7,690 for x11rb. The queue of `uwui-x11` grows from 64 to 128 KiB to hold the answer, then gives the half back,
  which Valgrind counts as a second block: the memory that is new is 131 KB, x11rb's, and the next long property takes it again. Not mended: a window manager is to read a property in pieces.
- x11rb waits for the stream before each request, even one that only goes into its buffer. The caller of `uwui-x11` waits for it itself, for an answer or to write when the stream is full, which the
  program measured does not show. To sleep until an event comes, the program waits by itself with both. A long property costs `uwui-x11` more reads, by its caller's buffer of 4 KiB.
- x11rb's times hold a call to the system at each reading, `futex`, to wake its other threads: one for each question asked alone and each property, one for 64 messages elsewhere. It is probably much of the 439 ns; it was not measured apart.
- x11rb does more for it: it may be called from several threads, passes file descriptors, and keeps an answer until someone asks for it, which `uwui-x11` leaves to its caller.
- What Yuna would gain as a whole was not measured.

x11rb stays at the version that Yuna runs.
