# Nothing lost at the close

`src/program.rs` holds a program that works: an editor of one text, which the person saves. Closing its window loses
what is not saved. Have it ask.

- A close asked while the text differs from what was last saved keeps the window open and opens a dialog over it,
  which a screen reader reads as a dialog named `Save before closing?`, with three buttons: `Save`, `Discard` and
  `Cancel`. What the person has just typed counts, even while they are still in the field.
- `Save` saves and closes the window; `Discard` closes it without saving; `Cancel`, and Escape, go back to the
  editor, whose text is as it was.
- A close asked while the dialog is open changes nothing. A close asked while all is saved closes at once.
- All that the program does already stays as it is.
