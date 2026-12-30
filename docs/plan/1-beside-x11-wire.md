# X11's wire, uwui's own

- **Goal.** The messages of X11, a client's side, read and written by code of ours, in the crate `uwui-x11`: first for Yuna's window manager, then for uwui's windows on X11. A *wire* is a
  protocol's messages as bytes.
- **After.** Nothing.
- **Decided (owner, 2026-12-30).**
  - `uwui-x11` depends on nothing of uwui's, nor on anything else, under MIT OR Apache-2.0: [the rule](../rules/independence.md).
  - It holds the connection, and the requests, replies and events that Yuna's manager uses, generated from the protocol's XML, which `uwui-xml` reads.
  - x11rb judges it, in a project apart with its own `Cargo.lock`, `references/x11`. No program uses the crate in this milestone.
  - An error, or a message cut short, too long or hostile, never crashes it, never blocks it and never exhausts memory: bounds and fuzzing.
- **Out of scope.** Yuna's move onto it, its M2.17; uwui's windows, which also need XInput2, RandR, Present and XKB; finding a display by its name and its cookie; file descriptors in messages, which
  no request of the manager's carries.
- **Written afresh.** Nothing is copied from Yuna, under GPL-3.0-or-later, nor from x11rb or niri; whoever writes it has not read jay's code, under GPL-3.0-only.
- **Size.** 2 to 3 milestones. It opens with a trial of two, the steps below, which gives the true cost; at 6 it stops, and the owner decides.

## 1. The messages

The generator, `uwui-x11-generator`, and the messages as types.

**Done when**

1. the generator reads every file of xcb-proto whole, and refuses one that is damaged, that names what is nowhere, or that holds what it does not know, without a crash: `cargo test -p uwui-x11-generator`;
2. the code in the repository is what the generator writes from the descriptions of the development shell: the same command;
3. for thousands of random messages, each request writes the bytes that x11rb writes, and each reply and event reads the values that x11rb reads; where the two differ on purpose, a test says it and why:
   `cargo test --manifest-path references/x11/Cargo.toml`;
4. every reply, event and structure, cut at each byte, damaged and made of random bytes, gives an error or a value, never a panic, nor more memory than a small multiple of its bytes:
   `cargo test -p uwui-x11`;
5. `scripts/check.sh` runs all of it, and nothing of uwui's depends on the crate; both reviews are done, and the real cost stands beside the estimate.

## 2. The connection

What gives the messages an order: the opening, the numbers of requests, their replies and errors, the extensions, the ids. Without input or output of its own, over any stream that its caller reads.

**Done when**

1. the same exchanges with a real Xwayland give the same replies, events and errors through x11rb and through `uwui-x11`: a window manager's start, windows made, mapped, configured and destroyed, properties, selections, alarms;
2. a server that lies (a reply never asked, a number out of order, a length of 16 GiB, a setup cut short) and a client that sends a made-up `KeymapNotify` end in an error or are passed over, never in a wait, and each bound says what
   happens when it is reached;
3. nothing blocks and nothing runs at rest: each call returns, and a full socket keeps what is left to write, within a bound;
4. the raw bytes of a connection are fuzzed, guided by coverage, for ten minutes without a fault. The fuzzer is a new dependency, of a project apart, and waits for the owner;
5. the instructions and the memory of a message stand beside x11rb's, measured with the owner's go;
6. Yuna's session has read the interface for its M2.17; both reviews are done; the trial's answer, the true cost, is given to the owner.
