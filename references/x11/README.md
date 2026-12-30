# The judge of uwui-x11

[x11rb](https://crates.io/crates/x11rb-protocol) reads and writes the same messages as [`uwui-x11`](../../crates/uwui-x11/README.md), on
random values: the bytes and the values must be the same. A workspace of its own, with its own `Cargo.lock`, so that no program on uwui
holds x11rb because of it ([why](../../docs/rules/independence.md#the-proof)). `scripts/check.sh` runs it.

```sh
cargo test --manifest-path references/x11/Cargo.toml
UWUI_X11_SEED=<seed> cargo test --manifest-path references/x11/Cargo.toml   # replay the values of a failure, from the seed it printed
```

- `tests/messages/theirs.rs` gives x11rb's types uwui-x11's names, and `pairs.rs` compares them member by member. A message or a member
  that either side has and that is not named there does not build.
- The bytes read are laid out by hand from the protocol's specification, in `crates/uwui-x11/tests/common/shapes.rs`, by neither of the two.
- `tests/messages/differences.rs` holds where the two differ on purpose, and why.
- x11rb-protocol stays at the version that Yuna runs.
