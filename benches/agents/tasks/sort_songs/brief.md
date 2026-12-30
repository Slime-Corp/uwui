# Sort the songs

`src/program.rs` holds a program that works: a list of 200 songs, of which the one pressed plays. Let the person
sort it.

- Above the list, two buttons that toggle, which a screen reader reads as toggle buttons: `By title` and
  `By length`. A press on one sorts the songs by it, from the first to the last; a second press on it, from the last
  to the first; a third gives the songs their first order again. A press on the other sorts by the other, from the
  first to the last, whatever it did before. A button is on while the songs are sorted by it, whichever way.
- Titles are in the order of their letters, `Song 10` before `Song 2`. Songs of one length stay in their first order,
  whichever way they are sorted.
- A text says how the songs are sorted: `First order`, `By title, up`, `By title, down`, `By length, up` or
  `By length, down`.
- The song that plays goes on playing: `Playing: Song 7` stays as it is, wherever the song goes in the list.
- Each time the order changes, the list shows its top.
- All that the program does already stays as it is.
