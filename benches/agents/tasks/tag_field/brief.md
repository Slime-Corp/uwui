# A field of tags

A widget by which a person gives something tags, and a screen that uses it once.

- The widget: the tags given, each a text with a button beside it named `Remove rust`, for the tag `rust`; then a
  field of text named `New tag`. At the start, the tags are `rust` and `ui`.
- Enter in the field gives the tag that it holds, in lower case and without the spaces around it, after the
  others, and empties the field, which keeps the focus: the person types the next one at once. A comma typed does as
  Enter does, and stays out of the tag. An empty field gives nothing. Leaving the field gives nothing, and what was
  typed stays there.
- A tag that is there already is not given twice: the field keeps it, and a text says `rust is there already` until
  the person types something else in the field.
- Five tags at most: with five, the field is disabled and a text says `Five tags at most`. Once one is removed,
  the field is there again as before.
- Below, a text says `Tags: rust, ui`, or `Tags: none`.
