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
  loop; a program that panics or is killed leaves it.
- `Press` says which notification and which button, once for each, with the token that lets a window come to the front.
- `NotificationError` says why one does not show: no notifications on this system, or a server of them that ended, refused or does not read.

`System` comes from [`uwui-system`](../uwui-system/README.md), whose README says who turns it.

## What each system does

| Linux | Elsewhere |
|---|---|
| the desktop's server, `org.freedesktop.Notifications` | nothing yet: the answer is `Unavailable` |

## Dependencies

`uwui-system` and `thiserror`; on Linux, `uwui-dbus` and `tracing`.

## What it must not do

- Take a press for the person's: any program of the session may make one.
- Tell of a press on what the program has replaced, withdrawn or heard pressed already.
- Listen to the server while the program shows nothing, start a thread on Linux, or wake a program at rest.
- Write in the log what a notification says.

The rules that a change must respect are on [their page](../../docs/rules/notifications.md).

## Tests

`src/linux/tests.rs` plays the server on a bus of its own, well then badly: silent, gone and back, lying, passed off by another program. By hand, the
example [`notify`](examples/notify.rs).
