# Ask before deleting

`src/program.rs` holds a program that works: the files of a folder, each with a button that deletes it at once. Have
it ask first.

- A press on `Delete Photo.png` opens a dialog over the window, which a screen reader reads as a dialog named
  `Delete Photo.png?`. It shows a text `This cannot be undone.` and two buttons, `Cancel` and `Delete`. `Cancel` has
  the focus as it opens.
- `Delete` deletes the file and closes the dialog. `Cancel`, and Escape, close it and delete nothing.
- While the dialog is open, nothing behind it can be pressed. Once it is closed, everything can again.
- All that the program does already stays as it is.
