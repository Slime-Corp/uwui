# uwui-one-instance

One instance of a program, on uwui or not: a second start hands what it was given to the one that runs, and ends.

```rust,ignore
let system = System::new(Identity::new("org.example.Notes")?);
let starts = match uwui_one_instance::claim(&system) {
    Claim::First(starts) => Some(starts),
    Claim::Given => return, // the one that runs took it
    Claim::Alone(why) => None, // nothing tells, or it hangs: the program chooses
};
// Then the files, the window and the GPU. In the program's loop, or a task of it:
while let Some(start) = starts.next().await {
    open(start.arguments(), start.folder());
    window.bring_to_front_with(start.token());
}
```

## Role

- `claim` says whether this start is the first, before the program opens anything. It gives the one that runs what this one was given, and
  waits until the program there takes it.
- `Starts` holds the program's place, and gives the next starts one by one.
- `Start` is what one was given: its arguments, its folder, and the token that lets a window come to the front for it.
- `Alone` says why a start runs without knowing the others, or beside one that does not answer.

`System` comes from [`uwui-system`](../uwui-system/README.md), whose README says who turns it. A program on uwui's desktop host gives its own to
`uwui_desktop::run_on`.

## What each system does

| Linux | Windows | macOS |
|---|---|---|
| the program's name on the session's bus, and [`org.freedesktop.Application`](https://specifications.freedesktop.org/desktop-entry-spec/latest/dbus.html), by which a desktop's launcher opens files with it too | a mutex of the session, and a window never shown, on a thread of its own, that hears the others | nothing yet: the answer is `Alone(Unavailable)` |

## Dependencies

`uwui-system` and `thiserror`; on Linux, `uwui-dbus`, `rustix`, for a wait before the program has a loop and the clock that both starts read,
and `tracing`; on Windows, `windows-sys` and `tracing`.

## What it must not do

- Run or open what another start gives: it is data, which any program of the person's session may send.
- Say that a start was taken before the program took it.
- Wait without end, start a thread on Linux, or wake a program at rest. On Windows, its one thread sleeps in the system's wait.
- Write in the log what a start was given.

The rules that a change must respect are on [their page](../../docs/rules/one-instance.md).

## Tests

`cargo test -p uwui-one-instance`: on Linux, starts that meet on a `dbus-daemon` of the test's own, forty at once, a first that ends, hangs or
reads another version, and hostile callers; on Windows, the same through its own means, a first of another process killed among them. The whole, with windows, is in `uwui-desktop`'s
[`rest`](../uwui-desktop/tests/rest.rs) and [`windows`](../uwui-desktop/tests/windows/once.rs). By hand, the
example [`once`](examples/once.rs).
