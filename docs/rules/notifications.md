# The system's notifications

Concerns: `crates/uwui-notifications`

A program tells the person something in the system's own way, while its windows are behind others, and hears what they press. What the crates that ask something of the system share is on
[its page](system.md). The notices that uwui draws in a window of the program's are [another thing](layers.md).

- **The program names each notification,** and the system's number for it stays in the crate: one shown under a name that shows already takes its place, and a press gives the name back.
- **A press counts once, for what the person saw.** One that was made on what the program has since replaced or withdrawn is left out, wherever it was on its way: *Yes* to a question is not *Yes* to the next.
  Checked by `one_replaced_keeps_its_place_and_no_press_of_the_former_counts` and `a_press_that_comes_as_the_program_asks_something_else_is_left_out`.
- **A press is not proof of the person.** Any program of the session may make one, by the system's own means. So the documentation of `Press` says it, and [an agent's request](agent-acts.md) is
  never granted by one in uwui itself.
- **The window comes to the front with the token that came with the press,** which the program hands over and never reads, as for [another start](one-instance.md).
- **What still shows is withdrawn as the program ends,** or lets go of its `Notifications`: nobody would answer its press. Refused: to leave it, until a press can start the program again, which asks for files
  that an installer places. One whose program panics, is killed, or ends before the system answered stays: [debt](../debt.md).
- **A text is shown as it is.** What the server would read as markup is escaped, what no system takes is left out, and a long one is cut, since Windows refuses it whole.
- **The same bounds on every system,** the narrowest one's: five buttons, an image of 256 pixels a side, twenty notifications, the oldest withdrawn for the next. A program tried on one works on the other.
- **The log never holds what a notification says,** nor its name, nor its token.

## On Linux

- **The desktop's server is asked, `org.freedesktop.Notifications`,** the one exception to [the portal](system.md#on-linux). Every desktop has it, it gives the token by which the window comes to the front, and takes an image as it is.
  The portal gives the token only since its version 1.19.1, where the desktop's own part of it does too, and wants the image encoded. Flatpak's sandbox alone asks for the portal.
- **The program listens only while one of its notifications shows.** The server tells every program of each press and each end: otherwise, every notification of the session would wake it.
  The window that comes to the front is held in each compositor by [the table](../platforms.md#in-each-compositor) that the series compares.
  Checked by `what_other_programs_show_wakes_nothing_once_none_of_the_programs_does`, and with a window by `a_notification_pressed_names_its_button_and_brings_the_window_to_the_front`.
- **One call at a time is under way for each name:** the next waits for the number that the server gives, and only the last of those that wait goes.
- **A server that leaves takes with it what it showed.** Another counts its own from one again: an old number would be another program's notification. So a call goes to
  the one that was heard, by its own name on the bus, never to whoever took its place.
- **A server that shows no buttons gets none:** one of them opens a window in the middle of the screen for each.

## Not built yet

- **Windows,** with [S4](../plan/system.md): until then, the answer there is `Unavailable`, as on macOS.
- **Who joins a button to a [declared action](actions.md)** is settled with Pluto.
