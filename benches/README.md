# uwui-benches

uwui's benchmarks: scenarios of the size that uwui aims at, each run many times. A program of the
workspace, not a library: no crate depends on it, and it depends on uwui's crates as an application
does, through their public API. It draws nothing on a GPU: until uwui has a scene of its own, the
interface's GPU time is judged by the benchmarks that stay in SlimeEngine
([ADR-0394](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0394-each-interface-budget-in-the-repository-of-the-code-it-judges.md)).

```sh
cargo run --release -p uwui-benches                 # every benchmark
cargo run --release -p uwui-benches -- ui.tree      # those whose names start so
cargo run --release -p uwui-benches -- --list       # every name, and what it measures
taskset -c 0-3 cargo run --release -p uwui-benches  # on 4 cores
cargo run -p uwui-benches -- --counters [<name>...]        # the counters and ratios, checked
cargo run -p uwui-benches -- --write-counters [<name>...]  # the counters written
```

It prints the machine (its logical CPUs, its system, the build), then a Markdown table, one row per
figure. A debug build says so: its times do not compare with a release build's.

## The benchmarks

Each times a scenario a number of times, and gives the median and the 90th percentile of each
series, or its median alone, as each row says, with the number of times. An argument selects the
benchmarks whose names start with it.

| Name | What it measures | For |
|---|---|---|
| `ui.text.labels.1k` | 1 000 labels of 12 to 30 letters, names of entities and components, laid out each on a line of its own, with the Noto Sans of uwui's tests ([`crates/uwui/tests/fonts`](../crates/uwui/tests/fonts/README.md)), at 14 pixels | [ADR-0132](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0132-the-engines-ui-framework.md), [ADR-0136](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0136-the-interfaces-text.md) |
| `ui.text.paragraphs` | A paragraph of some 2 000 characters of each of seven writing systems, English, Arabic with Latin words and numbers, Hindi, Thai, Japanese, Chinese and English with emoji, the sentences of uwui's tests repeated, laid out 400 pixels wide, each font named in its stack; then the English paragraph's lines broken again in another width, which gathers its glyphs again too | [ADR-0132](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0132-the-engines-ui-framework.md), [ADR-0136](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0136-the-interfaces-text.md) |
| `ui.text.raster` | The glyphs of Latin letters, Chinese characters and emoji rasterized at 14, 32 and 64 pixels, without hinting, by one rasterizer: the median of the time per glyph | [ADR-0132](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0132-the-engines-ui-framework.md), [ADR-0136](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0136-the-interfaces-text.md) |
| `ui.text.long` | A text of 100 000 characters in paragraphs of 2 to 40 words, on a screen of 3840 × 2160 at scale 2 that it fills: pasted in an area, then a letter typed in the middle of it and at its end; and 16 characters added at each frame to a label of 10 000, then of 100 000, in a box scrolled to its end, as an answer that streams in. Each times the event and its frame, up to the display list. Counted: the allocations of each | [Text](../docs/rules/text.md#long-texts) |
| `ui.tree.editor` | A tree of an editor's size, some 12 500 elements, in a root of 1920 × 1080 at scale 1: a toolbar of 30 buttons, and a hierarchy, an inspector and a browser of assets, each a panel that scrolls, built in a slot by its own revision, with a row, a field of a component of ten and a row for each of 1 500 labels of `ui.text.labels.1k`'s kind, styled by a style sheet of four rules and a dark or a light theme. Its first frame, a new tree each time; a frame after one value of the inspector changed, the inspector's builder run again; a frame with nothing changed; a frame after the theme changed, every element styled again. Counted besides a frame standing still's: the allocations of the frame after one value changed and their bytes, which the own styles written in code take | [ADR-0140](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0140-the-tree-of-elements.md), [ADR-0141](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0141-style-sheets-and-themes.md), [ADR-0231](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0231-an-elements-own-style-written-in-code.md) |
| `ui.tree.look` | `ui.tree.editor`'s tree, its labels and buttons with no style of their own, under the small style sheet and the themes of uwui's tests ([`crates/uwui/tests/documents`](../crates/uwui/tests/documents)), over a rule and a theme of the benchmark's own ([`documents`](documents)) that make every element's colors move for 120 ms, since the tests' sheet declares no transition. A frame after the colors changed between dark and light, which styles every element again; the frames of 240 Hz that the transitions take to end, timed together; a frame after the user's size of text changed to twice the look's, which lays every text out again. Counted: the elements that each styles or draws, their allocations and most of their bytes, and the frames of the transition; the same for the tree whose labels' and buttons' own styles name a role and a token. Its targets, allocations for each element styled or drawn, are checked too | [ADR-0232](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0232-transitions-read-the-derives-colours-and-share-what-they-show.md), [ADR-0237](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0237-the-users-text-size-and-less-motion-density-and-contrast-by-names.md), [ADR-0238](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0238-tokens-typed-named-in-code-declared-by-each-crate.md) |
| `ui.kdl.read` | uwui's reader of KDL reading documents that the benchmark generates: some rules and themes' values repeated, 28 kB, the size of a program's look, and 4 MB; and the most nodes that the reader's default limits allow, 2^20. Counted: the allocations of each read, the bytes that they take, and the bytes that the document holds once read, given for each byte of its text too | [ADR-0190](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0190-uwuis-requirements.md), [ADR-0241](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md) |
| `ui.tree.list.100k` | A list of 100 000 rows of 20 logical pixels in the same root, each row a name and a number, of which only those that show are built: frames, each built and drawn into a display list, while it scrolls by 7 pixels a frame, which shows other rows every third frame, then while it stands still | [ADR-0140](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0140-the-tree-of-elements.md) |
| `ui.widgets` | A widget written on [the contract](../docs/rules/widgets.md): 1 000 check boxes of `uwui-components`, in columns of 40, given again by the program's builder at each frame, each changed, then each the same. Counted: the allocations of each frame, and the elements drawn | [Widgets](../docs/rules/widgets.md) |
| `ui.parts.list` | What [parts](../docs/rules/parts.md) cost in a list: 100 000 rows of 24 logical pixels that each hold a check box of `uwui-components`, scrolled by 7 pixels a frame, as its crate draws it, then with a style sheet's rules for its parts, then with three pieces of a look's more. Counted: the allocations of three frames, of which one shows another row | [Parts](../docs/rules/parts.md) |
| `ui.signals` | Signals: the memory that a signal, a memo and an effect hold, 10 000 of each made, the room of their tables counted; a screen of 40 songs, each a title, a mark and a number that follow the song's signals, and a button, that opens in a child made again, then closes; one number changed. Counted: the allocations of the frame that opens the screen, beside the same screen given values that nothing follows; the bytes still held once it closed; the closures, the builders and the elements drawn of the frame after one change | [Signals](../docs/rules/state.md) |
| `ui.tasks` | Tasks: the memory that one that waits holds, 10 000 of each made, and what is left once they ended; a wake with 1 000 that wait; a wake that reads 10 000 messages of another thread; a number sent by a thread until it is in the display list; the frame after a live value changed. Counted: the allocations of each, and the elements drawn | [Tasks](../docs/rules/tasks.md) |

The last column names the decision or the page of rules that the benchmark judges.

## Reading the figures

- A figure compares with a figure of the same machine and build only.
- `ui.tree.list.100k`'s 90th percentile compares with the budget of a list's frame, in
  [uwui's quality bar](../docs/quality-bar.md#budgets): scrolled by 7 pixels a frame over rows of 20, one
  frame in three builds rows, and the median measures those that only move them.
- The fonts are named rather than found by the system's fallback, so that the machine's own fonts
  change nothing.
- The benchmarks measure, and fail only when a scenario cannot run; `--counters` checks.

## Counters

A *counter* is a figure that a scenario gives the same on every machine, at every run and in a debug
or a release build: elements, items, allocations and their bytes
([ADR-0186](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0186-counters-and-ratios-in-ci.md)).
`--list` names the benchmarks that count.

- `--counters` runs each benchmark that counts, each of its series cut to one run, and compares its
  counters with those that [`counters.txt`](counters.txt) records: a counter changed, new or gone
  fails, and so does a ratio above its target.
- `--write-counters` writes the counters of the benchmarks run into `counters.txt`, keeping the
  others'. A change that changes a counter on purpose writes them in the same commit, and says why.
- The benchmarks of the tree count a frame standing still: its elements, the items of its display
  list, and the allocations of the thread that measures and their bytes, which the program's
  allocator counts for each thread.
- They count the elements that each walk of a frame visited (`uwui::tree::Visits`), standing still,
  after one value changed, after a scroll and after the pointer moved: layout, places, drawing,
  gathering, the search under the pointer and the one of what takes the focus.
- Bytes follow the size of the types of uwui's dependencies too, which a feature that another crate
  of the build turns on may change: the counters are those of `cargo run -p uwui-benches`, which
  builds uwui with what it asks for alone.

## What it must not do

- Reach a GPU, a window or a crate of SlimeEngine's.
- Check a time: shared machines give times that vary from one run to the next.
