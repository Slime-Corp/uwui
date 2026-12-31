# The tree of elements: keys, layout, what a frame does again

Concerns: `crates/uwui/src/tree.rs`, `crates/uwui/src/tree`

An interface is a tree of *elements*, boxes, texts, buttons, that lasts from one frame to the next. How a program builds it, what keeps an element itself from one build to the next, how it is laid out, and what a frame
does again. The code is `uwui::tree`.

## Elements and their keys

- **There is one tree, uwui's own.** Its elements are not entities of a game's world: an interface goes on while the game is paused, and is never saved.
- **A key names an element among its siblings,** a name or a number that whoever builds it gives. The keys from below the root down to an element are its *path*, by which agents, tests and saved layouts name it. Two
  siblings of one key panic: a bug of the program's.
- **An element is kept while its key and its kind stay the same.** Built again so, it keeps its state and its scroll, and takes its new description. Of another kind, it is removed and another made; no longer given, it is
  removed. A [field](fields.md) that goes so first commits what was typed.

## What runs a builder

- **A view runs once,** `Ui::view`, and gives a root its elements: [signals](state.md) then change what it shows.
- **Where the elements themselves depend on a signal,** a program adds `Children::live(key, element, builder)`. The builder runs again each time a signal that it read changes; a list's, when other rows show too; one that made a bar of
  [tabs](widgets.md), when another is chosen. The first builder given is kept as long as the child stays, given again by a builder that runs again: changes come to it by signals, never by the values that a later one captured, [which is told](state.md).
  A builder written elsewhere in the code takes its place, as another page's: it starts anew, nothing of the first one's children staying. So does one of a view given again, if it captured anything, since what the first captured of the view before went with it; its children stay.
- **A builder of the program's own, `Ui::build`, runs again only for a reason:** the *revision*, a number that it takes and that the program moves when what the builder reads changes; a list below that shows rows not built yet; another
  tab chosen in a bar that it made; a dock that builds into a slot where another built last.
- **A panel stands in a slot** (`Children::add_slot`): an element whose children a builder of its own gives, by its own revision. When its parent is built again, the slot takes its new description and its children stay as
  they are.

## Layout

- **taffy, a library of layout, works on uwui's own tree,** by CSS's flexbox and grid. There is no second tree to keep in step, and no type of taffy's leaves `uwui`, so that [a layout of its own](independence.md) may take
  its place.
- **A program places no element out of its parent's flow:** `LayoutStyle` has no position. One that covers another shares its cell of a grid; what opens over the interface is a [layer](layers.md). uwui alone does it, for
  the box at the end of a section's or a floating panel's header.
- **An element whose display is none takes no space,** nor does what it holds, and none of it is drawn or reached. What a folded section holds is so.
- **Styles are in logical pixels, the layout in the screen's.** Each style is converted, at the scale of the window, before taffy reads it: boxes, borders and clips fall on whole pixels at every scale, and a text is
  measured at the scale that it is drawn at. A border is drawn inside the box's edges, and takes no space.
- **Sides are the *start* and the *end* of a line,** not left and right. A root whose lines run from right to left is laid out from left to right, then mirrored whole, corners and shadows too. A text keeps its own
  direction within its box.
- **A box that scrolls lays nothing out again.** What lies below it is placed again, by whole pixels of the screen, never past the content, which is cut inside the box's border. A list that comes to show other rows builds
  and lays out those rows alone.

## What a frame does again

- **Each element marks what changed in it:** its style, its layout, its drawing, its meaning for screen readers and agents. A frame redoes that alone. A change of layout also marks the elements above, up to the root, or
  to the list for what a row holds, and draws again what moved. Meaning is marked apart from drawing: GPUI makes it as it draws, and a view drawn from its cache lost it. Where nothing changed, the frame only gathers what each element drew before.

## Not built yet

All of it comes with uwui's Stage 1, but for what [its roadmap](../ROADMAP.md#4-stages) gives to a later stage. Until then, all of the above holds.

- **`Ui::build` closes to programs** in Stage 1, before Pluto begins. A root's children are then its view's alone. The engine's editor keeps its uwui until
  [its port](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/following.md), then moves panel by panel, each old one a `live` child that reads one signal, a count of its changes.
- **The tree writes down what each call of a [widget](widgets.md) read:** its state, its style, a signal. When that changed, the call is made again, and no other. A check, on in tests, makes every call again and compares
  the results; it does not count the calls.
- **A frame visits what changed, and nothing else** (owner): in every walk, of layout, of places, of drawing, of what is sent to the GPU. Beside what changed, only the elements above it, and the children of a box laid out
  again. A fade or a scroll changes one value, not all that it holds. CI counts the elements visited, the same with 124,880 elements as with 12,488; the time is measured on the modest laptop. So
  [the canvas](canvas.md) keeps its items before Pluto begins, not after Stage 4 as first decided. Refused: to visit what shows as well, though it takes some 13 µs in a window of 249 elements; and a
  bound of time alone, which hides on a fast machine what a slow one feels.

## See also

- [Lists](lists.md): which rows are built, and keys that follow what is shown
- [Roots and targets](targets.md): the size and the scale of a root
- [The canvas](canvas.md): what a frame sends to be drawn
