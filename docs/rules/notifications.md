# The system's notifications

Concerns: `crates/uwui-notifications`

A program tells the person something in the system's own way, while its windows are behind others, and hears what they press. What the crates that ask something of the system share is on
[its page](system.md). The notices that uwui draws in a window of the program's are [another thing](layers.md).

- **The program names each notification,** and the system's number for it stays in the crate: one shown under a name that shows already takes its place, and a press gives the name back.
- **A press counts once, for what the person saw.** One that was made on what the program has since replaced or withdrawn is left out, wherever it was on its way: *Yes* to a question is not *Yes* to the next.
  Checked by `one_replaced_keeps_its_place_and_no_press_of_the_former_counts` and `a_press_that_comes_as_the_program_asks_something_else_is_left_out`.
- **A press is not proof of the person, so it approves nothing.** Any program of the session may make one, by the system's own means. A button that would grant something, as what an agent asks, only opens the question in a
  window, whose [guard](agent-acts.md) nothing replaces in a notification. The documentation of `Press` says it, since uwui cannot tell what a program does with one. Refused, until the owner accepts it: an approval from
  a button, even of what seems harmless, which each program would have to sort without a mistake.
- **The window comes to the front with the token that came with the press,** which the program hands over and never reads, as for [another start](one-instance.md).
- **What still shows is withdrawn as the program ends,** or lets go of its `Notifications`: nobody would answer its press. Refused: to leave it, until a press can start the program again, which asks for files
  that an installer places. One whose program is killed stays, and on Linux one that ends badly or before the system answered: [debt](../debt.md).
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

## On Windows

- **Toasts, through Windows' own interfaces,** for a program that nothing installed.
- **What it writes in the person's profile goes with their session** (owner): a volatile key of the registry, by which Windows knows the program and the name that a person reads. Without it, Windows takes each toast and
  shows none, without a word. Refused: a shortcut in the Start menu, which stays once the program is gone. The key that holds those of every program is made to last, empty, where it is missing: volatile, it would refuse
  what installers write there. A name that an installer wrote, for the person or the whole machine, is left as it is.
- **A press comes to the program that runs in two ways, and counts once:** by the toast's own event, which is lost once Windows' service starts again, as "do not disturb" has it do, though the toast stays; and by a class of COM's,
  registered while the program shows, which that same key names, but not an [installer's](../debt.md). Nothing would start a program that has ended.
  Checked by `a_notification_is_pressed_in_the_centre_once_do_not_disturb_changed`.
- **A button goes before its notification:** Windows may tell of both for one press, in either order. One with buttons waits 100 ms for theirs.
  Checked by `a_button_goes_before_its_notification_which_windows_may_tell_of_first`.
- **A key that is none is pressed and let go as a press comes,** as Chrome does: Windows lends the right to come to the front to the process that had the last input, and the press went to its shell's. It writes nothing.
  Tried without it on Windows Server 2025, and refused each time: `SetForegroundWindow` from the event, a right asked by `AllowSetForegroundWindow`, and both from that class.
  Held by the test on Windows that is named above.
- **A thread of the crate's asks Windows,** from the first notification on, and sleeps in between: Windows takes the time of several frames for each, and up to a second for a program's first.
  It is told what is to show, never each order given: a system that hangs is owed no more than twenty.
- **Asked while its notifications start, Windows is asked again,** for ten seconds, then they are taken for absent: it refuses everything for two to four seconds after "do not disturb" changes, and what the program said or took back
  then would be lost. Checked by `windows_is_asked_again_while_its_notifications_start_and_no_longer`.
- **An image is a bitmap in a file of the person's temporary folder,** which Windows reads by itself: it keeps the opacity, so that nothing encodes. The file goes with its toast. A folder for each start, and a file held open beside
  it, tell the next start which images and which toasts were left by one that was killed, or that ended while Windows refused. The folder that holds them all stays, empty.
- **What gave way is not shown,** though Windows was asked for it: a question answered elsewhere would come up for an instant.
- **A toast that the banner lets go waits in the notification centre,** where a press still counts. Only the person's own word ends it, or the program's.
- **`unsafe` is for calls of Win32 alone,** the registry's, the key's and that class's (owner).

## Not built yet

- **macOS** answers `Unavailable`, as Android and the web do.
- **Who joins a button to a [declared action](actions.md)** is settled with Pluto.
