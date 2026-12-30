# A rating by stars

A widget by which a person rates something from 1 to 5 stars, and a screen that uses it twice.

- The widget: five stars side by side, which a screen reader reads as a radio group named after what is rated, of
  five radio buttons, `1 star`, `2 stars`, `3 stars`, `4 stars` and `5 stars`. The star chosen is checked, and it
  alone. Each looks filled up to the star chosen, and empty after it.
- A press on a star chooses it; a press on the star that is chosen already takes the rating away. The keys do as
  the pointer: Tab reaches the stars, Space presses the one that has the focus, and the focus stays on it.
- The screen rates `Food` and `Service`, neither rated at the start. Beside each, a text says `Food: not rated`,
  or `Food: 4 of 5`.
- Below, the average of what is rated: `Average: none`, `Average: 4.0`, `Average: 3.5`.
