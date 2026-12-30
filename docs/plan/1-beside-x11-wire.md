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

Done on 2026-12-30, but for the measures below: what holds is in the READMEs of `crates/uwui-x11` and `references/x11`. Its interface was read by a session of Yuna's, not yet the one of its M2.17,
which found nothing that stops it. True cost: one milestone, as estimated, of one session; some 1,400 lines of connection with its unit tests, 1,450 of tests against a server that they play, and
1,250 to hold it beside x11rb's on real Xwaylands.

## What is left

**The instructions and the memory of a message beside x11rb's,** measured with the owner's go, on a machine at rest. *Done when* both figures stand beside x11rb's in [`measurements.md`](../measurements.md),
and the owner, who has the trial's true cost, has said whether Yuna moves onto the crate.
