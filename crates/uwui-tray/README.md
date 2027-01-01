# uwui-tray

A program's icon in the system's tray, for any program, on uwui or not: its image, its tooltip, its menu, and which of them a person
pressed.

## Role

```rust,no_run
use uwui_system::System;
use uwui_tray::{Entry, Icon, Image, Tray};

async fn live_in_the_tray(system: &System, image: Image) -> Result<(), uwui_tray::IconError> {
    let tray = Tray::new(system, "Notes");
    let menu = |icon: Icon| icon.entry(Entry::new("open", "Open")).separator().entry(Entry::new("quit", "Quit"));
    tray.show(menu(Icon::new(image).tooltip("3 to do")))?;
    loop {
        match tray.pressed().await.entry() {
            None | Some("open") => println!("open a window"),
            Some("quit") => return Ok(()),
            Some(_) => {}
        }
    }
}
```

- `Icon` is what shows, whole: another `Tray::show` replaces it. `Entry` is a line of its menu, which may bear a mark or be greyed.
- `Tray::pressed` tells of a press, on the icon or on an entry, with the `ActivationToken` that lets a window come to the front.
- `Tray::is_shown` says whether a tray shows the icon now. A program on uwui's desktop host may then stay without a window, by
  `App::stays_open`.
- The `System` of `uwui-system` is the program's tie, turned by its loop: uwui's desktop host does so, and the example
  [`tray`](examples/tray.rs) shows how another program does.

| | Linux | Windows | Elsewhere |
|---|---|---|---|
| The icon | an object on the bus, `org.kde.StatusNotifierItem`, which the desktop's bars read | `Shell_NotifyIconW`, from a window never shown on a thread of the crate's | nothing yet |
| The menu | another object, `com.canonical.dbusmenu`, which the bars draw | a menu of Windows' | nothing yet |

## Dependencies

`uwui-system` and `thiserror`; on Linux, `uwui-dbus`; on Windows, `windows-sys`; on both, `tracing`.

## What it must not do

- Present a press as proof of the person: any program of the session may make one.
- Tell of a press on a line that the program has taken away or greyed, or that reads otherwise since.
- Say that the icon shows where nothing tells that somebody shows it.
- Start a thread on Linux, or wake a program at rest.
- Write in the log what the icon or its menu says.

The rules that a change must respect are on [their page](../../docs/rules/tray.md).

## Tests

`src/linux/tests.rs` plays the bars on a bus of its own, well then badly: absent, late, restarted, lying, apart from the one that keeps
the list. `src/windows/tests.rs` tries what Windows is given; the real icon is shown and pressed by the tests of
[`uwui-desktop`](../uwui-desktop/README.md). By hand, the example [`tray`](examples/tray.rs).
