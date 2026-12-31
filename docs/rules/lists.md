# Lists: which rows are built, their keys, what is chosen

Concerns: `crates/uwui/src/tree.rs`, `crates/uwui/src/layout.rs`

A list shows a few rows of many. Which ones exist, what a row keeps as its data moves, and how a choice in it is told.

## Rows

- **A list builds and lays out only the rows that show,** each alone, at the list's width and at one height for all. A row's key is its number, which places it. A new list shows its rows from the frame after its first
  layout, since its height says how many there are.
- **A long list is a child made again,** `Children::live`, or goes in a slot. Its frames then cost what it shows, and a change in its rows lays nothing else out again. A list made with its panel builds the whole panel again whenever other rows show.
- **Two equal keys stop nothing.** The second is shown under its key and its rank, `song#2`, a key that no program gives, so that no other row's state goes to it; a `Problem`, in every build, names the key, the list and the line of the code that gives it. Refused: an error, which a debug build
  alone finds late, and which in every build stops a program for a fault of its data. What the second keeps follows its rank until the program mends its keys.

## Not built yet

All of it comes with uwui's [Stage 1](stages.md). Until then, the above holds.

### Keys that follow what is shown

- **A key names the entry shown, not its place.** Scroll, selection, caret, undo, composition and focus follow it as rows move. A song twice in a playlist is two entries. Until then, what a person types stays at the
  row's number.
- **A row where a person is busy is *held*:** it has the focus, a drag or an open layer. It stays though it scrolls away, is filtered out or leaves the data, so that nothing typed is lost. A key pressed while it is out of
  view brings it back; Enter or Space then presses nothing. In Masonry and egui, a row that scrolls away no longer takes what the person types. Once its entry has left, what it commits says so, and an agent is refused in it.
- **The program tells two things:** `let_go`, when the person removes an entry, whose row then goes at once; `rekey(old, new)`, when an entry changes its key, before the build that gives the new one.
- **Every other row that leaves drops its state,** and no element takes its state from one parent to another: the program keeps what must last.

### Any height, and what is chosen

- **Rows may have any height.** While the heights above are corrected, what the person looks at stays in place, to the pixel.
- **What is chosen in a list has a type of uwui's, closed:** *these keys*, or *all but these*. *All*, which only the person may ask, is the whole list as it was filtered, with what is not loaded and what comes later: a
  program that acts on it, by an *Add to playlist*, must take *all but these*. Another filter chooses nothing. What the person left out stays out, though it leaves the list and comes back.
  On the prototype, on a Ryzen 7 7800X3D, *all* took 0.7 ms on 100,000 rows; from the first to the last, Shift+End, wrote each key, 28 ms, some seven images at 240 Hz: ranges beside the keys would save it, without a change for programs.

## See also

- [The tree of elements](tree.md): keys, slots, what runs a builder
- [Text fields](fields.md): what a field commits
- [uwui's budgets](budgets.md), a long list's among them
