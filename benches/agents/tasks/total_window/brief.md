# The total in a window of its own

`src/program.rs` holds a program that works: what a stall sold, a line for each fruit. Have it show the total in a
second window.

- A button `Open the total`, below the fruits, opens a second window, titled `Total`, of 320 by 200. It shows a text
  `Total: 0`, all that was sold, which follows each press in the first window at once, and a button `Reset`, which
  brings every fruit back to 0 in both windows.
- One such window at most: `Open the total` can be pressed while it is open, and opens no other.
- The person may close the second window: the first one goes on, and the button opens it again, with the total as it
  is then.
- Closing the first window ends the program, the second window with it.
- All that the program does already stays as it is.
