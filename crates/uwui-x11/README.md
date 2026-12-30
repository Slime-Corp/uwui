# uwui-x11

X11's messages, a client's side, by code of uwui's own: first for the window manager of Yuna, the owner's compositor, then
for uwui's windows on X11 ([what uwui writes itself](../../docs/rules/independence.md)). No program uses it yet: the
connection, which gives the messages an order, [comes next](../../docs/plan/1-beside-x11-wire.md).

## Role

- `protocol` holds the requests, the replies, the events and the structures that the window manager uses, a type each, with
  the names of their numbers; the bits that say which values a request sets have none, an `Option` for each value says it.
  [`uwui-x11-generator`](../uwui-x11-generator/README.md) writes it: never by hand.
- `wire`, written by hand, says how any message is laid out: `write_request` writes a request whole, `Reader` and `Read` read
  what the server sends, `Server` keeps what a server said of its extensions and of the longest request that it takes.
- `Event::read` finds the event that a packet holds, the server's or another client's.

The crate's rustdoc holds each item's contract.

## Dependencies

None. The protocol's names and numbers come from xcb-proto, whose licence is in [`LICENSE-XCB-PROTO`](LICENSE-XCB-PROTO).

## What it must not do

- Depend on any crate, or hold `unsafe` code.
- Open a socket, read a clock or start a thread.
- Panic on what a server or another client sent, or take memory for a length before its bytes are there.

## Tests

- `tests/messages.rs` checks what the messages promise beside their bytes: a request refused leaves the buffer as it was, the
  length of a long request, whose event a number is.
- `tests/hostile.rs` gives every type its message cut at each byte, damaged and random, and measures what the types hold;
  `tests/memory.rs`, on Linux, what a refused message took.
  `UWUI_X11_SEED` replays the seed that a failure prints.
- [`references/x11`](../../references/x11/README.md) judges the bytes and the values beside x11rb's.
- `tests/common/every.rs`, which the generator writes, names every type, so that no test leaves a new one out.
