# uwui-testing

Tests of a program on uwui, without a window: they find an element by its role and its name, use it as a person does, read the
interface as text, and assert ([uwui made for the agents that write with it](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/for-agents.md)).

An application on uwui's desktop host opens itself with `uwui_desktop::testing::open`, that crate's feature `testing`, as a
development dependency:

```toml
[dev-dependencies]
uwui-desktop = { version = "…", features = ["testing"] }
```

```rust,ignore
#[test]
fn a_name_added_is_listed() {
    let mut app = testing::open(look(), window(), Application::default());
    app.find(Role::TextInput, "name").write("Milk");
    app.find(Role::Button, "Add").press();
    app.shows("Milk");
}
```

`cargo test` is the one command: it gives the errors, the tree and an image.

## Role

- `Tested` drives a program: it gives the interface the pointer, the wheel and the keys, where a person would, and lets simulated
  time pass until nothing moves. A press on what is covered, out of sight or disabled fails, as a person's would.
- It lists the declared [actions](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/actions.md) that no agent may run, for a program to see what it forgot to open.
- It fails on what the program runs on with and that no call told it, `Ui::problems`: a token that no list declares, a text whose
  style names no font that is there, a shortcut that runs nothing, a class that no rule names, two children of one key, a widget that ignores each new description.
- Every failure is told at the test's own line, in the form of all of uwui's errors: what is wrong, then `  fix: ` and what to do.
- A test that fails writes the interface as text on the standard error, and the path of each window's picture, a PNG in
  `uwui-tests` in Cargo's target directory, or else in the temporary one. `UWUI_TEST_REPORT=1 cargo test -- --nocapture` has those that pass write them too.

## A widget of one's own

`Kit` tries a [widget](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/behaviour.md) that a program writes, or one of uwui's, by each `Way` that an act of the person's or of an agent's reaches it: guarded,
disabled, taken away as the person holds it, then with each of its calls panicking in turn. It gives what each way made the widget tell, for the test to say what is
expected.

```rust,ignore
#[test]
fn the_knob_keeps_an_agent_out() {
    let tried = Kit::new(interface, || knob(50.0)).value("70").run();
    let clicked = tried.iter().find(|each| each.way == Way::Click).expect("tried");
    assert!(clicked.told.is_empty());
}
```

`Kit::check_texts` shows the widget in a fake language, each message changed and longer, and fails where a text stays as it was, which
[no translation would reach](https://github.com/Slime-Corp/uwui/blob/main/docs/rules/messages.md), or has no room.

```rust,ignore
#[test]
fn the_song_s_row_can_be_translated() {
    let row = || song_row(literal("Évora.flac"), 3);
    Kit::new(interface, row).literals(&["Évora.flac"]).check_texts();
}
```

## Entry points

- `Tested`: `find`, `shows`, `hides`, `press_keys`, `wait`, `wait_to_show`, `close`, `tree`, `picture`, `actions_kept_from_agents`.
- `Found`, what `find` gives: `press`, `write`, `hover`, `scroll`, `meaning`, and `find` below it.
- `Kit`, `Way` and `Tried`, for who writes a widget.
- `Program`, what a host implements to have its programs tested: `uwui-desktop` does.

## Tests

`src/tests.rs` drives a small program of its own. `crates/uwui-desktop/tests/application.rs` tests the desktop host's example,
`application`, whole, on each system that CI builds. `tests/parts/` draws three widgets, two of its own and `uwui-components`' check box, a dev
dependency, with the pieces of a look of another module, light or dark, and has the kit try each. `tests/texts.rs` shows each of `uwui-components`' widgets in
the fake language.

## Dependencies

`uwui`, with its feature `test-input`, and `png`, which writes the pictures.

## Must not

- Know a window, a GPU or a host: `Program` is all that it asks of one.
- Reach what a person cannot: no way to call an element that is covered, nor to read a program's state.
- Offer a way to silence a problem: its fix is the way.
