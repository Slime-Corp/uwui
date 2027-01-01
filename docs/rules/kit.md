# What is tried on every widget

Concerns: `crates/uwui-testing/src/kit.rs`, `crates/uwui-testing/src/kit`, `crates/uwui/src/behaviour/trial.rs`

How who writes a widget, uwui's or their own, knows that it keeps an agent out of what is [the person's](agent-acts.md) and lets its interface go [whole when it panics](crashes.md).

- **`uwui_testing::Way` is the list, call by call, of the ways by which an act reaches a widget,** the person's and an agent's. A way that uwui gains is added there in the same change: whatever is not on it is tried by
  nobody.
- **The kit, `uwui_testing::Kit`, tries each way on interfaces of its own:** the widget free, guarded, disabled, then removed, disabled, guarded or covered as the person holds it. What it tells, and whose act that is, goes to the test, which alone knows
  what the widget should tell; what no widget may do fails the kit itself.
- **What a sound widget does by itself is not an answer:** before the kit refuses one, it looks at another like it where nobody acts, as the act ends and a second later, since a widget may show the time, whether it holds the focus or lost it, or a number of its own. One that does several of these at once is let be: nothing tells what it does by itself from what is done to it. What a field shows of what is
  typed in it as it waits is not refused, and the kit does not look at whether it stays: `crates/uwui/src/tree/guarded_control_tests.rs` does, on uwui's own.
- **It hears what a widget tells by its context, no more:** one that calls a closure of its program's as it goes, as it is laid out or as it loses a press does so unseen. Nothing can stop a widget from it; its author must not.
- **Each trial has a test where it must refuse,** an interface that guards nothing or disables nothing, or that tells as an agent's what the person held, tried by all that `Kit::run` does: a kit that finds nothing would else pass for sound.
- **Each call that a way makes panics once in turn,** as it first comes and as it last does, and the interface must then go whole. The core throws, not the widget: so one written elsewhere is tried as it stands. Only the
  feature `test-input` builds what throws.
- **Each widget of uwui's that stands alone, and that a press or a key reaches, has a test that runs the kit,** in the crate's own tests, and so should each that a program writes. What stands only within another, a tab, a segment, a splitter, the header of a section, a
  floating panel, a window's own buttons, is [not tried yet](../debt.md#what-is-missing-or-wrong).
- **`Kit::check_texts` shows a widget in the [fake language](messages.md),** as it is made, after each way, then as the mouse rests on it, acted on or not: a text that stays as it was, is cut, or goes past its box fails. The test names the literals that it expects.
- What only the messages of agents refuse, while the person types, is tried in `crates/uwui/src/agents.rs`.
