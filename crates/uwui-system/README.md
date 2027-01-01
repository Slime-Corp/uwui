# uwui-system

What the crates that tie a program to its system share, one for each function, [`uwui-file-dialogs`](../uwui-file-dialogs/README.md),
[`uwui-one-instance`](../uwui-one-instance/README.md), [`uwui-notifications`](../uwui-notifications/README.md) and [`uwui-tray`](../uwui-tray/README.md): the program's
name for the system, and its one connection to the desktop.

## Role

- `Identity` is the name by which a system knows a program, `org.example.Notes`, checked.
- `System` is a program's tie: made once, with the identity, then lent to each of these crates. It does nothing until one asks something.
- `ParentWindow` is one of the program's windows, held by the host that opened it, and `Parent` the same for a window of the system's
  to stand on: named for the system once one asks, and told closed.
- `ActivationToken` is what lets a window come to the front for a reason from outside.
- `Image` is a picture in pixels, and `plain` a text of one line, as every system takes them.
- `WayBack` is what one of these crates holds while the person sees of the program something but its windows; `System::leads_back` says whether
  one does, for a host that would leave the program without a window, and `System::wake_by` wakes that host as one is lost.
- `Answer` is what one of these crates gives at once for what comes later, and `promise` makes one with the `Promise` that tells it.
- On Linux, `linux::Bus` is the bus of the person's session, joined at the first need, and `linux::Conversation` what one of these
  crates asks there, until it is answered. The bus alone is believed about who holds a service's name, and that holder alone about
  what the service says.
- On Windows, `windows::Speaker` is what one of these crates says to other programs once the program's loop goes on.

## Who turns it

On Linux, the program's loop: it watches the socket that `System::watched` gives, and calls `System::read` when it is ready, or once
`System::due` has passed, or one of its windows closes; then `System::speak`, once the turn's work is done and the program goes on. On Windows, nothing is to be read: it calls
`System::speak` alone, and turns again where `System::due` says at once. uwui's desktop host does so for an
application, which gets its `System` by `Windows::system`; for another program, the example
[`choose`](../uwui-file-dialogs/examples/choose.rs) shows how.

## Dependencies

`thiserror`; on Linux, `uwui-dbus`, the client of the bus, and `tracing`.

## What it must not do

- Wait, start a thread, or wake a program for nothing.
- Know uwui's interface, its windows or its GPU: a program without them uses these crates too.
- Know what the crates built on it ask: a notification, a file.

The rules that a change must respect are on [their page](../../docs/rules/system.md).

## Tests

`src/linux/tests` runs it against a real `dbus-daemon` that each test starts for itself, never the person's, with a portal that the
tests play: silent, passed off by another program, gone and back.
