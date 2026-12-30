# Split the bill

A screen that splits a restaurant's bill.

- A field of numbers named `Bill`, 0 at the start.
- The tip, one of three, `10 %`, `15 %` and `20 %`, which a screen reader reads as three radio buttons; `10 %` is
  chosen at the start.
- How many share it, a text that says `2 people` at the start, and `1 person` for one, between a button `Fewer`
  and a button `More`. At least 1 and at most 12: a button that can do nothing more is disabled.
- Two texts, `Total: 0.00`, the bill with its tip, and `Each: 0.00`, what each one pays, with two decimals.

The texts follow each choice at once, and the bill once the person leaves the field or presses Enter.
