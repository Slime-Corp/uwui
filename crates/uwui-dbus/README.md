# uwui-dbus

uwui's client of [D-Bus](https://dbus.freedesktop.org/doc/dbus-specification.html), by which a program of a
Linux desktop speaks to the others and to the system: the person's preferences, notifications, screen readers,
the power. `uwui-system-preferences` reads the desktop's settings through it; Yuna, the owner's compositor, is to use it
too. On other systems than Linux, the crate is empty.

It began as Yuna's client, written by the same author, who gives it here under uwui's licences too
([why it is a crate alone](../../docs/rules/independence.md)).

## Role

- `Address` says where a bus listens: the session's, the system's, or a socket of one's own.
- `Connection` sends and receives through it. It never waits, has no thread and no timer: its owner watches its
  socket in the loop that it has already, and nothing runs while the bus is quiet.
- `Message` is a call, a reply, an error or a signal, with who sent it, as the bus says. `Body` and
  `Message::body` write and read its arguments as types of Rust, whose signature follows from them; `Variant` holds
  a value that says its own type.
- `Descriptors::Accepted` takes the file descriptors that a message brings, as logind's do, each with its own
  message; `Descriptors::Refused` has the system close them. It sends none.

The crate's rustdoc holds each item's contract, with an example, and the bounds: what comes from a bus is not
trusted. The rules that a change must respect are on [their page](../../docs/rules/dbus.md).

## Dependencies

- `zbus`, its `wire` module alone, which encodes and decodes; `serde`, through which it is called. `src/wire.rs`
  alone names them, until uwui writes the encoding.
- `rustix`, the socket. `thiserror` and `tracing`, as uwui's other crates.

## What it must not do

- Depend on another crate of uwui's, or show a type of `zbus` or `serde`.
- Wait, start a thread, or wake a program for nothing.
- Know what a service of the desktop means, or start a bus: its users do. It only reads the address where one listens.

## Tests

- `src/tests/bus.rs` runs it against a real `dbus-daemon`, which each test starts for itself, never the person's bus.
- `streams.rs` and `descriptors.rs` play a bus that is slow, hostile, full or gone.
- `messages.rs`, `names.rs`, `values.rs` and `addresses.rs` check what is written and read.
- `hostile.rs` damages messages, streams and addresses, reads random messages from a seed printed on failure, which
  `UWUI_DBUS_SEED` replays, and runs the seeds of the fuzz targets, `dbus_message` and `dbus_stream`, in
  [`fuzz/`](../../fuzz/Cargo.toml): `nix develop .#fuzz -c scripts/fuzz.sh`.
