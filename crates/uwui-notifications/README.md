# uwui-notifications

The system's notifications, for any program, on uwui or not: a title, a text, an image and buttons, replaced in place, withdrawn, and which was
pressed.

```rust,ignore
let notifications = Notifications::new(&system, "Notes");
let question = Notification::new("Delete the list?")
    .text("Groceries, 12 lines")
    .button("keep", "Keep")
    .button("delete", "Delete…");
notifications.show("groceries", question).await?;
// In a task of its own:
loop {
    let press = notifications.pressed().await;
    window.bring_to_front_with(press.token());
    answer(press.notification(), press.button());
}
```

## Role

- `Notification` is what one says and offers. `Image` is the pixels that it shows.
- `Notifications` holds a program's, each under a name that the program chooses: `show` shows one or puts it in the place of the one of that name, `withdraw` takes it
  back, `pressed` waits for the person. What still shows is withdrawn with it, at the next turn of the program's
  loop on Linux, at once on Windows; a program that is killed leaves it.
- `Press` says which notification and which button, once for each, with the token that lets a window come to the front.
- `NotificationError` says why one does not show: no notifications on this system, or a server of them that ended, refused or does not read.

`System` comes from [`uwui-system`](../uwui-system/README.md), whose README says who turns it.

## What each system does

| Linux | Windows | Elsewhere |
|---|---|---|
| the desktop's server, `org.freedesktop.Notifications` | toasts, asked by a thread of the crate's, for a program that nothing installed | nothing yet: the answer is `Unavailable` |

On Windows, the program's name is written in the person's registry until their session ends, and an image in their temporary folder until its toast goes.

## Dependencies

`uwui-system` and `thiserror`; on Linux, `uwui-dbus`; on Windows, `windows` and `windows-core`; on both, `tracing`.

## What it must not do

- Present a press as proof of the person: any program of the session may make one.
- Tell of a press on what the program has replaced, withdrawn or heard pressed already.
- Listen to the server while the program shows nothing, start a thread on Linux, wake a program at rest, or hold it while Windows answers, but as it ends.
- Write in the log what a notification says.

The rules that a change must respect are on [their page](../../docs/rules/notifications.md).

## Tests

`src/linux/tests.rs` plays the server on a bus of its own, well then badly: silent, gone and back, lying, passed off by another program. `src/windows/tests.rs` plays the
thread that asks Windows; the real toasts are shown and pressed by the tests of [`uwui-desktop`](../uwui-desktop/README.md). By hand, the example [`notify`](examples/notify.rs).
