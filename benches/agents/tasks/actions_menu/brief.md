# A menu of actions

A button that opens a menu, on a screen that holds one document.

- The screen: a text of the document's name, `Report` at the start; a button `Actions`; a text of what was done
  last, `Nothing done` at the start.
- A press on `Actions` opens a menu below the button, over the rest, which a screen reader reads as a menu of
  four items: `Rename`, `Duplicate`, `Lock`, a check item, not checked at first, and `Delete`.
- An item pressed closes the menu and does its work: `Rename` names the document `Report 2`, and the text says
  `Renamed`; `Duplicate` has it say `Duplicated`; `Lock` has it say `Locked`, then `Unlocked` when pressed again,
  the item being checked while the document is locked; `Delete` has it say `Deleted`, and the document's name gives
  way to `No document`.
- While the document is locked, `Rename` and `Delete` are disabled. Once it is deleted, `Actions` is.
- Escape, and a press anywhere outside the menu, close it and do nothing else; a press on `Actions` then opens it
  again. A press on `Actions` while the menu is open closes it. The menu covers nothing but where it stands.
