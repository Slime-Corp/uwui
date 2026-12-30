# uwui-accesskit

uwui's interface over screen readers: what a window's part of an interface means, given to those that
read the window, and what they ask of it given back to the interface. AT-SPI serves them on Linux, UI
Automation on Windows, through AccessKit, which this crate alone names and shows nothing of: uwui's
own bridges take its place here one day ([the rules](../../docs/rules/accessibility.md)).

Any host of uwui uses it: uwui's desktop host, always. SlimeEngine's keeps an older commit, whose crate
gave AccessKit's tree to an adapter of the engine's own, until its port.

## Role

- Translates what one target's part of the interface means into AccessKit's tree (`tree`): each
  element that a person reads or uses, its role, name, value, states and actions, a field's text by
  runs of characters with its caret, below the window's node; a field of a secret, a password whose
  value is its mask, without runs. It reads the interface through its own *reader of meaning*
  (`uwui::tree::Ui::add_meaning_reader`): the whole tree when a screen reader asks for it, then what
  changed alone, each update after the target's frame.
- Does what a screen reader asks through the interface's calls, as a person's input does: a press,
  the focus, a value, a selection, a scroll, a section opened. A request is done only on the
  window's tree, on an element of its target, and on an action that the element takes now: a
  screen reader may ask on a tree older than the last. Its log names the action asked, never the
  value that it sets.
- Serves the system's readers (`bridge`, a module for each system): AccessKit's adapter, made before the
  window shows, answers alone until the host gives a tree. AccessKit's panics are caught, in any call on
  Linux, as an event is announced on Windows.
- Keeps what they ask until the host's turn (`asked`), 256 actions at most, and wakes the host.

## Entry points

- `ScreenReaders::new(target)`: what the host keeps for one window, which shows `target`. At each turn,
  `take`, `told` and `act`; after a frame, `framed` then `tell`, with the window's node in uwui's words
  (`WindowNode`); `closes` with the window.
- `ScreenReaders::bridge()`: what the layer that holds the window tells the platform's news to
  (`Bridge`): `opens`, `focus`, `place`, `object`, `closes`.

The crate's rustdoc holds the contracts and an example of a host.

## Tests

`src/tests.rs` builds interfaces in uwui's test font, translates them, and builds AccessKit's tree
from the updates with `accesskit_consumer`, as the adapters do, which panics on an update that is
not one. They cover the widgets' roles, states and values, the requests, a modal root, an
interface that comes and goes, the window's reader let go, the window's node made only when an
update holds it, and random changes whose updates keep the tree whole. Those of `asked` and `window`
cover what is kept for the host and when it is told. The bridges are used whole by
`scripts/screen-reader-check.sh`, which reads the window of `uwui-desktop`'s example, `application`,
through AT-SPI, as a screen reader does, in `scripts/check.sh windowed`, and by `uwui-desktop`'s tests on
Windows, through UI Automation.

## Dependencies

`uwui`, whose meaning it reads; `accesskit`, and its adapters `accesskit_unix` on Linux and
`accesskit_windows` on Windows; tracing, a warning when the interface refuses a reader or AccessKit
fails, each request at the debug level. Its tests: `accesskit_consumer`.

## Must not

- Show a type of AccessKit's, which `scripts/check.sh lint` checks, as it does that no other crate
  names it.
- Hold a window, or turn its loop: the layer and the host do.
- Depend on an engine crate, its tests included. `scripts/check.sh lint` checks it.
- Be built into a game: games leave screen readers out until SlimeEngine's Stage 7, whose own
  `scripts/check.sh headless` checks it.
