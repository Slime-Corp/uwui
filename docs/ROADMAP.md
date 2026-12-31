# uwui's roadmap

uwui's direction: what it is, the decisions still open, and its stages. What it is held to is in [the quality bar](quality-bar.md). The ADRs linked below by their numbers are records of past decisions, kept in
[SlimeEngine](https://github.com/Slime-Corp/SlimeEngine)'s repository, where uwui was written until
2026-12-28; the rules in force are in [`rules/`](rules/README.md). What works today, platform by platform, is in [`platforms.md`](platforms.md).

Update this file when a stage is reshaped or an open decision is taken.

## 1. What uwui is

A UI framework in Rust, GPU-rendered, under MIT OR Apache-2.0. Its 1.0 is for its owner's own
projects, on Linux, Windows, Android phones and the web; the public launch, macOS whole, televisions,
iOS and tvOS come after it ([ADR-0399](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0399-pluto-on-its-three-platforms-before-the-engines-editor-and-yuna-move-onto-uwui.md),
[ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)).

- The base of its owner's applications, and of the editor and games of SlimeEngine, which
  depends on uwui, never the reverse; and of the owner's desktop: its shell, Hollow, its login and
  lock screens, and what its compositor, Yuna, draws itself, on a Vulkan device that Yuna lends,
  a failure of uwui never taking Yuna down
  ([ADR-0266](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0266-uwui-targets-the-owners-shell-its-lock-and-login-screens-and-what-yuna-draws.md),
  reversing [ADR-0199](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0199-uwuis-targets-tools-and-references-narrowed.md)'s
  first decision).
- Embedded in a host that calls it: its core never owns the event loop, and runs without a window
  or a GPU.
- Drawn with its host's GPU, by each system's own graphics interface: Vulkan on Linux, Direct3D 12 on Windows,
  Metal on macOS, the browser's WebGPU ([ADR-0400](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0400-the-gpu-reached-directly-uwui-then-the-engine-leave-wgpu.md)).
  A host lends its device by the system's own handles, and either submits what uwui records, or takes the images
  that uwui draws and submits itself. uwui never sets a callback or a handler on a device that it is lent. A host
  that opens its own device, as uwui's desktop host does, handles its loss. SlimeEngine alone still draws uwui with
  wgpu, by a half that it keeps, until just before its editor's port
  ([ADR-0406](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0406-wgpu-out-of-uwui-the-engine-keeps-the-half-that-draws-uwui-with-it.md)).
- The same look on every platform; the behaviours that each platform's users expect. uwui ships one
  sober look, a start, and its components work with none; every other look is its program's
  ([ADR-0356](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0356-one-base-look-in-uwui-every-other-look-its-programs.md)).
- General needs alone: a component that one program asks, a terminal or a view of conversations, is
  built by that program on uwui's public contract
  ([ADR-0355](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0355-a-heavy-component-built-by-the-program-that-asks-it-on-uwuis-public-contract.md)).
- One code for Linux and Windows, no line written for one of them.
- Never aimed at one maker of GPUs, nor is any application on it: it asks the device what it can do
  ([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)). Really run on AMD's GPUs and on two drivers that draw on the CPU,
  lavapipe and WARP; NVIDIA's and Intel's untried.
- Read and driven by agents, through one core for agents and its MCP server; a user's own agents
  use a finished application through the actions that it declares once ([ADR-0213](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0213-uwuis-reach-its-lead-its-themes-and-agents.md), [ADR-0218](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0218-one-core-for-agents-in-uwui.md)).
- Paid for by its patrons, through GitHub Sponsors or Open Collective, from its public launch; no
  other paid offer ([ADR-0214](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0214-the-engine-under-a-licence-of-its-own-with-a-royalty.md)).
- Announced after its 1.0, then judged as a whole against GPUI with gpui-kit, Flutter and
  Jetpack Compose, SwiftUI, Electron and Tauri, Qt, Slint and Rune.
- To be made of its own parts, almost to the end: text, boxes, screen readers, images, the names of the
  systems' functions, each in a library's place once it is at least as good ([the rule](rules/independence.md)).

## 2. Quality bar

In [a file of its own](quality-bar.md): the references, the screens of reference and their bar, the machines, the budgets with the latest figure of each.

## 3. Open decisions

| Topic | Candidates | Decided at |
|---|---|---|
| Games' interfaces on uwui's core with a layer of the engine's, or a framework of their own | the core, the direction that [SlimeEngine's ADR-0209](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0209-platforms-the-editor-and-agents.md) takes, confirmed by [the engine's measure](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/uwui-needs.md#the-measure-of-games-interfaces) | Stage 2's end |
| How vector shapes are drawn | by measurement: tessellated on the CPU, distance fields, or stencil then cover | as Stage 2 opens, timed on the Steam Deck |
| The fifth screen of reference | Stage 2's pause menu, or Opium's song playing | Stage 2's start |
| What the pause menu may cost | a budget apart from the HUD's: the game behind it is still | as Stage 2 opens |
| The components held by the freeze | the core alone is frozen; which components follow, and when, by their use | the 1.0 |
| iOS, tvOS and Android TV | with Aerith, once Apple's review accepts a minimal build of it ([ADR-0233](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0233-uwuis-platforms-apples-chips-ios-and-the-tvs.md)) | after the 1.0 |
| Glass over a plane that uwui cannot read on Apple's platforms | the system's glass as one step of the fallback, taken by the owner ([ADR-0235](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0235-content-from-outside-the-tree.md)) | after the 1.0, with the whole element |

## 4. Stages

### The stages to the 1.0

Decided on 2026-12-24 ([ADR-0354](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md)), their order on 2026-12-27: Pluto first, on its
three platforms
([ADR-0399](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0399-pluto-on-its-three-platforms-before-the-engines-editor-and-yuna-move-onto-uwui.md)). The
stages keep their numbers and run in the order of this table. A stage ends when a program runs on it. Sizes are
estimates in milestones, a program's own port apart; Stage 6d did 94 in 48 days, several sessions at once.

| Stage | It ends when | Size |
|---|---|---|
| Before | uwui's code is here, since 2026-12-28; the contract with Yuna is written, [ADR-0359](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0359-the-contract-between-uwui-and-yuna-the-gpu-lent-the-images-and-the-failures.md); the owner's machine is calibrated | 2 |
| 1. Writing an application | "Hello, World!" and Slatty's library take no more code than with GPUI, and one value changed draws one element again | 33 to 35 in sequence, 4 beside |
| 4. Pluto on the desktop | it holds no egui, at least as good as today | 10, 3 for its effects, and what else it takes from 2 and 3 |
| 5. Pluto on Android phones, uwui tried first on the Pixel | at least as good as its Kotlin application | 12, 3 for its effects, and the trial |
| 5b. Pluto on the web | the desktop's interface runs in a browser, on Pluto's server | not estimated |
| Then: SlimeEngine ported, in its repository | its editor runs whole on uwui | not estimated |
| Beside it: uwui hosted by Yuna | a real interface shows in Yuna | 3 |
| 2. A game's interface | a HUD and a pause menu by gamepad alone, within their budgets; the owner judges the menu | 29, less what 4 took |
| Then: a trial, thrown away: a plane under glass | its report | with the Pixel's, 4 |
| 3. Slatty | it runs on uwui on Linux and Windows, at least as well as today | 12, less what 4 took |
| 6. Opium on the desktop, then the 1.0 | it runs on uwui, and no program asked a break of the core for four weeks | 8 |

SlimeEngine moves its editor, its games and its examples to uwui once, after Stage 5b, then at each later stage's
end; until then it keeps the uwui of its move, and takes only the fixes that it needs.

### uwui's own parts

Decided on 2026-12-28: [what uwui writes, and what proves it](rules/independence.md). Pluto comes first; what would
delay it waits. The sizes are rough estimates in milestones, added to those above; the trial that opens each part
corrects them.

| When | What uwui writes | Size |
|---|---|---|
| Before Pluto on the desktop | interfaces of uwui's own over text, D-Bus and screen readers, so that what is under them changes later, and over images with Stage 4; parley raised to 0.14 with the long texts by paragraph, already planned | within Stage 1: 1.12, 1.13 and two beside it |
| With Stages 5 and 5b | Android's bridge to screen readers and the web's, never through AccessKit; Android's fonts found through its own interface, and its functions' names; emoji of `COLR`'s second version | 7 to 12 |
| Between Pluto and the 1.0, beside the rest | D-Bus's encoding and Linux's bridge, then Windows'; text's layout; Unicode's algorithms; glyphs drawn, with Stage 2; JSON, the log, the small parts | 45 to 80 |
| After the 1.0, before the public launch | macOS's bridge, with the rest of macOS; boxes; fonts read and found; images; the names of the systems' functions; the shaping of text, last | 100 to 190 |

That is some 150 to 280 milestones, more than all the others to the 1.0, which therefore comes later and still holds
libraries of others; what it freezes does not show them. Refused by the owner: text's layout before Pluto, which would
wait 10 to 20 milestones for a gain hardly seen; and all of it before the 1.0.

Parts that Yuna needs too are born here, under uwui's licences. It needs two of them first: [X11's wire](../crates/uwui-x11/README.md), done, and the reader of the
descriptions of Wayland's protocols ([its plan](https://github.com/Slime-Corp/Yuna/blob/6c10a91797507f678fe80f71116b2e111b2e64aa/docs/plan/README.md)); it moves
onto [the client of D-Bus](rules/dbus.md), written here from its own, in a task of its own.

