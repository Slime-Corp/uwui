# The system's preferences read on Windows

- **Goal.** A program knows light or dark, contrast, less motion and the rest, as the person sets them on the system. Linux is done: [the rules](../rules/preferences.md).
- **After.** The owner's answer: which calls read them. The crate `windows`, which uwui has already for the GPU and the input of text, is recommended: calls documented by Microsoft, without
  `unsafe`, and Windows tells each change. The other way is the registry's keys, through `windows-sys`: undocumented, and with `unsafe`.
- **Holds.**
  - `uwui-system-preferences` gains its part for Windows; its door, `Reader`, stays. The first frame waits for nothing there either.
  - Windows tells a change on a thread of its own, where Linux's host watches a socket: the reader starts before the window opens, when no waker of the loop is there yet.
  - `AnimationsEnabledChanged` came with Windows 10's version 2004, and uwui runs from 1803 on: before it, say what is read, and when.
  - `AccessibilitySettings` may want a window of a kind that uwui has not: try it on a hosted machine first.
- **Done when** each preference changed on Windows reaches the interface and the example's screen, in a test that CI runs there; nothing polls.
