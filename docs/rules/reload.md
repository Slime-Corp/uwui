# Code and files reloaded in development

Concerns: `crates/uwui`

**A draft: [the ADRs rule](README.md#pages-not-checked-yet), not this page.**

How a change of an application's code or styles reaches it while it runs, its state kept. `uwui dev` is uwui's development tool,
to be built. It runs `dx`, the Dioxus project's, which compiles a change of Rust into a *patch*; `subsecond`, the same
project's library, has the running program call the functions of the last patch.

- **A running interface takes new style sheets and themes** (`Ui::set_style`), and keeps its state. Texts that do not read change
  nothing: the last good style stays, and each error tells its document and its line. Any host may give them, as the engine from
  its cooker. None does so yet as a file changes: the engine's editor and dev overlay read their look as they start
  ([its debt](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/debt.md)).
  ([ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))

## Not built yet

The files come with uwui's Stage 1, by [a theme's change seen](../plan/1-beside-themes-live.md); Rust's code and what a reload keeps, [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left); the web and
Android, with their hosts.

### The tool

- **One connection:** the application connects to `uwui dev` alone, which connects to `dx`'s server in its name and passes its
  patches on. The desktop, a web page and Android, through `adb reverse`, take the same path.
  What the other frameworks reload on these two, read in November 2026, is [in Git](https://github.com/Slime-Corp/uwui/blob/6b912a0f122f370edf2d955a98c3df08d888d647/docs/survey-writing-an-application.md#8-reloads-on-the-web-and-on-android).
  ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md),
  [ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))
- **Nothing of it ships.** A release build holds its files, no connection, and no way to be styled again from outside. The client
  and `subsecond` stay in a crate of development tools.
  ([ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md),
  [ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md),
  [ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))
- **uwui writes its own client of `dx`'s protocol,** and pins the version of `dx` that it reads: another version changes both the
  client and `uwui dev`. `subsecond` works in builds with debug assertions alone, patches no crate outside the workspace, and runs no static's
  first value again. ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md),
  [ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))
- **The owner decides each dependency then,** with its version: `subsecond`, a websocket client, what watches the files.
  ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md),
  [ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))

### Files

- **`uwui dev` watches them and sends their text.** The application holds no watcher: on the web and Android, it does not see its
  author's files. They are the themes, the style sheets, the shortcuts and the docks that it names; [a game's
  screens](screens.md) from Stage 2. ([ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md),
  [ADR-0357](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0357-screens-written-in-rust-in-files-for-games-interfaces-from-uwuis-second-stage.md))
- **Files saved together are applied together:** sent in one message once they have stayed as they are for 50 ms, and applied in one
  call, between two frames. Else a value renamed in a theme would be refused until the sheet that uses it is saved. An editor
  writes a file in place, or renames a new one over it: Slint 1.18.1 and `cargo hot` 0.1.1 miss the second, and `dx` was tried on the second alone.
  ([ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))
- **A file that does not read keeps the last good style.** Its error, with its file and its line, is shown by the application, by
  `uwui dev`, and in the answer to agents.
  ([ADR-0224](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0224-a-files-change-reaches-the-application-through-the-development-tool.md))

### Rust

- **A function's body is reloaded by a patch, applied between two frames,** never during one. The client, on a thread of its own, hands
  it over through the host's waker. The host then runs each root's view again: the new body runs, and [each kept
  signal](#what-a-reload-keeps) takes its value back. Refused: the program built and started again, its values written to a file. cargo takes about as long, 2.18 s against 2.04 at Slatty's
  size, both with full debug information, but the data is loaded again, the window and what the GPU holds made anew. ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md))
- **A patch is applied only if it names the program's build and its process:** a table made for another program would replace
  functions with wrong ones. ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md))
- **`uwui dev` compiles with line tables alone:** full debug information breaks the [budget of a change seen](budgets.md) at the size
  of a real program, 2.04 s against [1.68](../quality-bar.md#a-change-seen). A debugger then sees lines and calls, not variables. `dx` builds in its own folder, so that `cargo build`
  and `cargo run` keep everything. ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md))
- **An application's crates hold no thread-local:** a patch that defines one does not link. uwui reaches its own only through
  functions neither generic nor inlined, else a patch would read an empty copy of its own; a build that ships may inline them.
  ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md))
- **A patch links again the whole crate that changed:** a smaller crate for the interface reloads faster.
  ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md))
- **It comes [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left), after a theme's change seen at once, and is measured on Windows and in the engine's host,** where it was not tried, any more than on macOS, the web and
  Android. ([ADR-0212](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0212-a-functions-body-reloaded-through-subsecond-and-dx.md),
  [ADR-0357](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0357-screens-written-in-rust-in-files-for-games-interfaces-from-uwuis-second-stage.md))

### What a reload keeps

- **A [signal](state.md) keeps its value if its author names it:** `Signal::kept("selected", || 0)`. Its first value comes from the closure, run only when no reload kept one. A signal without a name
  starts again; none is ever matched by the order in which it was made: on the prototype, one signal added before the others lost the
  selection and the page. What a program loads is better loaded again than kept: 100,000 lines took 13 ms, the state of a screen 0.14, on a Ryzen 7 5800X.
  ([ADR-0210](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0210-signals-named-for-a-reload.md))
- **A name is unique in its [scope](state.md),** the root's, a row's or a dynamic view's: a second one alike panics, at the first run.
  A part that keeps a signal, used twice in one scope, panics so: whether it gets a scope of its own is settled as signals are built.
  ([ADR-0210](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0210-signals-named-for-a-reload.md))
- **A scope is found again by the keys of its element,** from the window's root down. A key [names the entry
  shown](lists.md), not its place, so that a row moved keeps its values.
  ([ADR-0210](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0210-signals-named-for-a-reload.md),
  [ADR-0402](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0402-an-element-kept-by-the-key-of-what-it-shows-a-persons-text-never-lost.md))
- **The value goes through `serde`,** by its fields' names, into the type that the new code has: a field added takes its
  `#[serde(default)]`. No framework in Rust read in November 2026 carries a value across a change of its type;
  under `subsecond`, new code that reads the old bytes may crash. A list of signals keeps their values. A value that holds a `std::time::Instant` cannot be kept: it holds a
  time from the clock's start. ([ADR-0210](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0210-signals-named-for-a-reload.md))
- **What cannot be written or read back starts again, with a note;** so does, dropped, a value that no signal took back, as after
  a new name. ([ADR-0210](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0210-signals-named-for-a-reload.md))
- **The executor outlives a reload; the view's tasks do not.** What must go on is received through a channel made before the view,
  which gets its receiver in an `Rc`: the new view's task reads the same one, and what was sent meanwhile waits for it. A channel
  made within a view closes with it. What a task took and held across an `.await` is lost.
  ([ADR-0211](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0211-the-executor-and-other-threads-through-channels.md))

## See also

- [Signals](state.md), and [live values, tasks and other threads](tasks.md)
- [uwui's documents in KDL, and their versions](documents.md): an application's files built into it
- [What a change of file does to a running program](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/hot-reload.md), in the engine
