# uwui-system-preferences

What the system says of a person's preferences: light or dark, contrast, the size of text, less motion, less
transparency, and the order of a window's buttons; then each of their changes. uwui's hosts call it, and an engine's
platform layer may; an application never names it, and reads the result from its interface.

## Role

- `Reader` asks the system and keeps what it says. It never waits: it starts on the last values known, kept in a file
  that its owner names, and gives the system's own once they come. Its owner watches it in the loop that it has already.
- `SystemPreferences` is what the system says, each thing left unsaid where it does not. `Preferences::or`, of
  `uwui-types`, completes what a person chose in the application with it.

## What each system says

| | Linux | Windows | Elsewhere |
|---|---|---|---|
| Light or dark | the desktop's settings portal | the background of its windows, by `UISettings` | not read yet |
| Contrast | the portal, else GNOME's `high-contrast` | a contrast theme, by `AccessibilitySettings` | not read yet |
| The size of text | GNOME's `text-scaling-factor`, through the portal; no other desktop's | `UISettings` | not read yet |
| Less motion | the portal, or GNOME's `reduced-motion` or `enable-animations` | `UISettings` | not read yet |
| Less transparency | no desktop says it | `UISettings` | not read yet |
| The window's buttons | the portal, else GNOME's `button-layout` | the system's own order | the system's own order |

Windows tells a change on a thread of its own: its owner gives the reader what wakes its loop (`Reader::set_waker`).

## Dependencies

- `uwui-types`, the preferences. `uwui-dbus`, on Linux, the bus. `windows`, on Windows, Microsoft's own crate. `tracing`, as uwui's other crates.

## What it must not do

- Wait, start a thread on Linux, or wake a program for nothing. On Windows, one thread loads the settings, then ends.
- Believe a program of the session that does not hold the portal's name.
- Depend on uwui's core, or know what an interface does with a preference.

The rules that a change must respect are on [their page](../../docs/rules/preferences.md).

## Tests

`src/linux/tests` runs it against a real `dbus-daemon` that each test starts for itself, never the person's, with a portal
that the tests play. On Windows, `src/windows.rs` reads the settings of the machine and changes none; `uwui-desktop`'s test
`the_persons_settings_reach_the_window_as_they_change` changes them, on CI's machine alone. `tests/apartment.rs` has a program of its own.
