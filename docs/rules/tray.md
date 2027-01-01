# A program's icon in the tray

Concerns: `crates/uwui-tray`, `crates/uwui-system/src/way_back.rs`

An icon beside the clock, its tooltip and its menu, by which a person comes back to a program whose windows are closed. What the crates that ask something of the system share is on [its page](system.md).

## A program without a window

- **The program asks to stay, and uwui grants it only while the person sees a way back** (owner): `App::stays_open`, no by default, and an icon that a tray shows. Where the desktop has no tray, as plain GNOME, the last window
  closed ends the program, which would otherwise run unseen. Refused: to stay wherever there is an icon, shown or not; a choice left to each program.
- **A way back that the system takes is waited for, ten seconds, then the program shows itself** (owner), by `App::reopened`, its work going on: a bar that starts again is no reason to open a window, and one that does not come back leaves nothing to
  press. Refused: to end the program. One that opens no window then ends.
  Checked by `a_program_stays_without_a_window_while_its_icon_shows` on Linux, and by `what_shows_of_the_program_leads_back_to_it_and_it_shows_itself_once_that_is_gone`.
- **The common crate says whether something leads back,** `System::leads_back`, so that the host knows no tray, and that another way back may come.
- **Another start brings a window back too,** for a program that runs [once](one-instance.md); alone, it is no way back, since nothing would tell the person that the program still runs.

## The icon

- **One icon a program,** given whole each time: on Linux a bar tells two of them on one connection apart by a name that they share. Another is refused, rather than confused with the first.
- **Its bounds are the narrowest system's:** a tooltip of 127 units of UTF-16 as Windows has it, 64 lines of menu, eight images of 256 pixels a side. A program tried on one works on the other.
- **It is said to show only where someone shows it.** What keeps the list of icons is no proof: KDE's and GNOME's answer that someone shows them whatever there is. So, on Linux, it takes that a program has read the image, and that the bus says it is still there.
- **Any press of the icon may open its menu,** as on some desktops: what such a press does is to be an entry of the menu too.
- **A press on a line counts only for what the person saw.** A line keeps its number while its name and its words stay, its mark and its grey aside; one that reads otherwise is another, and a press on one that has gone or is greyed is left out.
- **A press may approve what the program asks** (owner), as [a notification's](notifications.md), and is no proof of the person either: any program of the session may make one.
- **The log never holds what the icon or its menu says.**

## On Linux

- **`org.kde.StatusNotifierItem`, and its menu by `com.canonical.dbusmenu`,** which the bars draw in their own look. Refused: X11's older tray, XEmbed, which Wayland's bars do not have.
- **The icon leaves by giving up its name on the bus,** which the bars follow: no call takes one off their list.
- **A line says all of itself each time,** its mark and whether it is greyed included: KDE keeps what a change does not name.
- **The program's loop answers the bars,** without a thread. Nothing of the bus wakes it while nobody reads the icon nor presses it.

## On Windows

- **The icon and its menu live on a thread of the crate's,** with a window never shown, apart from [the one that hears the other starts](one-instance.md#on-windows): a menu holds the thread that shows it, and a start that came meanwhile would wait.
  That window is a top-level one, since Windows tells no message-only one of a taskbar that starts.
- **The icon is given again to each shell that starts,** which `TaskbarCreated` tells; that the shell ended is known by its process, which the thread's wait holds too. Nothing is polled. Checked by `a_program_stays_without_a_window_while_its_icon_shows`, which ends the real one.
- **A shell that is there and refuses the icon is asked again eight times in a minute,** as one still busy with the session's start. One that shows it and does not say that it will tell of the presses refuses it: it would lead nobody back.
- **An open menu stays as it was opened** while the program changes its icon, whose tooltip may change each second: Windows changes none that is open. Only an icon taken away closes it.
- **The press itself gives the right to come to the front,** to the window that the program opens for it: unlike [a notification](notifications.md#on-windows), it needs no key pressed for it. Held by the same test.
- **The program's end is heard without a window too:** [the layer's window of messages](windows.md) hears the session's end and a resume. Checked by `the_sessions_end_stops_a_program_that_has_no_window`.

## Not built yet

- **macOS,** whose menu bar has icons of its own: none shows, and the Dock leads back to a program there.
