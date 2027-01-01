# What a program asks of its system

Concerns: `crates/uwui-system`, `crates/uwui-file-dialogs`, `crates/uwui-desktop/src/system.rs`

What a program asks beside its interface: files chosen in the system's window, [one instance](one-instance.md), [notifications](notifications.md) and [the
tray](tray.md). What the system says of a person's preferences is on [another page](preferences.md).

## The crates

- **A crate for each function, on a common one, `uwui-system`** (owner): a program builds only what it asks. The common one holds what they share, the
  program's identity and its connection, and knows none of them.
- **They know neither uwui's interface, nor its windows, nor its GPU,** so that an engine or a program without uwui uses them too. `scripts/check.sh` holds it.
- **One identity, given once,** `org.example.Notes`: the desktop's portals, the desktop file, Windows' AppUserModelID and the bus's name must agree, and a system that finds
  them different says nothing. In uwui's desktop host, it is the first window's. A program under trial takes another than the person's.
- **`unsafe` stays in the Windows part of the crate that needs it** (owner), since COM has no safe form: each call says why it is sound, and is tried on Windows in CI. Refused: `rfd`,
  `notify-rust`, `ksni` and `tray-icon`, which bring a second client of D-Bus, GTK, or executors.

## A question and its answer

- **A question gives a future,** which any executor runs. The window is asked for at the call, not at the first poll: a program that awaits it late would otherwise ask late. One over a window of the program's waits for the host to name it, a turn or two of its loop.
- **A person who chooses nothing is no error.** `None` says that the window was closed; an error, that nobody could choose. GTK's portal says "ended in another way", and not
  "cancelled", when the person presses Escape: both are `None`.
- **A future dropped gives up the answer alone,** and leaves the window: one asked from a menu's item would go with the menu, and the portal, up to 1.22.2, may leave open a dialog closed too early.
- **A system that has no such function says so at once,** by `Unavailable`, so that a program shows its own way or none. Nothing is imitated.

## The program's windows

- **uwui's desktop host turns all of this:** a program on it writes no line for one system. It reads what the system answered before the program's step, and nothing wakes it while a window of the system's
  waits for the person. Counted, on Linux, by `the_window_that_chooses_a_file_stands_on_the_programs_and_closes_with_it`.
- **A window of the system's stands on the program's that asked for it,** and closes with it, as the program ends too: the program then hears that nothing was chosen, as nobody is left to choose for. A program that
  panics or is killed tells nothing: the portal closes the window as it sees the program leave the bus, as GTK's was seen to do. Where the system cannot
  say on which it stands, as a Wayland compositor without `xdg_foreign`, it stands alone, and closes with it still.
- **A window has a name for other programs once one is asked,** not as it opens: any program that knows it may put a window over it.
- **A window comes to the front for a reason from outside with the token that came with it,** which the program hands over and never reads: the log leaves it out, since who holds it comes to the front. The
  compositor stays the judge: sway, as it is set at first, only marks the window. Without a token, a reason from outside counts for no more than the last press in the window.
- **A program's own tests have no system:** each function answers there that it is unavailable. A test must reach nobody's desktop.

## On Linux

- **One connection to the session's bus for all of them,** joined at the first question. The program's loop turns it: no thread, no wait, nothing at rest. A busy bus is tried again for about a second, then the
  question is given up.
- **The desktop's portal is asked, not a desktop's own service,** but for [notifications](notifications.md#on-linux): a sandbox changes nothing. The program tells it its identity before any other call, once for each portal that takes the name.
- **Any program of the session may write to this one.** So the bus alone is believed about who holds the portal's name, and that holder alone about the answer. A request's name holds 128 random bits.
- **A call to an object that the program does not have is answered by an error,** since the program has a name that others call: who makes it would wait for nothing.
- **A program answers others by a call apart, `System::speak`,** on Windows too, once its loop knows that it goes on: the tie is also read as a window closes, which may end it.
- **Who waits is woken once the tie is free,** never while it reads: a waker may look at it.
- **A portal that leaves ends what it was asked:** its window went with it. A question on its way as another takes its place ends too, by an error, though the second may show its window:
  nothing tells which of them got it. Refused: to wait for the second, which waits without end when the first had it.

## On Windows

- **A window that chooses files has a thread of its own,** which ends with it: such a window holds the thread that shows it, and would stop every window of the program.
- **It listens for the end of the program's window that it stands on,** and closes then: Windows leaves a window on the screen when its owner goes from another thread. Checked by `a_window_over_the_programs_is_owned_by_it_and_goes_with_it`.
- **It leaves the program's current folder alone,** which Windows' older dialogs change.
- **A name proposed there names no variable:** the window puts a variable's value in the place of `%TEMP%`, which would lead to another folder.

- **What another program sends comes to a window never shown,** in the crate that needs it, on that crate's own thread, which sleeps otherwise (owner): a program without uwui's windows is reached too, and one whose loop is busy.
  Refused: a named pipe; that window in `uwui-windowing`.

## What comes back

- **A path is one of this computer, whole, or an error:** `file://` alone, without a host but `localhost`, its bytes decoded, no zero nor written `/` among them. One bad path refuses the whole answer: a program
  told of nine files out of ten would believe that it has them all.
- **A name proposed to save under may come from outside,** from a web page or a message: it leads to no other folder and holds no character that hides or turns the others. Those that
  join letters stay, since Persian words and emoji are written with them.
- **Nothing is read, written nor opened by these crates,** and the log never holds a path.

## Not built yet

- **macOS** waits for [the rest of macOS](platforms.md#after-the-10), Android for Stage 5: each call answers there that the system offers none.
