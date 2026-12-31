# One instance of a program

Concerns: `crates/uwui-one-instance`

A program started again while it runs hands what it was given to the one that runs, which comes to the front, and ends. What the
crates that ask something of the system share is on [its page](system.md).

- **The question comes before the program opens anything,** since a start that only ends needs nothing. It waits there, ten seconds at most:
  no loop runs yet.
- **A start is told that it was taken once the step that took it is done and the program goes on,** before the frames, which may be long: never as its message comes, nor at the taking, since a first
  that ends, crashes or hangs then would lose it. A first that leaves gives its place to one that waits. One taken as a frame runs a task waits for the next turn. Checked by
  `a_start_that_comes_as_the_program_ends_takes_its_place`, which makes the calls of the host in its order, and in the host itself by
  `another_start_gives_what_it_was_given_to_the_first_which_comes_to_the_front`.
- **A start that waits no more is not taken later:** it says until when it waits, a second before it stops, and the first leaves it out from then on.
  Else a program that hung would open again what the person has opened since.
- **One that nobody takes runs,** unless the program chooses otherwise: the person asked for it. It is told why, `Alone`, as a program whose
  files bear one user alone must know.
- **What a start gives is its arguments and its folder, whole, as a new process has them,** and the program reads them with the same code. It is bounded and has a
  version: a first that reads another refuses it, and the start runs. What waits is bounded by its size, not by a number: a file manager starts the program once
  for each of the files that a person opens together.
- **Any program of the session may send one, or hold the name first.** So nothing of it is run nor opened by the crate, nor written in the log, and the
  start believes only the answer of who holds the name, as the bus says.

## On Linux

- **The name on the bus is held without a queue and never given up to who asks.** The object and the calls are those of `org.freedesktop.Application`,
  so that a desktop's launcher opens files with the program that runs; what a start of uwui's adds is one entry, `uwui-start`, among theirs.

## Not built yet

- **Windows,** with [S3](../plan/system.md): until then each start there is `Alone`.
