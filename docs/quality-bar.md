# uwui's quality bar

What uwui is judged against: its references, its screens of reference and the bar of each, the machines, the budgets with the latest figure of each, and what a change must leave
true. The owner alone changes a budget or a screen. The rules that a measure follows are [on their pages](rules/budgets.md); the direction is in the [roadmap](ROADMAP.md).

A figure compares with another only on the same machine, screen and data; sizes are in MB of 10⁶ bytes. A new figure takes the place of the old one here, and the commit that writes it
says how it was taken: no file keeps a log of them.

## References

- The most refined interfaces of the time: in motion, materials such as glass and shapes that
  morph, type, and responsiveness
  ([ADR-0170](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0170-applications-on-the-ui-framework.md),
  [ADR-0171](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0171-effects-of-the-interface.md)).
- Writing an application: no longer, and with no more concepts to learn, than with GPUI and
  gpui-kit, and better on what they lack: a change of the look, or of a game's screens, seen without
  compiling again, the start, memory, power at rest and in motion, Android, agents.
  Judged on whole programs, and on screens of reference chosen before the work and never tuned for.
- Games' interfaces, four families chosen by the owner on 2026-12-24: Persona 5 and Metaphor:
  ReFantazio, for menus of a strong identity in motion; Cyberpunk 2077 and GTA VI, for a HUD within the
  world; Baldur's Gate 3 and Civilization, for dense screens by mouse and by gamepad; Wuthering Waves,
  for menus of characters. None publishes what its interface costs a frame: they are judged by eye.
- Agents: they succeed with uwui at least as often as with the best rival, on fewer tokens
  ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md)).
- Measured as SlimeEngine is, the blind tests by people at the public launch: the light sensor,
  compiling's budgets and hours without a crash ([ADR-0215](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0215-the-engine-measured-against-the-market.md)).

## Screens of reference

