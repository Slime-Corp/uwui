# Plan

What is being worked on now. Direction beyond it: [`ROADMAP.md`](ROADMAP.md).

## Current

- uwui is leaving SlimeEngine: SlimeEngine's Stage 6d, milestones M6d.0 to M6d.12, planned and
  followed in [SlimeEngine's plan](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/PLAN.md)
  ([ADR-0194](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0194-stage-6d-uwui-leaving-the-engine.md)).
- This repository was made public on 2026-11-06, unannounced, with its direction and its quality
  bar
  ([ADR-0197](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0197-uwuis-repository-public-from-now.md)).
- SlimeEngine's M6d.1, how an application is written, left here its
  [survey](survey-writing-an-application.md), [each screen's ideal code](ideal-code/README.md) and its
  prototypes' figures in [`measurements.md`](measurements.md)
  ([ADR-0202](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0202-how-m6d1-compares-ways-of-writing-an-application.md)).
- The stages to the 1.0 were designed again with the owner on 2026-12-24: [the
  roadmap](ROADMAP.md#4-stages), [ADR-0353](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)
  to [ADR-0357](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0357-screens-written-in-rust-in-files-for-games-interfaces-from-uwuis-second-stage.md);
  their order on 2026-12-27, Pluto on its three platforms before SlimeEngine's editor and Yuna:
  [ADR-0399](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0399-pluto-on-its-three-platforms-before-the-engines-editor-and-yuna-move-onto-uwui.md).
- Done: SlimeEngine's E1, the element's contract, designed on a prototype thrown away and cut in three
  ([ADR-0388](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0388-e1-cut-in-three-centred-on-what-is-wrong-today-speed-measured-only.md)),
  and decided by the owner on 2026-12-27, for Stage 1 to build, but what the roadmap gives to a later one:
  [ADR-0401](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0401-uwuis-widgets-composed-or-one-public-trait-its-own-kinds-on-it-ui-build-closed-at-its-first-stage.md)
  to [ADR-0405](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0405-what-fails-in-uwui-a-signal-gone-a-widget-that-panics-a-ui-dropped-whole.md).
  Here: what others do, in the
  [survey](survey-writing-an-application.md#11-what-an-element-is-a-programs-widget-an-items-identity-what-is-drawn-again),
  where a frame's time goes, in
  [`measurements.md`](measurements.md#one-value-of-the-inspector-changed-2026-12-26), and
  [the prototype's figures](measurements.md#the-elements-contract-on-its-prototype-2026-12-27)
  ([ADR-0294](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0294-the-elements-contract-designed-by-e1-before-m6d10-on-a-prototype-thrown-away.md)).
- Decided by SlimeEngine's M6d.10a1, for the move: the numbers of its ADRs, its own colour, its
  [platforms](platforms.md), its [budgets](ROADMAP.md#budgets), its compositors, its rules for agents
  ([ADR-0391](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0391-an-adr-that-moves-keeps-its-number-uwuis-own-start-at-5001.md)
  to [ADR-0396](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0396-uwuis-rules-for-agents-its-own-and-short-written-as-its-code-arrives.md)).
- Decided by SlimeEngine's M6d.10a2: the crates that leave and their names. `uwui` is the core; `uwui-app`,
  the crate that an application names; `uwui-types`, the input, the times and the colour that the core shares with
  what stands beside it; `uwui-agent-channel`, today's `uwui-channel`; `uwui-system-preferences`, the reader of the
  system's. Each name is kept on crates.io by a version without code
  ([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md),
  [ADR-0408](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0408-uwui-names-the-core-that-its-1-0-freezes-the-facade-is-uwui-app.md)).
- Done on 2026-12-27: wgpu out of uwui ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md), [ADR-0406](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0406-wgpu-out-of-uwui-the-engine-keeps-the-half-that-draws-uwui-with-it.md)). What only real hardware tells is left,
  [below](#beside-it-before-stage-1).
- Next: SlimeEngine's decisions consolidated, its D1; then its code, at
  M6d.11, which keeps the logo already in `logo/` rather than the copy in SlimeEngine's
  `crates/uwui/logo`; then this repository's Stage 1 cut into milestones here, in this file, at M6d.10b
  on E1's figures, before SlimeEngine's audit of Stage 6d
  ([ADR-0300](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0300-m6d10-cut-in-two-what-the-move-needs-before-it-uwuis-first-stage-planned-after.md)).

## Beside it, before Stage 1

Each in a session of its own.

| What | Done when | Waits for |
|---|---|---|
| **Y1. The contract's crate.** Y0 is done: the owner validated [ADR-0359](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0359-the-contract-between-uwui-and-yuna-the-gpu-lent-the-images-and-the-failures.md) on 2026-12-25. Here, before the move: its types, a stand-in for each side and its cases, on neither uwui, wgpu nor `ash`. It is the first half of Yuna's M2.11, whose second half is Yuna's side, in its repository | the cases that need no real side pass between the two stand-ins, in CI | Yuna's M2.11 |
| **G. The GPU reached directly, on real hardware.** All is written: Vulkan, Direct3D 12 and Metal draw uwui's windows, WebGPU its canvas ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)), and no crate of uwui's names wgpu ([ADR-0406](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0406-wgpu-out-of-uwui-the-engine-keeps-the-half-that-draws-uwui-with-it.md)). GitHub's machines have no GPU of their own but virtual ones | the canvas's times on the Pixel beside those of the trial; on Windows, FXC's code beside DXC's on a graphics card, and FXC kept or not; uwui's windows on a Mac with an AMD GPU, and on NVIDIA's and Intel's cards | the owner, who plugs in the phone and starts the machines |
| **N1. The new machine calibrated,** then Slatty, "Hello, World!" and their rivals measured again on it, their sections added to [`measurements.md`](measurements.md), each beside a blank window to write first, which only clears and presents by the system's own calls: SlimeEngine's, `uwui-blank-winit`, left with wgpu, and `uwui-desktop`'s example `blank` holds uwui's renderer ([ADR-0335](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md)) | each budget has its ratio, each bar its new line | the owner, who gave the go and says when the machine is at rest |

## Written down for later

- The editor's look, named Pro until now, is reworked with the owner, from mock-ups, as the editor
  is ported to uwui, after Pluto: SlimeEngine's
  [Stage 6c](https://github.com/HoneySlatt/SlimeEngine/blob/main/docs/stage-6c.md) holds it.
- Slatty's, Opium's and Pluto's own plans follow the new order.
