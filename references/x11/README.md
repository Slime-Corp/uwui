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
instructions, the memory and the time of a message. The [figures](../../docs/measurements.md#a-message-of-x11s-beside-x11rbs-2026-12-30).

x11rb stays at the version that Yuna runs.
