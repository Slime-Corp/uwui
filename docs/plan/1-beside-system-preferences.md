# The system's preferences read

- **Goal.** A program follows light or dark, contrast, less motion and the rest, as the person sets them.
- **After.** 1.1 and D-Bus.
- **Holds.**
  - The crate `uwui-system-preferences`, on Linux and Windows: [the rules](../rules/preferences.md). The crate `windows` that it needs is put to the owner first.
  - The first frame waits for nothing: it starts on the last values known, and changes if the portal answers otherwise.
  - Linux's portal gives neither the size of text nor less transparency: say where they are read, or that they are not.
- **Done when** each preference changed on the system shows in the example on Linux and Windows, and nothing polls.
