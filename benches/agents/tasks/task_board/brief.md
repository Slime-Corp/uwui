# A board of tasks

Three columns side by side, `To do`, `Doing` and `Done`, which a screen reader reads as three groups of these names.

- Each column shows a text of its name and the number of its cards, as `Doing (1)`, then its cards from top to
  bottom. A column without a card shows `Empty` in their place.
- At the start, `To do` holds `Paint` then `Sand`, `Doing` holds `Saw`, and `Done` nothing.
- A card shows its title, a text, and one or two buttons that move it to the next column on either side:
  `Move Paint right`, `Move Saw left`. The first column's cards have no button to the left, the last one's none to
  the right. A card moved goes below those of its new column.
- Above the columns, a field of text `New card`: Enter there adds a card of that title below those of `To do` and
  empties the field. Leaving the field adds none. Two cards may have the same title, and each is still moved alone.
