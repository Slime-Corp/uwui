# Architecture

One page for who has never seen the code. The rules and their reasons are in [`rules/`](rules/README.md); the contracts, in the
code's documentation; each crate's role, dependencies and entry points, in its README.

## Parts

A Rust workspace holds uwui's crates and its [benchmarks](../benches/README.md). A *host* is the program that calls uwui: it owns the
window, the GPU and the main loop, and gives uwui what happens in them. uwui has one of its own for the desktop; SlimeEngine is
another. From the bottom up:

- **What everything shares, depending on nothing:** `uwui-types`, a colour, a person's input and preferences, the host's times
  and a window's frame; `uwui-kdl`, the reader of KDL, the notation of uwui's documents; `uwui-xml`, the reader of XML, which nothing
  of uwui's programs uses yet and Yuna does; `uwui-dbus`, the client of D-Bus on Linux; `uwui-x11`, X11's messages and its
  connection, which nothing uses yet either; `uwui-x11-generator`, a tool, writes those messages from the protocol's descriptions; `uwui-macros`, the derives of a style's typed declarations and of the properties that a widget's kind has of its own; `uwui-agent`, the messages between a
  program and an AI agent's tool, without input or output.
- **The core:** `uwui`, the tree of elements, their styles, layout, text, input and meaning. It gives a *display list*, what a frame
  shows, and draws nothing. With its feature `unstable-agents`, it answers an agent about the interface.
- **The widgets:** `uwui-components`, each written on the core's public contract, `uwui::behaviour`, as a program's own would be. Only its check box is there yet; the others are still in the core.
- **Heavy work:** `uwui-work`, by which a task of the interface awaits what another thread computes. It depends on nothing, and nothing on it: a program asks it.
- **Testing:** `uwui-testing`, which drives a program without a window, as a person would, and reads it. A host opens its programs for it.
- **Drawing:** `uwui-render`, which draws display lists on a device that its host lends, through Vulkan, Direct3D 12, Metal or the
  browser's WebGPU, each a feature.
- **Reading and driving:** `uwui-accesskit`, the interface's meaning given to the system's screen readers, which alone names AccessKit; `uwui-agent-channel`, the sockets and pipes by
  which an agent's tool attaches to a program; `uwui-mcp`, the tools of an MCP server.
- **Hosted by a compositor:** `uwui-hosting`, the contract by which Yuna will draw its own interfaces with uwui on its GPU's device: its types, a stand-in for each side and the cases that try
  them, on `uwui-types` alone. Neither side uses it yet.
- **What the system says:** `uwui-system-preferences`, a person's preferences read from the system and followed, on `uwui-types` and
  `uwui-dbus` alone, for any host.
- **What a program asks of the system:** `uwui-system`, the program's name and its one connection to the desktop; on it, a crate for each function,
  `uwui-file-dialogs`, the system's windows that choose files, `uwui-one-instance`, a second start that gives way to the first, `uwui-notifications`, the system's notifications, and `uwui-tray`, the program's icon in the tray. A program without uwui's interface may use them; the desktop host turns them for an application.
- **The desktop:** `uwui-windowing`, a window, its input and the display's signal on each system, which knows neither the interface nor
  the GPU; `uwui-desktop`, the host on it, for an application on uwui alone.

## Who may depend on whom

A part depends on those above it in that list, never on those below, and there is no cycle. `cargo tree -p <crate> --depth 1` gives those of a crate.
`scripts/check.sh lint` holds what matters most:

- No crate depends on SlimeEngine, nor on wgpu.
- The core depends on neither the libraries of windows nor those of the GPU, its tests included.
- `uwui-components` knows `uwui` alone, and the core knows no component.
- `uwui-system-preferences` knows of uwui's crates `uwui-types` and `uwui-dbus` alone, so that SlimeEngine's host reads it too.
- `uwui-system`, `uwui-file-dialogs`, `uwui-one-instance`, `uwui-notifications` and `uwui-tray` know neither uwui's interface, nor its windows, nor its GPU. On Windows, a window that is never shown is their own.
- `uwui-hosting` knows `uwui-types` alone: neither uwui nor a binding to Vulkan.
- `uwui-windowing` knows neither `uwui` nor the GPU, and `uwui-desktop` alone is built on it.
- `uwui-desktop` speaks to a system through its layer only, but for the GPU, each graphics interface within one module of `src/gpu/`.
- A program holds no compiler of shaders where its shaders are kept compiled, no MCP server, and nothing that serves agents unless it asks
  for `uwui-desktop`'s feature `agents`.

## Main flows

- **A frame.** The host gives the window's events, then the time, and asks `Ui::frame`. The tree runs again the closures and the
  builders that follow a [signal](rules/state.md) that changed, styles and lays out what they touched, and gives a display list; `uwui-render` draws it into the window's image. Nothing
  changed: no frame, and the loop sleeps.
- **A wake without a frame.** A timer ends, or another thread sends a message and wakes the host, which has the interface settle: its [tasks](rules/tasks.md) run, then the closures that follow what they wrote. A frame
  follows only where that shows in a window that someone sees.
- **An input.** An event reaches the element under the pointer or in focus, which answers at once whether it took it. What the person did
  becomes an *action*, which its element's handler takes, or which the program reads from a queue at its next turn, and which writes its signals.
- **A style.** Style sheets and themes are read from KDL, checked, then resolved for each element: its kind's defaults, the rules that name
  it, its own style written in code, its states.
- **A preference of the system's.** The settings portal's signal wakes the host's loop, which watches its socket, or Windows' own word, on a thread of Windows'; the host completes what the
  person chose in the application with it, and gives both to the interface before the program's step.
- **A screen reader.** After a frame, `uwui-accesskit` gives the system what changed of the interface's meaning; what a reader asks comes
  back as an input would.
- **A test without a window.** `uwui_desktop::testing::open` starts the application on a platform that is simulated: the same session, the same
  order of calls, a clock that the test moves. `uwui-testing` gives it a person's input; a picture is drawn into an image, only when asked.
- **An agent.** A tool attaches through `uwui-agent-channel`, the person lets it in, and its requests are answered between frames, within a
  share of each. What it does to the interface follows [rules of its own](rules/agent-acts.md).

## Where to start reading

1. The [`README.md`](../README.md), then the example `application`, `crates/uwui-desktop/examples/application.rs`: a program on uwui, whole.
2. `crates/uwui/src/lib.rs`, then `src/tree.rs`: what an interface is.
3. `crates/uwui-desktop/src/lib.rs`: how a program runs.
4. The README of the crate that you are about to change, and the pages that `scripts/rules.py <path>` names.
