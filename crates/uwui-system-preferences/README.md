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

| | Linux | Elsewhere |
|---|---|---|
| Light or dark | the desktop's settings portal | not read yet |
| Contrast | the portal, else GNOME's `high-contrast` | not read yet |
| The size of text | GNOME's `text-scaling-factor`, through the portal; no other desktop's | not read yet |
| Less motion | the portal, or GNOME's `reduced-motion` or `enable-animations` | not read yet |
| Less transparency | no desktop says it | not read yet |
| The window's buttons | the portal, else GNOME's `button-layout` | the system's own order |

## Dependencies

- `uwui-types`, the preferences. `uwui-dbus`, on Linux, the bus. `tracing`, as uwui's other crates.

## What it must not do

- Wait, start a thread on Linux, or wake a program for nothing.
- Believe a program of the session that does not hold the portal's name.
- Depend on uwui's core, or know what an interface does with a preference.

The rules that a change must respect are on [their page](../../docs/rules/preferences.md).

## Tests

`src/linux/tests` runs it against a real `dbus-daemon` that each test starts for itself, never the person's, with a portal
that the tests play.
