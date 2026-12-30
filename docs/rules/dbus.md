# How uwui speaks D-Bus

Concerns: `crates/uwui-dbus`, `fuzz`, `scripts/fuzz.sh`

What uwui's client of D-Bus may hold, take and show. Why it is a crate alone, and what is written later, are on [another page](independence.md).

- **One client for uwui and Yuna (owner).** The words that name a program, what finds or starts a bus, and the table of the calls that wait stay with who uses it.
- **It never waits.** No thread, no timer, no wake-up: its owner watches one socket in its own loop. A bus whose queue of connections is full gives `ConnectionError::Busy` rather than a
  wait, and the owner chooses when to try again. Refused: a thread that reads, and an executor, which would run in every program that asks one question of the desktop.
- **All of it is bounded, since any program of the session may write to another:** a message, its header, the values of its body, what a read takes, what waits to be written, the
  descriptors. The rustdoc has the figures. A bound counts what a message costs once read, not its bytes alone: zbus gave way to messages of 4 MiB that took gigabytes (RUSTSEC-2026-0740), or
  copied their signature in each container (RUSTSEC-2026-0741). So a body is read into the crate's own `Value`, never into zbus's.
- **What is refused is told or closed.** A malformed message is left out and logged, and the stream goes on; one whose length cannot be believed ends the connection. A message whose
  descriptors did not all come is given all the same, without any, so that who waits for a reply hears of it.
- **A file descriptor belongs to one message.** It is given with it, or closed: with a message refused, when nobody takes it, and as the connection ends. A connection says as it opens
  whether it takes any; one that does not lets the bus keep them.
- **The same rules hold for what is sent and what comes.** A name that a program took from a message may go into its own, and a bus disconnects whoever sends a bad one.
- **The signature follows from the types.** Nobody writes one by hand, so that a structure is never sent for two arguments, which GTK tells apart. `Type` is closed: a type of a program
  is sent as a tuple.
- **Who sent a message is what the bus writes in it.** Any program may name any serial: a reply is one only if its sender is who was called.
- **No test touches the person's buses:** each starts a `dbus-daemon` of its own, in a folder of its own.
- **What a fuzzer finds joins `fuzz/seeds`,** which `cargo test` runs, with the fix. `fuzz` is a project apart, on a nightly compiler, so that nothing of it enters uwui.

## Not built yet

- **The encoding is uwui's own,** with [its other parts](independence.md). Until then zbus 6 does it, behind `wire.rs`, the one module that names it.
- **The fuzz targets run in CI** with the reader of KDL's, [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left). Until then they run by hand, before a change of what reads.
