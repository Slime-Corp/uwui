# What is tried on every widget

Concerns: `crates/uwui-testing/src/kit`, `crates/uwui/src/behaviour/trial.rs`

How who writes a widget, uwui's or their own, knows that it keeps an agent out of what is [the person's](agent-acts.md) and lets its interface go [whole when it panics](crashes.md).

- **`uwui_testing::Way` is the list, call by call, of the ways by which an act reaches a widget,** the person's and an agent's. A way that uwui gains is added there in the same change: whatever is not on it is tried by
  nobody.
- **The kit, `uwui_testing::Kit`, tries each way on interfaces of its own:** the widget free, guarded, disabled, taken away as the person holds it. What it tells, and whose act that is, goes to the test, which alone knows
  what the widget should tell; what no widget may do fails the kit itself.
- **Each call that a way makes panics once in turn,** as it first comes and as it last does, and the interface must then go whole. The core throws, not the widget: so one written elsewhere is tried as it stands. Only the
  feature `test-input` builds what throws.
- **Each widget of uwui's has a test that runs the kit,** and so should each that a program writes.
- What only the messages of agents refuse, while the person types, is tried in `crates/uwui/src/agents.rs`.
