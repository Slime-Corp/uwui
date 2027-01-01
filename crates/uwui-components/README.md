# uwui-components

uwui's widgets, each written on [the contract](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/widgets.md) that any
crate's are, `uwui::behaviour`: whoever writes a widget reads one of these first.

## Role

It holds the widgets that uwui offers beside its core, one module each: a function that gives an `Element`, its values each a value or a
closure that follows signals, its texts each [a message or a literal](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/messages.md). The core's own kinds come here one after the other during uwui's
[Stage 1](https://github.com/Slime-Corp/uwui/blob/main/docs/PLAN.md#stage-1).

- `check_box`: a box that is checked or not, with its label. Its parts are `box`, `tick` and `label`.

## Entry points

A function for each widget, and `KINDS`, the kinds that style sheets name: a program gives them with its look, `Look::kinds`, or to its interface
by `Ui::declare_kinds`, before its sheets. Each kind is public too, as `CHECK_BOX`, for a look of another crate to
[draw it](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/parts.md) with pieces of its own.

## Tests

`tests/check_box.rs`: what it shows, means and tells the program, against a picture kept as text, `tests/reference/`. What every widget is
given and when it is called again is the contract's, tested in `uwui`. `uwui-testing` shows each in a fake language, `tests/texts.rs`, where a new kind
needs its case.

## Dependencies

`uwui` alone.

## Must not

- Use what a program's widget lacks: `scripts/check.sh` refuses any other crate of uwui's, and the core names no component.
- Hold a widget that nothing asks for yet.