Four screens, chosen with the owner on 2026-11-06 before any work on them, measure uwui
([ADR-0198](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0198-screens-of-reference-and-the-rivals-measured.md)).
They are never changed to suit a benchmark: a change is the owner's decision, written on its page of rules. Each has
[two figures](#the-bar-of-each-screen): the owner's program, where there is one, the floor that a port
must not fall under; and its rivals, the bar to beat, the best of them criterion by criterion.

| Screen | What it is | Rivals |
|---|---|---|
| "Hello, World!" | gpui-kit's "Basic Example", word for word, from its README at [`b2aaa3e`](https://github.com/longbridge/gpui-kit/blob/b2aaa3e5f9a387dea74981586bfca33e7e08420d/README.md#basic-example): "Hello, World!" above a primary button, "Let's Go!", that prints "Clicked!" | The same with GPUI and gpui-kit, with GPUI alone, Flutter, Compose for the desktop, Electron, Tauri, Qt Quick, Slint, Iced and egui, each as its own documentation writes it ([`references/hello-world/`](../references/hello-world/README.md)) |
| Slatty's library | The grid of covers of Slatty, the owner's launcher, on the fake profile of 10,000 games that its `slatty-measure` makes; it scrolls 16 logical pixels a frame for 1,200 frames; a game's page opens, its key art fading in | Steam, on the owner's account; Nautilus and gThumb, on the same 10,000 covers |
| Opium's songs | The table of songs of Opium, the owner's music player, in its M3E theme, on a fake library of 8,500 local songs; it scrolls from end to end; a song plays, its wave of progress moving | Spotify and Cider, on the owner's accounts |
| Zed's file | Zed, scrolling a file of 100,000 lines made by [`scripts/long-file.py`](../scripts/long-file.py) | Zed itself: uwui has no editor of code before its 1.0 |

Every screen is measured on the same output: 3840 × 2160 at 240 Hz, at a scale of 1.5, its window
alone on it, in a headless sway, from outside, by [`scripts/measure.py`](../scripts/measure.py)
([ADR-0200](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0200-applications-measured-from-outside.md));
frames in motion are checked once on the owner's display. The rivals on the owner's accounts run on libraries of other sizes, and
change with their versions: each figure's size, version and date are written below or behind the links there.
The rivals were narrowed on 2026-11-06 to those that aim at what uwui aims at
([ADR-0201](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0201-the-rivals-narrowed.md)).

A fifth screen, rich in effects, joins them: glass over moving content, a background blurred, shapes
that morph, a transition on springs from one screen to the next. The owner chooses it before any work
on it, at Stage 2's start: that stage's pause menu, or Opium's screen of the song playing. Its rivals
are those that can draw it: Flutter, Compose, Electron, and SwiftUI on macOS. The gallery of the
market's mock-ups comes with the public launch.

### The bar of each screen

The best rival on each criterion and, beside it, the floor, the owner's program, on 2026-11-06, a Ryzen 7 5800X and an
RX 6900 XT, a scroll at 16 logical pixels a frame. The rivals' starts are medians of 10; their memory, rest and motion come from one run.
Every program's figures and version are in Git: [the rivals'](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#the-applications-of-the-market-2026-11-06),
["Hello, World!"](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#hello-world-in-ten-frameworks-2026-11-06), [Slatty](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#slattys-library-with-iced-2026-11-06)
and [Opium](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#opiums-songs-from-outside-2026-11-06). Steam ran on a library of 281 games. The output without a screen refreshes at 243 Hz, not 240:
a scroll that misses no refresh there shows some 243 frames a second. Memory is the proportional size of all a program's
processes, then its video memory. A program on uwui must beat each line, at the least. Its lead is a budget of its own, below.

"Hello, World!", which has no floor:

| Criterion | The bar | Held by |
|---|---|---|
| First frame shown / still | 71 / 71 ms | Slint |
| Memory | 39.8 / 98.2 MB | Slint; Compose's 19.1 MB of video memory set aside, its window smaller than the others' |
| At rest, under Wayland and Xwayland | 0 frames, 0 ticks, 0 wake-ups | Flutter, Qt Quick |
| What ships, all it needs within | 19.0 MB | Slint |

Slatty's library:

| Criterion | The bar | Held by | The floor: Slatty `4463d00`, with Iced 0.14 |
|---|---|---|---|
| First frame shown / still | 286 / 911 ms | Nautilus | 261.5 / 712.5 ms |
| Memory, the grid open / scrolled / closed | 229.7 / 153.8; 404.0 / 149.9; 397.1 / 154.1 MB | gThumb | resident, not proportional: 154 / 301; 155 / 443 MB; closed, not measured |
| Memory, a game's page open | 1,547.0 / 406.3 MB | Steam, alone to have one | after 200 of them, resident: 224 / 387 MB |
| At rest | 0 frames, 0.0 % of a core, 1.2 wake-ups a second | Nautilus | 0 frames, no work, 2 wake-ups a second, all of its D-Bus library |
| Scrolled: frames a second, p99, longest | 242.1, 4.19 ms, 8.28 ms | gThumb | no rate noted; 31.70 ms, 32.28 ms; 91 frames of 1,200 over 16.7 ms |
| Scrolled: the processor | 169 % of a core at the display's rate; 50.4 % at 125 frames a second | gThumb; Steam | not measured |
| Scrolled: the GPU's power | 43.1 W | gThumb | not measured |

Opium's songs; Opium itself, the floor, is better than this bar on its start, its memory, its
rest, a song playing and its frames, so that a port has the floor to hold:

| Criterion | The bar | Held by | The floor: Opium `72d99e4`, with egui 0.37 |
|---|---|---|---|
| First frame shown / still | 448 / 4,409 ms | Spotify | 109.1 ms / never still on its home page |
| Memory, the table open / a song played / scrolled / closed | 945.2 / 441.9; 886.3 / 367.4; 848.4 / 402.5; 888.1 / 499.8 MB | Cider; Spotify for video memory | 193.4 / 349.3; 204.3 / 349.3; 236.4 / 349.4; 236.4 / 349.4 MB |
| At rest | 0 frames, 2.2 % of a core, 305 wake-ups a second | Spotify; Cider for wake-ups | 0 frames, 0.8 % of a core, 42.9 wake-ups a second |
| A song playing: frames a second, the processor, the GPU's power | 4.6, 13.1 % of a core, 37.8 W | Cider | 4.0, 1.5 % of a core; the power not measured |
| Scrolled: frames a second, p99 | 55.2, 24.9 ms | Spotify | 243.4, 4.15 ms, 1 refresh missed in 31,636 |
| Scrolled: the processor, the GPU's power | 21.2 % of a core, 37.9 W, at 55 frames a second | Spotify | 28.0 % of a core, 45.4 W, at 243 frames a second |

On the owner's display, at 240 Hz: Opium scrolled at 240.0 frames a second, the 99th percentile at 4.28 ms, 2 refreshes missed in 31,200, for 26.0 % of a
core and 47.7 W. Slatty, in a window beside others, had its 99th percentile at 16.47 ms, and 11 frames in 1,200 over 16.7 ms.

Zed's file, Zed 1.25.3 itself:

| Criterion | The bar |
|---|---|
| First frame shown / still | 246 / 1,284 ms |
| Memory, the file open / scrolled / closed | 424.1 / 438.3 / 438.6 MB, 337.1 MB of video memory |
| At rest | 0 frames, 0.1 % of a core, 81.8 wake-ups a second |
| Scrolled: frames a second, p99, refreshes missed | 195.2, 8.27 ms, one frame in four |
| Scrolled: the processor, the GPU's power | 92.3 % of a core, 47.5 W |

## Machines

- The high tier: the class of an RX 6900 XT, 8 cores, 32 GB, the owner's machine until 2026-12-18, its
  processor a Ryzen 7 5800X; the
  present one, an RX 9070 XT and a Ryzen 7 7800X3D, checks a budget only once calibrated against it,
  when the owner says that it is at rest
  ([ADR-0335](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md)); a display at 3840 × 2160 and 240 Hz:
  4.17 ms a frame. Frames follow the display, 60 to 240 a second and beyond.
- The desktop's lowest, for the GPU (owner, 2026-12-31): the one in the processor of the owner's present machine, a Ryzen 7 7800X3D: two compute units of
  RDNA 2, at 2.2 GHz at most, 512 MiB of the machine's memory set aside for it, on RADV. `MESA_VK_DEVICE_SELECT='1002:164e!'` leaves it alone for a program to choose. Not measured
  yet: [its measure](#on-the-lowest-machine). It says nothing of a slow processor, of little memory nor of a battery, and its power is not told apart from the processor's: for
  these, [a modest computer](debt.md#decisions-left-open) is wanted before the 1.0. It takes the place of the owner's laptop, an Athlon Silver 3050U with 4 GiB, which no longer starts and was never measured.
- Phones: an entry-level Android 14 phone, of the class of a Helio G99, 4 GB, a screen at 90 Hz,
  not measured; the owner's Pixel measures phones.
- The modest tier: the class of an RTX 3060 or an RX 6600, half the RX 6900 XT's GPU, 1920 × 1080; no machine
  of it at hand.
- The handheld tier: the owner's Steam Deck, 1280 × 800, a tenth of the RX 6900 XT's GPU.
- After the 1.0: a computer without Vulkan nor Direct3D 12, drawn on the CPU.
- The web: a modest computer and the phone in a browser, the first load over Chrome's "slow 4G" profile.
- Televisions, after the 1.0: a Xiaomi TV Box S of the third generation (Amlogic, 2 GB, a Mali-G310, Google TV),
  the lowest box supported, not yet at hand; the owner's Apple TV 4K of 2022 (A15) for tvOS
  ([ADR-0233](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0233-uwuis-platforms-apples-chips-ios-and-the-tvs.md)).
- Apple's, after the 1.0: a Mac with Apple's chips checks macOS and builds for iOS and tvOS; none is at hand, and
  macOS's checks by hand are debt until one is ([ADR-0233](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0233-uwuis-platforms-apples-chips-ios-and-the-tvs.md)).

### On the lowest machine

To be run on [the lowest GPU](#machines), chosen by its variable, the machine quiet. An indicator that moves among an interface's elements, on the prototype of the element's
contract, in a clone of SlimeEngine, at the last commit of a branch since deleted:

```sh
git fetch origin 953e7c1c7f89a326c7f35490e1176d4fbdcd58e5
git switch --detach 953e7c1c7f89a326c7f35490e1176d4fbdcd58e5
nix develop -c cargo run --release -p slime-benches -- ui.indicator
nix develop -c cargo run --release -p slime-benches -- ui.indicator.power
```

The second, for the power, lasts under two minutes and waits for a modest computer, on battery: it reads the power of the graphics card where the system gives it, and that of the battery.

The high tier's, to set beside them, in December 2026 on a Ryzen 7 7800X3D and an RX 9070 XT, 3840 × 2160, the clocks left to themselves, two runs
([the rest, and at a fixed clock](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#an-indicator-that-moves)):

| Drawn at each frame | Processor, median | GPU | The card's power, at 240 frames a second |
|---|---|---|---|
| Nothing | not measured | none | 42.5–42.7 W |
| The window whole | 1.29, 0.95 ms | 89, 65 µs | 52.8, 53.0 W |
| The area that changed, every item sent | 1.27, 0.95 ms | 6.6, 6.6 µs | 51.1, 51.5 W |
| The area, its 2 items sent | 0.50, 0.51 ms | 3.5, 3.5 µs | 51.0, 51.0 W |

## Budgets

A budget missed is debt until it is met. The latest figure of each stands beside it, with its date; the commit that writes it says the command, the machine and the
spread, and [the log kept until this file](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md) does for those older than 2026-12-31. No application runs on uwui yet: the figures of an application are those of its desktop host's example, `application`, small and not yet typical. Unless a line says
otherwise, they were taken on 2026-12-29 at `a407421`, by [`scripts/host-cost.py --gpu`](../scripts/host-cost.py) in a headless sway at 1920 × 1080 and 240 Hz, on the present [machine](#machines),
which uwui has not calibrated yet: *within* says that the figure is under the budget there, not that the budget is judged. On the machine that the budgets name, gone since,
the host was [last measured on 2026-11-18](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d7a2c2-frames-drawn-just-in-time). *Above the empty window* is what the example adds to a window that uwui's own host draws empty,
`uwui-desktop`'s example `blank`; the blank window of the lead, below, holds nothing of uwui's.

| Budget | Figure | Measured by | Latest figure |
|---|---|---|---|
| At rest | 0 frames and 0 own wake-ups a second; a caret that blinks stops after 10 s without input | every thread's context switches over 10 s, on each compositor of the series ([ADR-0185](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0185-rest-checked-in-ci.md), [ADR-0195](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0195-a-series-of-headless-compositors.md)) | within: 0 and 0 over 10 s, in sway alone; a system's own wake-ups are [debt](debt.md) |
| The interface's GPU time | what an interface adds to its host's frame: 0.5 ms on each tier's own machine, 3840 × 2160 on the high tier and 1280 × 800 on the Steam Deck; on the RX 6900 XT, 50 µs at 1280 × 800, 250 µs at 1920 × 1080, 500 µs at 3840 × 2160, the tiers' ratio scaling its passes' work, not the boundaries between them ([ADR-0245](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0245-the-interfaces-gpu-budget-counts-what-it-adds-to-the-frame.md)) | SlimeEngine's benchmarks `render.canvas` and `ui.draw.menu`, over a view that its renderer draws, until Stage 2 has a scene of uwui's own; the passes that a frame takes, counted in CI ([ADR-0394](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0394-each-interface-budget-in-the-repository-of-the-code-it-judges.md)) | 2026-12-29, by the engine, uwui `d5b0b2b5`, on the RX 9070 XT, judged by the engine's own calibration: at 1280 × 800, 1920 × 1080 and 3840 × 2160, the editor's screen 52 µs, **over by 4 %**, 85 and 333 µs, met; a game's menu 32, 62 and 233 µs, met. Nothing on the Steam Deck ([detail](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d12-every-budget-measured-again-rx-9070-xt-and-ryzen-7-7800x3d)) |
| A list's frame | 0.25 ms of CPU at the 90th percentile, 100,000 rows, scrolled or still, on a Ryzen 7 5800X | the benchmark [`ui.tree.list.100k`](../benches/README.md) | met: 36 µs scrolled, judged as 60 µs at most by the engine's calibration, the same day and commit as the line above; the source names no percentile, and has no still frame. What [a widget's parts](rules/parts.md#what-it-costs) add to it, on a machine of GitHub's alone |
| A long text | 100,000 characters pasted in an area hold no frame past 4.17 ms on the high tier; a letter typed in them, and what streams in, cost what their paragraph does | the benchmark [`ui.text.long`](../benches/README.md) | met, other programs at work: at the 90th percentile the paste 1.9 ms, up to 3.2 as they work more, a letter 0.14 ms, 16 characters that stream in 0.07 ms, on a window of 3840 × 2160 at scale 2, on one core of a Ryzen 7 7800X3D, 2027-01-01. [Missed](debt.md) at scale 1, by letters twice as small: 5.0 ms |
| A widget on the contract | for each one that a frame changes, at most 1.8 µs more than the same widget took inside the core; 0.3 µs for each given again the same: what [the prototype](rules/behaviour.md#what-it-costs) took | the benchmark [`ui.widgets`](../benches/README.md) | met: 1.2 and 0.12 µs, 1,000 check boxes on each way in turns on one core of a Ryzen 7 7800X3D, medians of 400 frames, 2026-12-31, other programs at work. The core's own way is gone since: 2.8 and 0.52 µs a check box is what to compare with. Parts add 11 % and 1 % to them, on a machine of GitHub's, in three turns: about 1.5 and 0.13 µs, estimated |
| An answer of the channel for agents | a median under 20 ms | `uwui-agent-channel`'s test `a_request_is_answered_in_well_under_the_delay_of_an_acknowledgement`, whose bound CI's shared machines keep | met: 36 µs, the median of 21, for one given at once, on a Unix socket of a Steam Deck, 2026-12-14, other programs at work ([detail](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d9a3a2b-the-channels-transport-in-uwui)). Through an MCP server, one that waits for a frame, 17 ms on lavapipe, 2026-12-29 |
| A game's interface | a HUD, within the interface's GPU time, above; a pause menu, a budget of its own, set as Stage 2 opens from paths, a mask and a blur timed on the high tier and the Steam Deck; no allocation at a frame once steady | the HUD and the menu of Stage 2, on a scene that stands for the game's | nothing to measure before Stage 2 |
| Input to present | at the 99th percentile, 1 frame, 4.17 ms on the high tier, at rest; in motion, the next image, a refresh of the display plus the frame's work; input to shown measured beside it ([ADR-0189](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0189-first-measures-of-time.md), [ADR-0309](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0309-input-to-shown-measured-beside-input-to-present-in-motion-an-input-reaches-the-next-image.md)) | a person's input given through the compositor, `input to present` in a trace; the desktop host by [`scripts/host-cost.py`](../scripts/host-cost.py) | within: 0.67 ms at rest, 0.28 of them above the empty window; 4.21 ms in motion, where the limit is 4.62, 0.02 of them above the empty window. Input to shown in motion: 3.91 ms at the median, 5.14 at the 99th |
| Start | a typical application on the high tier, warm, to its first useful frame, 100 ms; cold, 500 ms ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md), [ADR-0192](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0192-the-budget-of-a-cold-start.md)) | the log's times, and the launch timed by `hyperfine` | warm, within: 40.5 ms, 5.0 of them above the empty window; the system's preferences, read since, add 0.04 ms at the median (`11ff329`, 2026-12-30). Cold, not measured |
| Size and changes | a typical application on the high tier: at most 100 MB resident at rest, a binary of at most 20 MB, a change of its interface seen within 2 s ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md)) | the programs ported, Stages 3 to 6 | within: 51.1 MB resident, 32.7 proportional, 5.5 of these above the empty window, 35.3 of video memory; a binary of 14.4 MB stripped (`11ff329`, 2026-12-30). A change seen: no figure of `uwui dev` yet, [prototypes'](#a-change-seen) alone |
| The web's package, provisional | at most 1 MB of WebAssembly compressed by brotli, fonts apart and loaded when needed ([the rule](rules/budgets.md#not-built-yet)) | a probe that lays out and draws a label and a button, until Stage 5b | **missed**: 2.35 MB, 2026-11-11, 1.93 of them dictionaries of words; 0.42 MB without these ([debt](debt.md)) |
| Power | each effect at rest and in motion, the GPU's and the CPU's, on the owner's machine and on a modest one ([ADR-0171](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0171-effects-of-the-interface.md)); its figure from the lead, below | decided with the effects | none |
| The lead | on each machine and screen, subtract from each program the cost of a *blank window* that only clears and presents: what is left of uwui's, its *own cost*, is at most a third of the best rival's: memory, the start, the processor, power, a frame's time and the package's size; at rest and from input to present, the blank window's figure ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md)). Where the rival's own cost is within the measures' noise, beating the line is the bar ([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)). Known debt: "Hello, World!"'s memory, where Slint's whole program takes 39.8 MB and uwui's blank window alone 32.4 | the blank window, still [to be written](rules/measures.md#not-built-yet), measured beside each screen | none: the blank window is to be written |
| Porting | an application on uwui's APIs alone runs on Linux and Windows with no line written for one of them; on Android, a phone's screens and its package apart ([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)) | each program ported | no program ported yet |
| Input to photon | timed by a light sensor on the screen, so that the rivals compare from outside ([ADR-0215](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0215-the-engine-measured-against-the-market.md)) | the light sensor's bench, from SlimeEngine's Stage 6e | none |
| Compiling | An application on uwui must build from scratch in at most 60 s in debug and 10 min for shipping. An interface change must appear within 2 s. | `scripts/uwui-program.sh`, at each milestone on the high tier; it covers compilation only | within, for the builds: 47.4 s in debug, 63.0 s for shipping, 35.5 s in release; once `main.rs` is touched, 0.3, 35.1 and 1.0 s (`d4777d1`, 2026-12-30, 188 crates, 6 jobs). The system's preferences add 5 crates and 0.4 to 2.9 s. An interface's change: not measured before [live reload](rules/reload.md) |
| Hours without a crash | at least 99.9 % of an application's hours of use without a crash, no work lost after one ([ADR-0215](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0215-the-engine-measured-against-the-market.md)) | the hours and crashes counted on the machine | none |
| Agents | at the public launch, an *agent bench*: a screen from a mock-up, a feature added, a bug fixed, a port to the web, given to the same agents in the same words with uwui and with GPUI and gpui-kit, Flutter, Compose, Electron, Tauri and Slint; at least the best rival's success, on fewer tokens; provisional ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md)) | success, tries, tokens and time, with the models, their versions and the date | none; [`benches/agents`](../benches/agents/README.md) gives uwui's own, before any rival's |

A budget lives in the repository of the code that it judges: those of SlimeEngine's editor and games are in
[its quality bar](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/quality-bar.md), measured again each time it takes a new commit of
uwui.

### A change seen

From a change's save to the frame that shows it, on a Ryzen 7 5800X in November 2026. uwui's are its prototypes', on Slatty's library, its state kept, up to the display list and without a window; for a function's body, `dx` ran as an author runs it,
and for a file, a thread stood for the tool that will watch it. The rivals' are whole, on their "Hello, World!", which holds no state, in debug with full debug information:

| What changed | uwui's prototype | The rivals |
|---|---|---|
| A style or a layout, read again without compiling | 14 ms and 9 ms in debug; 2.9 and 1.8 ms in release | Dioxus's RSX 39 ms; Slint 307 ms; Makepad, never shown, perhaps because the reference stands outside its workspace |
| A function's body, compiled | at 21,165 lines, 1.68 s with line tables alone, 2.04 s, over the budget, with full debug information; at 12,988, 1.15 s with it | Flutter 154 ms, its virtual machine loading the library again; Compose 460 ms; GPUI 618 ms; Dioxus 648 ms; Iced 1,303 ms |

These are figures, not budgets: the budget is the 2 s above ([each reload, its versions and its method](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#the-rivals-reloads-2026-11-07)).

## Architecture and stability

Realistic changes and failures, each with what it must leave true and how that is checked. A change is checked by
tracing it through the code, never by building a future feature; a failure by a test where one can run it. Those that
judge SlimeEngine's code are [in its quality bar](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/quality-bar.md#architecture-and-stability).

| Scenario | It must leave true | Checked by | State |
|---|---|---|---|
| A new major version of parley, taffy, accesskit or rmcp | the change stays in the crate that wraps it: the text and layout in `uwui`, accesskit in `uwui-accesskit`, rmcp in `uwui-mcp` | `scripts/check.sh lint`, by `cargo tree`, for rmcp, accesskit and what the core depends on; review for the rest | contained; accesskit and rmcp, which SlimeEngine uses too, move on both sides, here first |
| The GPU's device lost in the middle of a frame | the run goes on, on a new device, or stops with an error past its bound | `uwui-desktop`'s tests of losses, on lavapipe, WARP and Metal | met; that nothing holds the old device is not checked |
| A document of an older version: a layout, a theme, a style sheet, a table of shortcuts | read, migrated, or refused and set aside; never lost | a fixture of each version, in CI | met |
| A tool that floods the channel for agents | the program's frames within their budget, its memory bounded | `uwui-agent-channel`'s tests | met, within estimated bounds |
| An element added outside its crate | added without editing a central list | `crates/uwui/tests/behaviour`, whose widgets stand outside the core | met for one that measures, draws, takes a press, a key or a value, and that a sheet styles with properties of its own; what the others lack comes with [Stage 1](rules/behaviour.md#not-built-yet) |
| uwui released apart, SlimeEngine on an older release | the tools of either release drive a program of the other | nothing yet | not met: a tool refuses a program that serves another version of its family, until [ADR-0278](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0278-families-versioned-by-major-and-minor-tools-speaking-several-majors.md) is built |

## Without a figure

- WCAG 2.2 at level AA, checked: screen readers on every platform, the whole application by the
  keyboard, contrasts checked in CI, touch targets of 48 dp at least.
- Reduced motion and reduced transparency; effects lightened on modest hardware and on battery.
- Every writing system, layouts mirrored for right-to-left.
- The same tests on a series of headless compositors, Yuna, sway, KWin, Mutter and X11 through
  Xvfb, and on Windows and macOS, in CI
  ([ADR-0195](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0195-a-series-of-headless-compositors.md),
  [ADR-0395](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0395-the-engine-keeps-its-series-of-compositors-on-its-own-copy-of-the-tools.md)).
- Variable refresh rates, checked by hand: no headless compositor emulates them.
- macOS built and tested in CI on Apple's chips, its window alone at the 1.0: no key is read there, and
  the 1.0's documents say so ([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)). Its checks by hand, on a Mac with Apple's
  chips, never in a virtual machine, come with the rest of it
  ([ADR-0196](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0196-checks-by-hand-on-macos.md),
  [ADR-0233](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0233-uwuis-platforms-apples-chips-ios-and-the-tvs.md)).
- uwui's core built for the web in CI, so that nothing closes the way to it; the web itself at Stage 5b,
  through WebGPU alone.
- Colour: one way to blend, in sRGB's encoding, on every target; SDR white at 1.0, the display's
  headroom applied at the end; a colour description on every surface, image and plane; floats
  only while content asks; headroom and floats come with HDR images, after the 1.0 ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md)).
- Blind tests by people, at the public launch: an application's captures compared with its rivals' without knowing which
  is which ([ADR-0215](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0215-the-engine-measured-against-the-market.md)).
- No look imposed: each root names its look or names none, never by default
  ([ADR-0226](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0226-an-application-started-in-one-call-each-root-given-its-look.md),
  [ADR-0356](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0356-one-base-look-in-uwui-every-other-look-its-programs.md)).
- The base look's images of reference run in CI: a change that breaks one is refused.
- A user's agents: consent agent by agent, each action through the interface's own commands, undone
  and logged, no secret given ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md)).
- Content from outside read within limits of size, memory and time, fuzzed, and never crashing.
- No telemetry: uwui sends nothing over the network of its own accord.
