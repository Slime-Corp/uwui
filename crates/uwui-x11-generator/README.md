# uwui-x11-generator

Writes the code of X11's messages in [`uwui-x11`](../uwui-x11/README.md) from the protocol's official descriptions, the XML
files of xcb-proto. A tool: no program holds it.

```sh
cargo run -p uwui-x11-generator     # in the development shell, which names the descriptions' folder in UWUI_X11_XML
```

## Role

- `read` reads a description whole, and refuses what it does not know, at its line: a part of the protocol is never left out in
  silence.
- `Library` puts the descriptions together, and checks that each name leads somewhere and that no two things share a name or a number.
- `write` gives the Rust code of what is chosen, or says what it does not know how to write yet: file descriptors, events of
  more than 32 bytes or of no fixed size, and replies whose members depend on a mask.
- `CHOSEN`, in `src/official.rs`, says what uwui-x11 has. To add a message, name it there, run the generator, and give it to the
  judge, [`references/x11`](../../references/x11/README.md), which does not build without it.

## Dependencies

[`uwui-xml`](../uwui-xml/README.md), which reads the XML; `rustfmt`, a program, which lays out the code.

## What it must not do

- Be needed to build uwui-x11: the code it writes is in the repository.
- Guess: what a description does not say plainly is an error.
- Read a stranger's descriptions: a damaged one is refused, but nothing bounds the time and the depth that thousands of types held in one
  another would take. uwui-x11, which reads a server's bytes, bounds both.

## Tests

- `tests/repository.rs`, on Linux, checks that the repository holds what the generator writes from the shell's descriptions, and that
  every official description is understood, those of the extensions that uwui-x11 has nothing of included.
- `tests/descriptions.rs` refuses descriptions that are damaged, name what is nowhere or make no sense.
