# A theme's change seen without compiling

- **Goal.** Pluto's look is tuned by eye.
- **After.** 1.11, [parts and looks](../rules/parts.md), done.
- **Holds.**
  - `uwui dev` watches a program's themes, sheets and shortcuts, and sends what changed: [the rules](../rules/reload.md). The crate `uwui-dev`.
  - A file at fault keeps the look before it, and says its line.
  - Rust's code reloaded waits: [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left).
- **Done when** a colour saved shows within 100 ms in the example, and a build that ships holds none of it.