SlimeEngine takes modules from here too, each a crate without uwui's core
([its rule](https://github.com/Slime-Corp/SlimeEngine/blob/f905c389/docs/rules/engine/independence.md#the-boundary)). The first project that needs one writes it.

- Among the parts above: the log, errors, JSON, PNG and JPEG. It also asks of the log *spans*, stretches of time that a
  profiler reads, cheap enough to stay in a shipped game; and of PNG, 16 bits a channel beside 8.
- New here: gamepads, and the output of sound.
- When: the log, gamepads and sound at the engine's Stage 7, most likely written by SlimeEngine; JSON before its reading of
  glTF; images later.

### What comes first

The three costliest things to change after the freeze come first: the element's contract, the boundary between
the tree and the renderer, and styles.

### Stage 1: writing an application

**Goal.** A person or an agent writes an application, and a component of its own, more easily than with
GPUI and gpui-kit, in Rust. Cut on 2026-12-29 with the owner; [the plan](PLAN.md#stage-1) lists its milestones, each with its file.

- *Foundations*, 1.1 to 1.4: types that may grow, a closed display list, a program tested without a window, a bench of the agents that write with uwui.
- *State*, 1.5 to 1.7: [signals](rules/state.md), [tasks and live values](rules/tasks.md); [who caused](rules/agent-acts.md) each change.
- *The contract*, 1.8 to 1.11: [a widget that a program writes](rules/widgets.md) can do all that uwui's own can; [parts and looks](rules/parts.md).
- *Text and input*, 1.12 to 1.16: [messages, long texts](rules/text.md), [pointers](rules/input.md), [the field](rules/fields.md).
- *Lists and layers*, 1.17 to 1.20: [one list](rules/lists.md), [layers](rules/layers.md), then Pluto tried on Linux and thrown away.
- *Components*, 1.21 to 1.25: every kind moved onto the contract, in a crate apart; the old way closes.
- *What a frame costs*, 1.26 to 1.29: [what changed, and nothing else](rules/tree.md), the canvas included. 1.28 and 1.29 may be two each.
- *The end*, 1.30 to 1.33: uwui's one look, [`uwui-app`](rules/start.md), the reference for agents, two programs.
- *Beside*: uwui's client of D-Bus, its interface over screen readers, [the system's preferences](rules/preferences.md), a theme's change seen at once.

It was estimated at 16 on 2026-12-24, before a core that every kind leaves, long texts, D-Bus, a bench of agents and a
frame that follows what changes were decided. Refused by the owner: all of Stage 1's first list before Pluto, some 40 milestones,
built without a real program to judge it.

**Exit.** "Hello, World!" and Slatty's library, written on it, take no more lines nor concepts than with
GPUI and gpui-kit, counted as [the ideal code](ideal-code/README.md) is; no widget of uwui's is left on the old way; one value changed in an
inspector written on uwui alone draws one element again, and [what a frame visits](rules/tree.md) follows what changed, one item sent for each box, shadow,
gradient, image and glyph that did.

### Beside Pluto: what Stage 1 left

Put off by the owner on 2026-12-29, since Pluto starts without them. Each is a milestone or two, done while Pluto is written unless it says otherwise.

- **Touch**, before Stage 5: gestures, inertia, the long press; the trackpad's pinch and rotation.
- **What agents see**: a capture of the window that leaves out what is the person's, refused until then; an act refused when the element
  changed since it was read; a server of uwui's own that starts the program that it drives.
- **The agents' protocol**: major and minor versions; the bounds of memory in the core; the pages of a list, the waits, a cancel, the time that requests take from a frame.
- **Rust's code reloaded** while the program runs, by [`uwui dev`](rules/reload.md), on Windows and in the engine's host too.
- **The kit of images**: every component in each state, density and direction, at 200 % too, compared in CI.
- **Fuzzing guided by coverage** in CI, KDL first; one crate that writes files safely.
- **What the desktop host lacks**: a scale for each display on X11, a second seat, the cost of many windows, the middle button's paste, a program that draws while covered;
  on Windows, the battery saver's state read, and a restart after an update.
- **With the first program that needs them**: the density for a couch, forced colours.
- **Before the engine's editor**: the colour picker, and the units and calculations of the field of numbers, taken out at 1.15.
- **As Stage 2 opens**: paths, a mask and a blur timed on the high tier and on the Steam Deck, from which its budgets are set.

### Stage 4: Pluto on the desktop

**Goal.** The owner's daily tool. The first program after Stage 1; the heavy components are Pluto's own
([ADR-0355](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0355-a-heavy-component-built-by-the-program-that-asks-it-on-uwuis-public-contract.md)).

- Text styled by ranges.
- Images read from files or received, decoded away from the interface's thread, in a cache bounded by memory that
  frees the GPU's; textures updated at each frame.
- Short motion: a place, a size or an opacity that moves and stops without a jump.
- Three effects that Pluto draws, built before its screens, so that none is taken up again for its look: gradients of
  several stops, straight and radial, dithered, with a grain; a straight fade at the edge of what scrolls, over a
  ground that is not one colour; motion that lasts, at a capped rate, still while saving power. Each has a plain
  form for a modest machine, for saving power, and for less motion or transparency. The rest at Stage 2.
- The system: notifications with an image, the tray, choosing files, one instance, an adapter for tokio; each a
  crate apart from the core.
- Text selected and found across a long list's rows, built or not; text with elements within its lines,
  a dialogue of a game's among its uses; a grid of glyphs drawn fast; popups anchored to a range of
  text; the same view shown twice. The prototype's `mentions` and `twice` pass.
- An image from outside that takes the pointer, the keyboard and an input method, and gives its own
  tree of meaning.
- A sidebar, tabs, stacked screens; forms; settings, and a window's state kept; dragging between
  programs, links, a start with the session.
- A view that pans and zooms, for graphs and trees of skills; one simple chart.

**Exit.** Pluto's native client holds no egui, and is at least as good as today on each figure measured
before its port; a conversation of 5,000 messages scrolls within the
display's rate at the 99th percentile.

### Between Stages 4 and 5: only what changed is drawn

Three milestones, estimated: Linux and Android; Windows and the web; the energy measured.

**Goal.** A caret, a spinner or a bar costs the area that it covers, not the window. The canvas keeps its items since [1.29](plan/1.29-canvas-keeps-its-items.md); it then
draws the changed area alone and names it to the compositor. In a prototype, one bar's GPU time fell from 65–89 to 6.6 µs ([figures](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/measurements.md#an-indicator-that-moves)).

- Linux and Android: Vulkan's incremental present. Windows: `Present1`'s rectangles. The web: a texture kept, then copied.
- macOS: no such call was found on a `CAMetalLayer`; several layers, as Firefox does, with the rest of macOS.
- On a phone's GPU, which draws by tiles, reading the old image again may cost more than drawing it: measured first, and
  left out where it loses.

**Exit.** The energy of a small motion in a large still window, measured on the owner's Pixel and on the modest laptop, is
lower than with the whole window drawn; the image is the same, to the pixel.

### Stage 5: Pluto on Android phones

**Goal.** One interface's code for the desktop and the phone, a phone's screens apart. First, a trial thrown
away, with its report: uwui on the owner's Pixel, in an Android view that a Kotlin activity holds, a blur timed on it.

- The core of the desktop host, which knows no platform, first takes a crate of its own. [MyGo](https://github.com/egoist/mygo) is read before for its contracts with the platforms and
  its delivery: the policy in the core, tried on a host of test; the host waited for before the application goes to the background or loses its surface; a surface shown, hidden and
  made again; low memory.
- A phone's life cycle is tried early, on a host of test, and a page's before Stage 5b.
- The host, an Android view, which Opium's Kotlin application can hold too; the surface lost and made
  again; the system's keyboard; Back, predicted; TalkBack; one pane or two; notifications.
- Fonts given as bytes and loaded when a text first needs them, with a fallback for each writing system.
- The physics of scrolling, the handles of a selection and the vibrations that Android's users expect.
- Two effects that Pluto draws, each with its plain form: what lies behind a held element blurred, the element kept as
  an image and scaled; motion that follows the finger, let go without a jump.

**Exit.** Pluto's Android application on uwui, on the Pixel, at least as good as its Kotlin one on its
start, its frames, its memory and its power.

### Stage 5b: Pluto on the web

**Goal.** The desktop's interface in a browser, from the same views.

- uwui's host in a page, through the browser's WebGPU itself, without wgpu: a trial first, then the keyboard and input methods, the clipboard,
  a wake when the network speaks, nothing drawn at rest.
- Dictionaries of words loaded apart, which take 1.93 MB of the core's 2.35 MB compressed
  ([budget](quality-bar.md#budgets), provisional).
- Pluto's own part: its connection and its data through the browser, its server serving the page.
- WebGPU in each browser read again as the stage begins. On 2026-12-26, Chrome on Linux had it behind options with
  an AMD GPU, and Firefox on Linux in its nightly builds alone.

**Exit.** Pluto's desktop interface runs in a browser, on its server, within the web's budgets, which this stage
sets first.

### Then: SlimeEngine's editor, and Yuna

Once Pluto runs on the desktop, on Android and on the web
([ADR-0399](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0399-pluto-on-its-three-platforms-before-the-engines-editor-and-yuna-move-onto-uwui.md)).

**SlimeEngine ported,** by milestones of its own: its editor, its games and its examples on uwui as it is then,
with the versions of accesskit and rmcp that it uses, the engine on Vulkan and Direct3D 12 itself by then. Exit: its editor and dev overlay hold no panel on the
old way, within their budgets.

**uwui hosted by Yuna,** beside it: drawn on the Vulkan device that Yuna lends, by the contract of
[ADR-0359](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0359-the-contract-between-uwui-and-yuna-the-gpu-lent-the-images-and-the-failures.md);
Yuna owns the loop, the images, the clock and the focus, uwui never waits, says when it next wants a
frame, draws with fewer effects when asked, and a fault of its own leaves Yuna running. Live windows
inside an interface come later, with Yuna's overview. Exit: the choice of what to share, Yuna's first interface, shown in Yuna on a
list of windows made for the test.

### Stage 2: a game's interface

**Goal.** Menus and HUDs as strong as the four families of reference, at a cost that the game does not
feel, by gamepad alone. On a scene that stands for the game's, in this repository, which lends its
device and its pass, so that uwui waits for no game.

**First half, drawing and motion,** on the gradients, the fade, the blur and the motion that Stages 4 and 5 built:

- Drawing in the host's pass, at every frame; what lies behind read from the host's image.
- Transforms, of a group as of one letter; masks of any shape, animated; paths, and vector shapes that
  morph; blend modes; several shadows; an outline
  and a gradient on text.
- Any group drawn apart into an image of its own, kept while it does not change; what lies behind an
  element bent, tinted and lit, beside blurred: glass, a material of uwui's. The canvas draws them in passes
  ([ADR-0243](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md)). Its
  prototype's glass, four panels, kept 0.5 ms at 3840 × 2160 on what it adds to the frame; at 1280 ×
  800, its passes' boundaries alone went past the share of the RX 6900 XT that stands for the Steam
  Deck, 50 µs, so that it is timed on the Deck itself
  ([ADR-0245](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0245-the-interfaces-gpu-budget-counts-what-it-adds-to-the-frame.md),
  [measured](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/measurements.md#m6d4a-the-canvass-prototype)).
- The fifth screen of reference.
- Motion: transforms animated, curves and springs, delays in cascade, animations driven by
  scrolling, an element that becomes another, variable
  fonts whose axes move; effects stopped while the window has
  lost the focus, nothing drawn at rest.
- A motion's target named for good, and its time set from outside: SlimeEngine's timeline without code
  comes on it, at its Stage 9b.
- The time that motion reads ([ADR-0227](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0227-the-time-that-motion-reads.md)): each window's frame read at when it shows, given,
  predicted, asked, ready under a variable refresh, on the display's grid or simulated, never back; motion placed by its formula,
  no cap after a late frame; one clock of the host's that counts a suspend, and two types,
  `Instant` and `RootTime`; each root's time and speed, the application's motion and timers
  following it, hover, press, focus and uwui's own timings on the host's clock, a layer on the clock of the root that it opens over, a pause menu a root of its own; input's events in the
  host's clock, a fling starting at its input, a transition at its first frame; a motion asking for
  a frame when its drawing changes visibly, under a cap of one frame in n refreshes, halved for
  lasting motion while saving power. What code reads of the time, and the time of day, come at [1.6](plan/1.06-tasks-channels-live-values.md).
- What the contract's prototype tried of it, its branch `e1c-prototype`, passes: `group`, a widget in a group turned and scaled, and `seats`, two persons before one screen.
- Text revealed letter by letter after it is shaped, measured whole before.
- Images cropped to cover and cross-faded; an element that shows a 3D image of the game's.
- A switch for each effect, by tier and by the player, from the start.

**Second half, in the hands:**

- Gamepads, an input of the core as the keyboard is: plugged and unplugged, several at once, their dead
  zones and their repeat.
- Focus by direction: groups that let it leave, loop it or stop it, a neighbour named where geometry is
  wrong, the last child remembered, a list or a slider entered and left, where it goes when its element
  does. One focus for each player, each with their gamepad.
- Layers that say what they consumed, so that a click on a menu never fires; Back closes one.
- Hints that follow the device in use, without flicker; the game draws its buttons' images.
- Several roots in one frame, each with its clock, its scale and its safe area, for a shared screen; a
  smallest size of text for each form of screen, 9 px at 1280 × 800 on the Steam Deck, 12 advised.
- A press held to confirm; events for the game's sounds and vibrations: the focus moved, an action
  taken or refused.
- A root's tree of meaning read without a window, for menus spoken aloud.
- Games' screens in files, reloaded as they are saved ([ADR-0357](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0357-screens-written-in-rust-in-files-for-games-interfaces-from-uwuis-second-stage.md)), in KDL 2.0:
  a screen's elements, their names, classes and literal texts,
  the commands that a press runs and slots that code fills, no expression and no style; a named
  element bound by the view's code through methods that a macro generates, the compiler checking
  its names; a name keying its element, so that its state and its kept signals stay when an element
  comes before it; a kind of component from another crate named by its prefix and registered by
  that crate. A layout's change
  sent by `uwui dev`, the view's function not run again
  ([ADR-0225](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0225-layouts-written-in-kdl-reached-from-code-by-their-names.md),
  [measured](quality-bar.md#a-change-seen)).

Subtitles, buttons' images, names over characters and interfaces within the world stay the engine's
layer.

**Exit.** By gamepad alone, on the high tier at 3840 × 2160 and 240 Hz and on the Steam Deck: a HUD
within 0.5 ms of GPU, a pause menu written in files within its own budget, two players each with their
menu; the interface's share of the main thread, set as this stage opens; no allocation at a frame once
steady; the power of each effect measured, at rest and in motion; the owner judges the menu beside the references. Games'
interfaces on uwui's core are then confirmed, or not; an inventory and a dialogue come later, held to the
same criteria.

**Then, a trial thrown away,** with its report: a plane of video under glass, on Linux
([ADR-0236](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0236-one-trial-of-content-from-outside-for-aerith-and-magnolia.md)).

### Stage 3: Slatty

**Goal.** The owner's launcher, by mouse and from a couch.

- Shelves that scroll sideways, drawers, the dialogs that are missing; an inventory of 500 items by
  gamepad, on the same grid as its covers.
- A keyboard on screen driven by a gamepad; a radial menu.
- Translation through Fluent; every writing system, layouts mirrored for right-to-left.
- A window blurred over the desktop, a crate apart from the core.
- A secret's memory cleared after use and kept out of dumps, before the freeze.

**Exit.** Slatty on uwui in place of today's, on Linux and Windows, at least as good on each figure of its
screen of reference.

### Stage 6: Opium, then the 1.0

**Goal.** The music player on the desktop, its own Material 3 Expressive look built in Opium; then the
core frozen.

- Tables of 100,000 rows, a header that stays, columns moved and sorted; shapes that morph; the user's
  own agents, through the actions that a finished program declares.
- SlimeEngine's first game HUD, on the engine's layer; Stage 2's scene stands for it if no game has one
  yet.
- The API read against five programs, and against what Magnolia and Aerith will ask; WCAG 2.2 at level AA
  checked; the audit.

**Exit.** Opium's desktop runs on uwui at least as well as today; no program asked a break of the core for
four weeks after that; the core, the crates `uwui` and `uwui-types`
([ADR-0407](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0407-uwuis-crates-that-leave-and-their-names-one-crate-of-types-below-the-core.md)), then keeps semantic versioning: elements and their contract,
state, tasks, text, styles, focus and input, motion, roots and clocks, meaning. The renderer, the hosts
and the components keep versions of their own.

### After the 1.0

- **The public launch:** publication on crates.io, a site, a book, small finished applications; `uwui
  new`, `run`, `bundle` and `doctor`, `bundle` delegating to the tools that make each package, which each
  program makes itself until then; the gallery, the
  same application written with each rival, the agent bench; outside contributions and patronage opened.
- **Hollow:** surfaces of the layer shell and of the session's lock, their popups, an input method's
  client, a calendar, suggestions
  ([ADR-0266](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0266-uwui-targets-the-owners-shell-its-lock-and-login-screens-and-what-yuna-draws.md)).
- **macOS's rest:** the keyboard, a window's life, the bar, the clipboard, input methods and VoiceOver,
  the menu bar, packages signed.
- **With Aerith:** Android TV, iOS, tvOS, each with its trial; media keys and the system's player.
- The element for content from outside the tree: a plane by default, composed by uwui while an
  effect needs its frames, in step with the interface where the platform allows it, input, focus
  and accessibility forwarded, a budget of live planes, its API experimental until Aerith or
  Magnolia ships on it; frames decoded by the GPU shown without a copy, the player staying the
  application's ([ADR-0235](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0235-content-from-outside-the-tree.md)). HDR images, gain maps applied at the live headroom, and the rest of the colour model: floats only while
  content asks, wide gamuts in themes and images ([ADR-0234](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0234-uwuis-colour-model-before-its-api-is-stable.md)).
- **For the engine:** a component's parts in files before its Stage 8; a file written back by a tool,
  its order and comments kept, before its Stage 11; a timeline without code, with its Stage 9b.
- Opium on the phone, whose prototype waits for its desktop; whole Android applications without Kotlin.
- The renderer on the CPU; extensions in WebAssembly; the live inspector; updates of an application, at
  most an optional crate.

Withdrawn, back if a project of the owner's asks: AVIF, JPEG XL, HEIC, Lottie, spelling, a stylus's
pressure, the map, global shortcuts, one service of files and the network for every platform
([ADR-0353](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0353-uwuis-1-0-for-the-owners-projects-linux-windows-and-android-phones-what-waits-what-is-withdrawn.md)).
