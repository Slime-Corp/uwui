# One instance of a program

Concerns: `crates/uwui-one-instance`

A program started again while it runs hands what it was given to the one that runs, which comes to the front, and ends. What the
crates that ask something of the system share is on [its page](system.md).

- **The question comes before the program opens anything,** since a start that only ends needs nothing. It waits there, ten seconds at most:
  no loop runs yet.
- **One that runs without a window opens one for a start,** by its own code: uwui brings forward what is open. See [the tray](tray.md#a-program-without-a-window).
- **A start is told that it was taken once the step that took it is done and the program goes on,** before the frames, which may be long: never as its message comes, nor at the taking, since a first
  that ends, crashes or hangs then would lose it. A first that leaves gives its place to one that waits. One taken as a frame runs a task waits for the next turn. Checked by
  `a_start_that_comes_as_the_program_ends_takes_its_place`, which makes the calls of the host in its order, and in the host itself by
  `another_start_gives_what_it_was_given_to_the_first_which_comes_to_the_front`.
- **A start that waits no more is not taken later:** it says until when it waits, a second before it stops, and the first leaves it out from then on.
  Else a program that hung would open again what the person has opened since.
- **One that nobody takes runs,** unless the program chooses otherwise: the person asked for it. It is told why, `Alone`, as a program whose
  files bear one user alone must know.
- **What a start gives is its arguments and its folder, whole, as a new process has them,** and the program reads them with the same code. It is bounded and has a
  version: a first that reads another refuses it, and the start runs. What waits is bounded by its size, not by a number: a file manager starts the program once
  for each of the files that a person opens together.
- **Any program of the session may send one, or hold the name first.** So nothing of it is run nor opened by the crate, nor written in the log, and the
  start believes only the answer of who holds the name, as the bus says.

## On Linux

- **The name on the bus is held without a queue and never given up to who asks.** The object and the calls are those of `org.freedesktop.Application`,
  so that a desktop's launcher opens files with the program that runs; what a start of uwui's adds is one entry, `uwui-start`, among theirs.

## On Windows

- **A mutex of the session says who is the first,** `Local\uwui-one-instance.<the program's name>`, which the first one's thread holds: Windows gives it to the next start as the first ends, however it does. So each session
  of a person's has its own first, as a window cannot come to the front in another. Refused: a locked file, which nobody can wait for without asking again and again, and which another session holds too.
- **The first hears the others by [a window never shown](system.md#on-windows),** on a thread of its own, so that a start is heard while the program is busy; it is answered by two events of its own, *taken* and *gone*, and it waits
  for the first one's process too, which tells nothing as it is killed.
- **The start lends its right to come to the front,** `AllowSetForegroundWindow`, before it gives anything: no token goes with it.
- **Nothing proves that the window is the first one's:** Windows tells nobody who holds a mutex. A program of the session that would take the starts could as well replace the program. What it sends is distrusted all the same: the events
  that the first sets bear its own prefix, and no message ends its window or its thread but its own.
- **Two starts with unlike rights, one of them an administrator's, do not meet:** Windows refuses what one asks of the other, whichever came first, and the second is told `Refused`.

## Not built yet

- **macOS,** which runs a program once by itself where it is opened from the Finder: each start there is `Alone`.
