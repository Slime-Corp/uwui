# Screens in Rust; in files for games

Concerns: `crates/uwui`, `crates/uwui-macros`

Where the structure of a screen is written: in Rust for every program, and, once it is built, in files too for the interfaces of
games, whose menus are tuned by looking at them. It concerns uwui's core, the crate `uwui`, and `uwui-macros`.

- **Programs write their screens in Rust,** the engine's editor among them. Their colours, sizes, styles, shortcuts and docks stay
  in [files](documents.md), which a running program will [take again at once](reload.md). uwui reads no screen from a file yet, not even a game's. Refused: files for every program too, two ways to write each
  component, which nobody asks for (owner).
- **The way is kept open for files:** [a kind is known by its name](behaviour.md#what-a-sheet-reaches), and an element is reached by its own, the names from its root joined by `/`
  (`Ui::element_by_path`), whichever crate wrote its widget.

## Not built yet

### At uwui's Stage 2, for games

They come with a game's HUD and pause menu, which end [that stage](stages.md). A *layout* here is a screen's structure, not
[a dock's layout](dock.md).

```kdl
layout game-page {
    column class=page {
        button back text=Library action=page.close
        image key-art class=key-art
        label title class=title
    }
}
```

- **A game's interface may be written in files** (owner): its menus are tuned by looking at them, again and again. They are read within limits and fuzzed, as all content from outside, and reloaded
  with the state kept.
- **A file holds named layouts, each a tree of elements.** A node's name is the element's kind; its first argument, the element's
  name, which is optional and unique in its layout; its properties, the classes, the literal texts and the action.
- **It holds no expression, no condition and no loop:** a second language would hold logic, need an interpreter and show its errors only as the program runs. The items of a list or a grid come from code. What shows or not is a *slot*, a
  named place that code fills with a view, or a named element whose display code sets.
- **It holds no style.** An element takes classes, which [style sheets](styles.md) style; its own style is written in code.
- **An element may name an [action](actions.md) that the program declares,** `action=page.close`: a press does what a shortcut that
  names it does, so that a new button for an existing action needs no change of code. Code may not give that element a press of its
  own: the macro refuses it, and a reload notes it.
- **A kind that another crate gives** is named with that crate's prefix, `m3e.fab`. The crate registers the kind with uwui, as it
  registers what builds it.
- **Code reaches a named element by its name,** with the methods of an element made in code. What it gives it, a value, a handler, a
  slot's view, is a *binding*. The macro [`files!`](documents.md#not-built-yet) makes a type for each layout and a method for
  each name: the compiler refuses a name or a kind that code binds and the file lacks, a name that is a keyword of Rust, and two
  names that become one in Rust.
- **These methods are generic, compiled in the program's crate,** and reach uwui's runtime only through functions that are neither
  generic nor inlined: [a reload of the code](reload.md) needs it.
- **A layout from outside, as a mod's, is bound by its names while the program runs,** and they are checked as it is read.
- **A name keys its element among its siblings;** an element without one is keyed by its place among those without. So a named
  element keeps its state, its scroll or its focus, when another is added before it. Two cases start it again: it moves under
  another parent, or an element is added before an ancestor that has no name.
- **A file that changes is applied between two frames.** The view's function does not run again. Its bindings are applied again by
  name, and their closures run once each. Elements of the same key keep their state, and the view its signals; what slots and lists
  hold is made again, and its state starts again.
- **A file that does not read leaves the last good layouts in place,** and gives its error, its file and its line.
- **A binding whose name is gone, or whose element is now of another kind, waits,** with a note, and applies again once the element is
  back. A new name that code must bind needs a change of Rust.

### Later

- **A [component's parts](parts.md) in files,** when the engine's mods ask for it, before the engine's Stage 8, take the same notation, in
  a file of their own: every node is a part, the node's name is the part's, and `slot=` names the application's content that the
  part shows, as `parts switch { track { thumb { icon slot=icon } } }`.

## See also

- [The tree of elements](tree.md): what a key keeps
- [Code and files reloaded in development](reload.md): how a change of Rust, or of a file, reaches a running program
- [The engine, a host of uwui](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/engine-host.md): what decides whether games' interfaces stay on uwui
