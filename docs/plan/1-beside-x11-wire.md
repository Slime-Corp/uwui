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

Done on 2026-12-30: what holds is in the READMEs of `crates/uwui-x11`, `crates/uwui-x11-generator` and `references/x11`. True cost: one milestone, as estimated, of one session; some 3,300 lines
of generator, 450 of wire and 1,800 of tests, for 3,200 written by the generator.

## 2. The connection

What gives the messages an order: the opening, the numbers of requests, their replies and errors, the extensions, the ids. Without input or output of its own, over any stream that its caller reads.

**Done when**

1. the same exchanges with a real Xwayland give the same replies, events and errors through x11rb and through `uwui-x11`: a window manager's start, windows made, mapped, configured and destroyed, properties, selections, alarms;
2. a server that lies (a reply never asked, a number out of order, a length of 16 GiB, a setup cut short) and a client that sends a made-up `KeymapNotify` end in an error or are passed over, never in a wait, and each bound says what
   happens when it is reached;
3. a packet is an answer, an error or an event by its first byte, looked at in one place, and an event says whether another client sent it; the longest request follows the server's word;
4. nothing blocks and nothing runs at rest: each call returns, and a full socket keeps what is left to write, within a bound;
5. the raw bytes of a connection are fuzzed, guided by coverage, for ten minutes without a fault. The owner agreed on 2026-12-30 to `libfuzzer-sys`, in the project apart `fuzz/`, which
   the client of D-Bus brings: no program holds it, and it needs a trial version of Rust;
6. the instructions and the memory of a message stand beside x11rb's, measured with the owner's go;
7. Yuna's session has read the interface for its M2.17; both reviews are done; the trial's answer, the true cost, is given to the owner.
