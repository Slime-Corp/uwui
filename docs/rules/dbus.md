# How uwui speaks D-Bus

Concerns: `crates/uwui-dbus`, `fuzz`, `scripts/fuzz.sh`

What uwui's client of D-Bus may hold, take and show. Why it is a crate alone, and what is written later, are on [another page](independence.md).

- **One client for uwui and Yuna (owner).** It reads the address where a bus says that it listens. The words that name a program, what starts a bus, and the table of the calls
  that wait stay with who uses it.
- **It never waits.** No thread, no timer, no wake-up: its owner watches one socket in its own loop. A bus whose queue of connections is full gives `ConnectionError::Busy` rather than a
  wait, and the owner chooses when to try again. Refused: a thread that reads, and an executor, which would run in every program that asks one question of the desktop.
- **All of it is bounded, since any program of the session may write to another:** a message, its header, the values of its body, what a read takes, what waits to be written, the
  descriptors. The rustdoc has the figures. A bound counts what a message costs once read, its descriptors too, not its bytes alone: zbus gave way to messages of 4 MiB that took
  gigabytes (RUSTSEC-2026-0740), or copied their signature in each container (RUSTSEC-2026-0741). So a body is read into the crate's own `Value`, never into zbus's.
- **What is refused is told or closed.** A malformed message is left out and logged, and the stream goes on. One longer than the crate holds is given with its header alone, unless that
  is too long itself, and one whose descriptors did not all come without any, so that who waits for a reply hears of it. Only a length past the specification's ends the connection.
  Refused: to end it at the crate's own bound, since any program could then cut another from the bus.
- **A file descriptor belongs to one message,** the one that holds the last byte it came beside: two messages may come in one read. It is given with it, or closed: with a message
  refused, beside bytes that no message holds, when nobody takes it, and as the connection ends. Who opens a connection says whether it takes any; if not, the system closes them, and
  the message is still given. Refused: not to negotiate them with the bus, since dbus-broker then disconnects who subscribed to a signal that brings one.
- **The same rules hold for the names that are sent and those that come.** A name that a program took from a message may go into its own, and a bus disconnects whoever sends a bad one.
- **The signature follows from the types.** Nobody writes one by hand, so that a structure is never sent for two arguments, which GTK tells apart. `Type` is closed: a type of a program
  is sent as a tuple.
- **Who sent a message is what the bus writes in it.** The serial of a reply does not prove who answers: with the policy that dbus installs for the session, any program may send one
  unasked through `dbus-daemon`, which a test does; `dbus-broker` drops it. A program that must be sure asks the bus who holds the name that it calls, believes that from the bus
  alone, and takes a reply from that holder, or an error from the bus itself, which answers for who is gone. A comparison with the well-known name would refuse every good reply but the bus's.
- **No test touches the person's buses:** each starts a `dbus-daemon` of its own, in a folder of its own, under the policy that dbus installs: a stricter one hid that replies
  can be forged.
- **What a fuzzer finds joins `fuzz/seeds`,** which `cargo test` runs, with the fix. `fuzz` is a project apart, on a nightly compiler (owner), with
  `libfuzzer-sys`, for D-Bus and for [X11](../../crates/uwui-x11/README.md) alike, so that nothing of it enters uwui.

## Not built yet

- **The encoding is uwui's own,** with [its other parts](independence.md). Until then zbus 6 does it, behind `wire.rs`, the one module that names it.
- **A string whose last byte is not zero is refused.** zbus skips that byte without a look; what is read stays right, and a bus refuses such a message before it comes.
- **The fuzz targets run in CI** with the reader of KDL's, [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left). Until then they run by hand, before a change of what reads.
