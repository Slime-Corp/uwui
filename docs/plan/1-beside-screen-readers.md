# uwui's own interface over screen readers

- **Goal.** The library that speaks to screen readers can be replaced without breaking a program.
- **After.** Nothing.
- **Holds.**
  - Roles, actions and updates in uwui's words, turned into AccessKit's in one place. SlimeEngine, which uses `uwui-accesskit` until its port, is told before.
  - Its thread wakes twice a second at rest on Linux: say whether the interface can end it before the bridge is replaced.
- **Done when** no type of AccessKit's crosses a public interface, and `scripts/screen-reader-check.sh` gives what it gave.
