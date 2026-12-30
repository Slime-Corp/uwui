# The system's preferences read

- **Goal.** A program knows light or dark, contrast, less motion and the rest, as the person sets them on the system.
- **After.** Nothing: [the client of D-Bus](../rules/dbus.md) is there.
- **Holds.**
  - The crate `uwui-system-preferences`, on Linux and Windows: [the rules](../rules/preferences.md). The crate `windows` that it needs is put to the owner first.
  - The first frame waits for nothing: it starts on the last values known, and changes if the portal answers otherwise.
  - Linux's portal gives neither the size of text nor less transparency: say where they are read, or that they are not.
  - Light or dark and contrast join `Preferences` here, which stays what the person chose in the application; the reader completes it with what the system says. uwui's look follows them once it exists, at 1.30.
  - The desktop's own order of the window's buttons, GNOME's setting, read through the portal: [the rule](../rules/frame-bar.md).
- **Done when** each preference changed on the system reaches the interface, and the example writes them on its screen, on Linux and Windows; the bar's buttons follow GNOME's order; nothing polls.
