# Plan

What is in progress, then what follows. A milestone to come has its file in [`plan/`](plan/), read alone, and deleted once it is done: what it alone says then goes to a
[page of rules](rules/README.md) or to [`debt.md`](debt.md) first. Direction beyond is in [`ROADMAP.md`](ROADMAP.md).

## In progress

Nothing. A session that takes a milestone writes it here, with its branch; one that stops half-way writes where it stands.

## What follows

1. [M6d.10b](plan/m6d.10b.md): uwui's first stage cut into milestones. Nothing holds it back: SlimeEngine takes uwui from this repository since 2026-12-28, at the
   commit that its `Cargo.toml` names, and holds no copy of it any more. What SlimeEngine needs before its port goes on [a branch of its own](rules/repository.md#its-rules).
2. [Stage 1](ROADMAP.md#stage-1-writing-an-application), by the milestones that it gives. [uwui's own parts](ROADMAP.md#uwuis-own-parts) follow, each at its place.

After the 1.0: [M6d.7d3](plan/m6d.7d3.md) and [M6d.7d4](plan/m6d.7d4.md), the rest of macOS.

The names of these milestones are SlimeEngine's, where uwui was written until 2026-12-28; those of older ones, in the documents and the comments, are explained in
[its repository](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/PLAN.md) and its history.

## Beside it, before Stage 1

Each in a session of its own.

- **Y1. The contract's crate,** first half of Yuna's M2.11, which it waits for. The owner validated
  [the contract between uwui and Yuna](rules/yuna.md) on 2026-12-25. Here: its types, a stand-in for each side and its cases, on neither uwui nor `ash`.
  *Done when* the cases that need no real side pass between the two stand-ins, in CI.
- **G. The GPU reached directly, on real hardware.** All is written: Vulkan, Direct3D 12 and Metal draw uwui's windows, WebGPU its canvas; GitHub's machines have no GPU of their own but virtual ones. It
  waits for the owner, who plugs in the phone and starts the machines. *Done when* are known the canvas's times on the Pixel beside those of the trial; on Windows, FXC's code beside DXC's on a graphics card, and FXC kept or
  not; uwui's windows on a Mac with an AMD GPU, and on NVIDIA's and Intel's cards.
- **N1. The new machine calibrated,** then Slatty, "Hello, World!" and their rivals measured again on it, [Rune](https://github.com/anomalyco/rune) among them since 2026-12-28, on "Hello, World!" at least: the owner is asked before
  it is cloned and built. `scripts/measure.py` leaves sway for Yuna, through `yuna msg call`. Their sections are added to [`measurements.md`](measurements.md), each beside a
  [blank window](rules/measures.md#not-built-yet) to write first, which only clears and presents by the system's own calls. It waits for the owner, who gave the go and says when the machine is at rest. *Done when*
  [each budget has its ratio](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md),
  each bar its new line.

## Written down for later

- The look of SlimeEngine's editor is reworked with the owner, from mock-ups, as the editor is ported to uwui, after Pluto.
- Slatty's, Opium's and Pluto's own plans follow [the order of the stages](ROADMAP.md#the-stages-to-the-10).

## Waiting for the owner

- The [decisions left open](debt.md#decisions-left-open), each put when a milestone needs it.
