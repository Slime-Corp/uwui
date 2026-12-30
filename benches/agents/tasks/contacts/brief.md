# Contacts

An address book of 500 contacts, which the program makes as it starts: the contact number *n*, from 1 to 500, is
called `Person n` and its telephone is `555-` then *n* on four digits, as `Person 7` and `555-0007`.

- On the left, a field of search named `Search` and, below it, the contacts in their order, a list that scrolls,
  each a button of the contact's name. Below or above, a text `500 contacts`, or `1 contact`, how many the list
  holds.
- What the person types in `Search` filters the list as they type: those whose name or telephone holds it, whatever
  its capitals. Where none does, `0 contacts`.
- On the right, the contact pressed last: a field of text `Name` and a field of text `Telephone`. Before any is
  pressed, a text `No contact chosen` in their place.
- A change of either field counts once the person leaves it or presses Enter: the list shows the new name at once.
  An empty name is refused: the field shows the name before it again.
- A contact chosen stays so while the filter leaves it out.
