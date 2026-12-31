# Applications and rivals measured from outside

Concerns: `scripts/host-cost.py`, `scripts/uwui-program.sh`

**A draft: [the ADRs rule](README.md#pages-not-checked-yet), not this page.**

How any application, uwui's, the owner's or a rival's, is measured the same way, without its source nor a probe in its
code. And how to tell what an application adds to uwui's desktop host, with `scripts/host-cost.py`. What the figures are compared with is on
[another page](budgets.md).

## The method

- **One tool measures every application,**
  [`measure.py`](../../scripts/measure.py): it reads what the compositor
  shows and what the kernel counts, never the application itself. Against a probe inside Slatty, the owner's
  launcher, read on the same runs (2026-11-06), the time between frames agrees within 1 ms at the median and the high percentiles, 2.6 for the
  longest; the frames over 6.25 ms are counted within 3 %; and the still frame is found within 22 ms. ([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **In a headless sway of its own,** a compositor without a screen: one output of 3840 × 2160 at 240 Hz and a scale of
  1.5, drawn on the machine's GPU, the window alone on it, through Wayland or X11. The application has no session bus
  and stands behind a closed proxy, but for the rivals below.
  ([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **A frame is what the compositor shows:** a copy of the output that comes each time something on it changed. So the
  window must be alone: another's change would count as a frame. The compositor's processor time and the GPU's load
  include the cost of these copies; the application's own processor time and the GPU's power do not move with them.
  ([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **A start has two figures,** both from the launch: to the first frame shown, and to the first *still* frame, from
  which the image stays the same until no frame comes for 1.5 s and the processes use next to no processor time. For an
  application whose last image is its useful one, the second is its *first useful frame*. Both count
  the compositor's own delays, which a probe inside does not see: in sway, a program that does not answer its new size is shown some 200 ms
  after its first frame, once the transaction times out. An application that never stands still has no still
  frame. ([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **Memory** is the resident size; the proportional size summed over the process and its children, so that an
  application of several processes does not count its shared libraries twice; and the video memory. It is read again
  after a list was scrolled, and after it was closed.
  ([ADR-0199](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0199-uwuis-targets-tools-and-references-narrowed.md),
  [ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **In motion,** over a given time: the frames, the time between them at the median, at the 95th and 99th percentiles
  and at its longest, the refreshes missed, and apart the pauses of 100 ms or more; the processor time and the wake-ups
  of each thread; the compositor's processor time; the GPU's load and power. Rest is read the same way, over 60 s.
  ([ADR-0199](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0199-uwuis-targets-tools-and-references-narrowed.md),
  [ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **A person's input** comes from one virtual pointer, held for the whole measure, through the compositor: one made for
  each command is gone before the window knows it. ([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **The power is the GPU's alone:** only root reads the processor's.
  ([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))

## The rivals

- **They are those that aim at what uwui aims at.** On the [screens of reference](budgets.md#the-screens-of-reference):
  for the library of games, Steam, Nautilus and gThumb; for the songs, Spotify and Cider; for the file, Zed itself.
  Strawberry, Elisa, GNOME Music and Heroic were set aside. ([ADR-0201](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0201-the-rivals-narrowed.md))
- **Ten "Hello, World!",** each written as its framework's documentation shows it: GPUI alone and with gpui-kit,
  Flutter, Compose for the desktop, Electron, Tauri, Qt Quick, Slint, Iced and egui. [`references/hello-world/`](../../references/hello-world/README.md) keeps their
  sources and their lock files, and pins the shell that builds each; CI does not build them.
  ([ADR-0198](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0198-screens-of-reference-and-the-rivals-measured.md),
  [ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md))
- **A measure on the owner's accounts waits for the owner's consent.** The closed applications run on a copy of the
  owner's profile, never on the profile itself, and play their song muted.
  ([ADR-0201](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0201-the-rivals-narrowed.md),
  [ADR-0215](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0215-the-engine-measured-against-the-market.md))
- **They run through [`market.sh`](../../scripts/market.sh):** each with
  a session bus of its own, which starts no service; the closed ones with their network; the processes that a launcher
  leaves counted too; thumbnails made beforehand, as after a first visit.
  ([ADR-0201](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0201-the-rivals-narrowed.md))
- **Each figure names the version, the date and the size of the library that it ran on.** Those of the closed
  applications cannot be taken again from the repository alone.
  ([ADR-0198](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0198-screens-of-reference-and-the-rivals-measured.md))

## What an application adds to uwui's host

- **`scripts/host-cost.py` compares two programs:** the host's example `application`, and a *blank window*,
  `uwui-desktop`'s example `blank`, which the same host draws empty. They run in turn in one headless sway at 240 Hz,
  until the tool's next measure, which moves it to [Yuna](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/compositors.md) with new first figures
  ([known debt](../debt.md)). The difference is what the application adds, not what the host costs: that is judged
  against the host's own past figures.
  ([ADR-0307](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0307-m6d7a2c-cut-in-two-the-host-measured-first-the-blank-window-on-winit-in-a-package-of-its-own.md),
  [ADR-0337](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0337-yuna-in-westons-place.md),
  [ADR-0406](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0406-wgpu-out-of-uwui-the-engine-keeps-the-half-that-draws-uwui-with-it.md))
- **Both write one trace,** with the same code, into the file that `UWUI_TRACE` names: their frames, when each image
  showed, and each input to present.
  ([ADR-0307](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0307-m6d7a2c-cut-in-two-the-host-measured-first-the-blank-window-on-winit-in-a-package-of-its-own.md))
- **[Input to present](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/measures.md#an-input) is taken from outside there:** from the notch of the wheel that
  the tool sends, to the end of the present of the first image that took it. The program's own time of an input would
  hide its wait behind a long frame.
  ([ADR-0307](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0307-m6d7a2c-cut-in-two-the-host-measured-first-the-blank-window-on-winit-in-a-package-of-its-own.md))
- **Its inputs come apart, in a row, and in motion:** 400 notches a second, more than the display's refreshes, so that
  each refresh finds one waiting. Each series gives input to present and input to shown, and the frames drawn just in
  time that missed their refresh are counted.
  ([ADR-0309](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0309-input-to-shown-measured-beside-input-to-present-in-motion-an-input-reaches-the-next-image.md))

## Not built yet

- **A blank window with nothing of uwui's:** a program that only clears its window and presents it, by the system's own
  calls. It is measured beside uwui and its rivals, on each machine and each screen, since
  [uwui's lead](budgets.md#not-built-yet) counts what each costs above it. It is written before the next comparison.
  ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md),
  [ADR-0406](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0406-wgpu-out-of-uwui-the-engine-keeps-the-half-that-draws-uwui-with-it.md))

## See also

- [uwui's budgets, its screens of reference and its lead](budgets.md)
- [How the engine's times and resources are measured](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/measures.md)
- [When uwui's desktop host draws](frames.md): frames drawn just in time
