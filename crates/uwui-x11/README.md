# uwui-x11

X11, a client's side, by code of uwui's own, its messages and its connection: first for the window manager of Yuna, the owner's
compositor, which moves onto it in its M2.17, then for uwui's windows on X11
([what uwui writes itself](../../docs/rules/independence.md)). No program uses it yet.

## Role

- `protocol` holds the requests, the replies, the events and the structures that the window manager uses, a type each, with
  the names of their numbers; the bits that say which values a request sets have none, an `Option` for each value says it.
  [`uwui-x11-generator`](../uwui-x11-generator/README.md) writes it: never by hand.
- `wire`, written by hand, says how any message is laid out: `write_request` writes a request whole, `Reader` and `Read` read
  what the server sends, `Server` keeps what a server said of its extensions and of the longest request that it takes.
- `Event::read` finds the event that a packet holds, the server's or another client's.

- `connection`, written by hand, gives the messages an order. `Opening` learns what the server is, its extensions and their
  versions; `Connection` numbers the requests, cuts what comes into answers, failures and events, in the server's order, and
  gives ids. It holds no answer for its caller: each goes out as it comes, and `Asked` says whose it is.

The crate's rustdoc holds each item's contract, and `connection`'s shows a program whole.

## What it bounds

`Limits` holds the three numbers, and says what happens at each: the bytes received and not read, those not sent, the questions
without an answer. An answer longer than the first is passed over, and its question told: another client chooses how long
its property is. A server that lies ends in `Broken`. One that says nothing more is the caller's to give up on: the crate
has no clock.

## What it does not do yet

- uwui's windows also need XInput2, RandR, Present and XKB.
- Its caller finds the display by its name, and the cookie that opens it.
- No message carries a file descriptor: none of the window manager's requests does.

## Dependencies

None. The protocol's names and numbers come from xcb-proto, whose licence is in [`LICENSE-XCB-PROTO`](LICENSE-XCB-PROTO).

## What it must not do

- Hold code copied from Yuna, under GPL-3.0-or-later, from x11rb or from niri. Whoever writes here has not read jay's, under
  GPL-3.0-only.
- Depend on any crate, or hold `unsafe` code.
- Open a socket, read a clock or start a thread.
- Wait: a call returns, whatever came and whatever the stream takes.
- Ask the server anything that its caller did not, but what its own numbers and ids need.
- Panic on what a server or another client sent, or take memory for a length before its bytes are there.

## Tests

- `tests/messages.rs` checks what the messages promise beside their bytes: a request refused leaves the buffer as it was, the
  length of a long request, whose event a number is.
- `tests/hostile.rs` gives every type its message cut at each byte, damaged and random, and measures what the types hold;
  `tests/memory.rs`, on Linux, what a refused message took.
  `UWUI_X11_SEED` replays the seed that a failure prints.
- `tests/connection` plays the server: a true one, whose bytes come cut anywhere, then one that lies, damaged and random.
  Its `fuzzed.rs` is what the fuzz targets run, `x11_stream` and `x11_steps`, in [`fuzz/`](../../fuzz/Cargo.toml):
  `nix develop .#fuzz -c scripts/fuzz.sh 60 x11_stream x11_steps`. The tests run their seeds, which what a fuzzer finds
  joins, with the fix.
- [`references/x11`](../../references/x11/README.md) judges the bytes, the values and the connection beside x11rb's.
- `tests/common/every.rs`, which the generator writes, names every type, so that no test leaves a new one out.
