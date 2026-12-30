# Undo

`src/program.rs` holds a program that works: a list of notes, which the person adds and removes. Add an undo to it.

- A button named `Undo`, in the bar beside `Add`, takes back the last note added or removed that is not taken back
  yet; pressed again, the one before, back to the notes of the start. A note removed comes back in the place that it
  had. The button is disabled while there is nothing to take back.
- Ctrl and Z does what the button does, wherever the focus is, but in the field, where it stays the field's own.
- An addition that adds nothing, from an empty field, is nothing to take back.
- All that the program does already stays as it is.
