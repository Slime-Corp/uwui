# Screen readers

Concerns: `crates/uwui-accesskit`, `crates/uwui-windowing/src/readers.rs`, `crates/uwui-windowing/src/windows/reader.rs`, `crates/uwui-desktop/src/readers.rs`

How a program that reads the screen aloud, as Orca on Linux or Narrator on Windows, follows an interface of uwui's and acts in it. The core says in its own words what its elements mean;
`uwui-accesskit` gives it to the system's service, AT-SPI on Linux and UI Automation on Windows, through AccessKit, a library that uwui
[replaces one day](independence.md). The *host* runs the interface, as uwui's desktop host; a *target* is a window or an image that it draws into; the *layer*, `uwui-windowing`, holds the
windows.

## Who does what

- **AccessKit lives in `uwui-accesskit` alone (owner),** its translation and its adapters for each system, and none of its types is shown: a bridge of uwui's own takes its place there, and
  neither a program nor another crate changes. The crate speaks the words that the core has already, `MeaningChanges` and `Role`. Refused: a neutral tree between the translation and
  adapters kept in the layer, a second list of roles to keep equal to the core's, each update turned twice; and the core's words moved into `uwui-types`, a large change of the core that
  freezes more types at the 1.0. Checked by `scripts/check.sh lint`, by `cargo tree` and `scripts/shown.py`.
- **The core names no screen reader.** What it tells, `MeaningChanges`, serves [agents](agent-interface.md) too and, later, a game that reads its menus aloud.
- **The layer passes on what the platform alone tells** (`ReaderBridge`): the window made, with its handle on Windows, the keyboard's focus, its place on X11, `WM_GETOBJECT`, its end. It knows
  neither the interface nor what serves the readers. The host joins the two.
- **An application is readable without its author asking for it (owner):** uwui's desktop host always gives its windows a bridge. Refused: a cargo feature, by which a program would be read by no one,
  forgotten. [The engine's host](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/engine-host.md) has one, which games leave out.

## What they are told

- **One tree for each window:** the elements of its target alone, below the window's own node, and that target's focus, taken after that target's frame, which lays them out.
- **What changes an element's meaning marks it:** its role, its name, its value, its states, its actions, its bounds, its path or its children. A change that marks nothing is not told.
- **Each reader follows its own changes.** A *reader of meaning* is registered on one target (`Ui::add_meaning_reader`); what it takes is still there for the others. Its first changes hold the
  whole tree. So do the next ones after a modal root, one that blocks those below it, opened or closed on its target, or once more marks wait than a bound. An interface holds 64 readers at most.
  The waits of agents have [readers of another kind](agent-interface.md).
- **Nothing is marked nor sent while nobody reads:** the reader of meaning is registered once a screen reader asks for the tree, and let go when none reads any more. Windows never tells that: a
  window read once is given its updates until it closes.
- **At rest on Linux, no thread wakes,** whether a screen reader reads the window or not. The adapter's libraries hold to it only with `blocking` below 1.7
  ([debt](../debt.md)). Checked by `scripts/screen-reader-check.sh`. On Windows, uwui's threads do not wake either, but once a window was read, a worker of the system's own pool runs now and
  then, which uwui cannot stop.
- **A number names one element, or one run of a field's text, for ever:** the interface never gives it again (owner).
- **A field gives its text by *runs*,** pieces of a line in one direction, with the place of each character, the start of each word and the selection. Without them, a screen reader names the
  field and reads nothing that it holds. [A secret field](fields.md) gives none.
- **An update made must reach the adapter:** the next one names nodes that it alone gave, and AccessKit panics on a node that it does not know. One call makes and gives it
  (`ScreenReaders::tell`).
- **What the person uses is never announced for having changed.** A notification is, and [the question about an agent](agent-rights.md): a role decides it, never what an element takes at that
  moment, or a dialog that opens would have the buttons below it said.

## What they do

- **What a screen reader does is the person's act.** It goes through the interface's calls, as the person's input does, after the rest of the turn's input and before the agents' requests: so an
  answer to the question about an agent, or a *Detach*, holds for what an agent asks at the same turn. It carries the host's time: at rest, no frame has told it, and a button that refuses the
  first half second after it shows, as that question's, would refuse for ever.
- **An action is done only** if it names the window's tree, an element of the window's target, and what that element takes now (owner). Nothing tells which update it was asked on, since no
  platform does: a screen reader may still act on an element that changed since the person heard it ([debt](../debt.md)). Refused: updates numbered, which catch the last frame's changes alone.

## The bridge and its window

- **A bridge opens before its window shows, and closes before the window is destroyed:** Windows may ask at any time between.
- **The bridge answers alone, the host at its next turn.** What is asked is kept, 256 actions at most, and the loop woken. Until the host gives the tree, the window holds nothing on Windows, and
  is not there on Linux. Neither the layer nor the bridge holds a borrow or a lock of its own that a call back into the window could want.
- **A panic of AccessKit's does not end the program,** and the log tells it once: from any call on Linux, from the announcement of an event on Windows. There, an update that uwui made wrong
  still ends the run.

## Not built yet

- **uwui's own bridges:** Linux's and Windows' [before the 1.0](../ROADMAP.md#uwuis-own-parts), each once it [has proved itself](independence.md#the-proof). Until then, AccessKit's adapters serve.
- **macOS:** VoiceOver, at [M6d.7d3](../plan/m6d.7d3.md), after uwui's 1.0. Until then no screen reader reads uwui there.
- **Android and the web,** with [uwui's Stages 5 and 5b](stages.md), never through AccessKit (owner). On the web, a hidden tree of the page's elements with ARIA roles, for what is in view; the
  fields that the system's keyboard needs live in the same tree.
- **WCAG 2.2 at level AA, checked:** screen readers on every platform; the whole application by the keyboard; contrasts checked in CI; touch targets of 48 dp at least. uwui's
  [roadmap](../ROADMAP.md#4-stages) checks it before the 1.0. Today, CI checks the contrasts of what the agents' prompt and mark show, no others.

## See also

- [What agents see of an interface](agent-interface.md): what an element's meaning holds
- [When uwui's desktop host draws](frames.md): a hidden window that a screen reader reads
- [Checks and CI](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/ci.md): the check that reads a program as a screen reader does
