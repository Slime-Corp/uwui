# uwui-file-dialogs

The system's own windows that choose files, for any program, on uwui or not: a future of what the person chose.

```rust,ignore
match FileDialog::new().title("Attach").open_several(&system).await {
    Ok(Some(files)) => attach(files),
    Ok(None) => {} // the person closed the window
    Err(error) => tell(error),
}
```

## Role

- `FileDialog` says how the window begins, its title, its folder, and `over` which of the program's it stands, to close with it. `open`, `open_several`, `open_folder` and `save` show it, at once.
- `Answer` is the future. It runs in any executor, and tells apart a choice, a window closed and an error.
- `FileDialogError` says why nothing was chosen: no such window on this system, one that ended, an answer that does not read.

`System` comes from [`uwui-system`](../uwui-system/README.md), whose README says who turns it.

## What each system shows

| Linux | Windows | Elsewhere |
|---|---|---|
| the desktop's own, through its portal (`org.freedesktop.portal.FileChooser`), in a sandbox too | `IFileOpenDialog` and `IFileSaveDialog`, each on a thread that ends with it | nothing yet: the answer is `Unavailable` |

It stands over the program's window on Windows, on X11, and on Wayland where the compositor has `xdg_foreign`; else alone. An application on uwui
gives its own by `Window::as_parent`.

## Dependencies

`uwui-system` and `thiserror`; on Linux, `uwui-dbus`, `getrandom`, which names each request so that nobody guesses it, and `tracing`;
on Windows, `windows`, Microsoft's own crate, and `tracing`.

## What it must not do

- Believe a path from anyone but the portal, or one that names no file of this computer.
- Read, write or open what was chosen: its name proves nothing about what it holds.
- Start a thread on Linux, or write a path in the log.
- Hold an `unsafe` block out of `src/windows.rs` and its tests.

The rules that a change must respect are on [their page](../../docs/rules/system.md).

## Tests

`src/linux/tests.rs` plays the portal on a bus of its own, well then badly. `src/windows/tests.rs` shows Windows' windows on the desktop
of the machine that runs it, and answers them.
