# Plan

What is in progress, then what follows. A milestone to come has its file in [`plan/`](plan/), read alone, and deleted once it is done: what it alone says then goes to a
[page of rules](rules/README.md) or to [`debt.md`](debt.md) first. Direction beyond is in [`ROADMAP.md`](ROADMAP.md).

## In progress

- [1.11](plan/1.11-parts-and-looks.md), parts and looks: branch `1.11-parts`, since 2026-12-31.

A session that takes a milestone writes it here, with its branch; one that stops half-way writes where it stands.

## Stage 1

[Writing an application](ROADMAP.md#stage-1-writing-an-application), validated by the owner on 2026-12-29: 33 milestones, one after another since each changes the core, and 4 beside. Then
[Pluto](ROADMAP.md#stage-4-pluto-on-the-desktop). It waited for
[the audit that closed SlimeEngine's Stage 6d](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/audits/2026-12-29-stage-6d.md), which examined this repository too and ended on 2026-12-29.
Done: 1.1, the core's public types may grow; 1.2, the display list closed, and every walk counted; 1.3, a program tested without a window, and one form for the errors; 1.4,
[the bench of agents](../benches/agents/README.md), which DeepSeek alone runs from now on; 1.5, [signals](rules/state.md); 1.6, [tasks, timers, channels, live values](rules/tasks.md); 1.7, [who caused each change](rules/causes.md); 1.8, [the contract that a widget is written on](rules/behaviour.md), and the check box on it; 1.9, [the kinds of any crate](rules/kinds.md), with properties of their own; 1.10, [the kit of tests](rules/kit.md) that any widget goes through, and [what fails](rules/crashes.md), but for [the bench of agents](#waiting-for-the-owner); beside,
[uwui's own interface over screen readers](rules/accessibility.md), [its client of D-Bus](rules/dbus.md),
[the system's preferences](rules/preferences.md), [the mock-up of uwui's look](design/look/DESIGN.md), validated by the owner on 2026-12-31, and [the quality bar](quality-bar.md) in a file of its own; and, for Yuna first, [X11's wire](../crates/uwui-x11/README.md) and
[the contract by which it will host uwui](rules/yuna.md). Beside it may start what needs nothing below.

- *The contract.* [1.11](plan/1.11-parts-and-looks.md) parts and looks.
- *Text and input.* [1.12](plan/1.12-texts.md) texts: messages, a locale, and uwui's own interface; [1.13](plan/1.13-long-texts.md) long texts laid out by paragraph; [1.14](plan/1.14-pointers.md) pointers; [1.15](plan/1.15-field-moves.md) the fields move; [1.16](plan/1.16-field-rules.md) the field's new rules.
- *Lists and layers.* [1.17](plan/1.17-one-list.md) one list; [1.18](plan/1.18-held-rows.md) rows held, and what is chosen; [1.19](plan/1.19-layers.md) layers, menus, tooltips, choices; [1.20](plan/1.20-trial-of-pluto.md) Pluto tried on Linux, then thrown away.
- *Components.* [1.21](plan/1.21-simple-controls.md) the simple controls; [1.22](plan/1.22-tabs-and-splits.md) tabs and splits; [1.23](plan/1.23-docks-and-the-bar.md) docks, floating panels, the window's bar; [1.24](plan/1.24-palette-notices-prompt.md) the palette, notices, shortcuts, the agents' prompt; [1.25](plan/1.25-the-old-way-closes.md) the old way closes.
- *What a frame costs.* [1.26](plan/1.26-visit-what-changed.md) a frame visits what changed; [1.27](plan/1.27-fades-and-scroll-apart.md) fades and scrolling apart; [1.28](plan/1.28-items-kept.md) the list of items kept and corrected; [1.29](plan/1.29-canvas-keeps-its-items.md) the canvas keeps its items.
- *The end.* [1.30](plan/1.30-uwuis-look.md) uwui's one look; [1.31](plan/1.31-facade.md) an application started in one call; [1.32](plan/1.32-reference-for-agents.md) the reference for agents, and the bench again; [1.33](plan/1.33-stage-ends.md) Stage 1's end.
- *Beside.* [a theme's change seen without compiling](plan/1-beside-themes-live.md), after 1.11.

**How each is held.** It starts from its share of the 293 tests of the contract's prototype, uwui's branch `e1c-prototype` at `68d774d`, in `crates/uwui-e1-widgets/tests`, failing first, and lists the old tests that a
decision changes; of the prototype's files, `moved` is for 1.8, its check box, and 1.19, its choice; `group`,
`seats`, `mentions` and `twice` wait for later stages, which the [roadmap](ROADMAP.md#4-stages) names. It checks the [pages of rules](rules/README.md) that it touches, and writes the counters that it moves. A kind that moves leaves the old way in the same milestone; [the one exception](rules/widgets.md#not-built-yet) is a form that another part of the core still uses. `Node` and `Interaction` are cut
part by part, each in the milestone that replaces it; a part badly made is then written afresh. No library is replaced in Stage 1. `role_warnings.rs`,
`token_warnings.rs` and `vain_states.rs` stay programs of test alone.

After the 1.0: [M6d.7d3](plan/m6d.7d3.md) and [M6d.7d4](plan/m6d.7d4.md), the rest of macOS.

The names of these milestones are SlimeEngine's, where uwui was written until 2026-12-28; those of older ones, in the documents and the comments, are explained in
[its repository](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/PLAN.md) and its history.

## Beside it

Each in a session of its own.

- **S. [What ties a program to the system](plan/system.md)**, brought forward from Stage 4 by the owner on 2026-12-31: files chosen, one instance, notifications, the tray, in five steps. Since that day: S1, files chosen, S2, uwui's host turns them and brings a window to the front, S3, one instance, and S4, notifications, are done; S5, the tray, is taken, on the branch `tray`. It touches nothing of the core. *Done when* its last step is.
- **L. The lowest GPU measured,** by an agent, once the owner's machine is quiet: [the command](quality-bar.md#on-the-lowest-machine). Nothing waits for it before 1.20. *Done when* its times stand beside the high tier's.
- **G. The GPU reached directly, on real hardware.** All is written: Vulkan, Direct3D 12 and Metal draw uwui's windows, WebGPU its canvas; GitHub's machines have no GPU of their own but virtual ones. It
  waits for the owner, who plugs in the phone and starts the machines. *Done when* are known the canvas's times on the Pixel beside those of [the trial](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#wgpu-beside-vulkan-alone-2026-12-27); on Windows, FXC's code beside DXC's on a graphics card, and FXC kept or
  not; uwui's windows on a Mac with an AMD GPU, and on NVIDIA's and Intel's cards. A fault that they show is mended here.
- **N1. The new machine calibrated,** then Slatty, "Hello, World!" and their rivals measured again on it, [Rune](https://github.com/anomalyco/rune) among them since 2026-12-28, on "Hello, World!" at least: the owner is asked before
  it is cloned and built. `scripts/measure.py` leaves sway for Yuna, through `yuna msg call`. Their figures go to [the quality bar](quality-bar.md), each beside a
  [blank window](rules/measures.md#not-built-yet) to write first, which only clears and presents by the system's own calls. It waits for the owner, who gave the go and says when the machine is at rest. *Done when*
  [each budget has its ratio](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md),
  each bar its new line.

## Written down for later

- The look of SlimeEngine's editor is reworked with the owner, from mock-ups, as the editor is ported to uwui, after Pluto.
- Slatty's, Opium's and Pluto's own plans follow [the order of the stages](ROADMAP.md#the-stages-to-the-10).

## Waiting for the owner

- The bench of agents run again after 1.10: DeepSeek, the five tasks that [the rules](rules/for-agents.md) name, 15 runs, which cost $0.43 the first time: it spends money, so the session of 1.10 asked first, and had no answer. It is run on the merge of 1.10, so that its figures speak of 1.10 alone. They go beside [the first ones](../benches/agents/README.md#the-first-run).
- The trial of Pluto at 1.20; the canvas timed on the Pixel before 1.29.
- The [decisions left open](debt.md#decisions-left-open), each put when a milestone needs it.
