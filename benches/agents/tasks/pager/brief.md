# A pager

A widget that leads through the pages of a long list, and a screen that uses it: 240 results, `Result 1` to
`Result 240`, ten to a page, 24 pages.

- The screen shows the ten results of the page, each a text, all in sight, and a text `Page 1 of 24`.
- The widget, below them: a button `Previous`, buttons for some pages, each named `Page 7` for a screen reader and
  showing `7`, and a button `Next`. `Previous` is disabled on the first page, `Next` on the last.
- The pages that have a button: the first, the last, the one shown and the one on each side of it. Wherever pages
  are left out between two buttons, one text `…` stands in their place, though a single page left out has its button
  instead: on page 4, `1 2 3 4 5 … 24`; on page 5, `1 … 4 5 6 … 24` would leave out 2 and 3, and is right.
- The button of the page shown is disabled.
