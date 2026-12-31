# Panics and crash reports

Concerns: `crates/uwui-desktop/src/crash.rs`, `crates/uwui/src/drops.rs`, `crates/uwui/src/tree/close.rs`

What becomes of an interface where something panicked; what `uwui-desktop`, the *host* that runs an application in windows of its
own, does when a run fails, and what it leaves for who looks into it.

## What ends an application's run

- **A panic on the host's thread ends the run without `App::stop`,** nor any other call of the application, whether it came
  from its code, uwui's or the host's: the state that panicked could be written over the last good document. The application
  is not even dropped, since its `Drop` is its code too. Nothing is saved then: what survives is what the application kept
  before. The host lets go of the device and the windows, tells the panic on standard error, and ends the process with
  status 101, `EXIT_PANICKED`. ([ADR-0298](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0298-a-panic-ends-a-run-without-stop-the-same-rule-in-both-hosts.md),
  [ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **The panic is caught within each call that the platform makes of the host:** one that left some of these calls would
  abort the process. ([ADR-0298](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0298-a-panic-ends-a-run-without-stop-the-same-rule-in-both-hosts.md))
- **A failure is not a crash.** When the host fails, or the application's `start`, the run ends cleanly, and the host tells
  why. A panic that follows gives its own status, the failure told all the same.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **A second termination signal, half a second or more after the first, ends the process at once,** with status 130,
  `EXIT_TERMINATED`, and no call of the application, even one that stayed open at the first: to insist always ends a run.
  The next start counts it as a crash.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md),
  [M6d.7a2b3](https://github.com/Slime-Corp/SlimeEngine/blob/21a3c678541b01d74cd614354d939970b984b0a2/docs/stage-6d.md#m6d7a2b3--crashes-and-panics))

## An interface that panicked

- **uwui catches no panic of a widget nor of a program's closure:** it comes out of the call that the host made, and the host catches it. That interface, a `Ui`, is then only let go, by `Ui::close` or as it
  is dropped; another beside it is as it was. Refused: a panic caught within uwui, which would go on with a state half written. Checked by `a_panic_at_each_call_closes_its_interface_alone`, which has each call of a widget and of its
  program panic in turn.
- **Each thing that the program gave goes in a catch of its own,** a state, a description, a signal's value, a closure, a task: one that panics as it goes keeps none from going, though the interface goes by a panic itself, or though others take their place. Several are kept in an `Apart`, never in a `Vec`, whose own drop meets the second panic as it unwinds for the first. `Ui::close` tells
  how many did, and the log where nothing calls it, but for what is dropped as another panic unwinds. An element removed as the interface lives goes so too, then the first panic goes on.
- **A state never leaves the tree while a call runs,** `unmount` included, and a description or a live builder stands in a `Contained`, wherever it is held: dropped as a panic unwinds, either could throw a second one, at which Rust ends the process.
- **Not contained,** beside what [the contract with Yuna](yuna-failures.md#what-fails) names: a state, a description or a closure that holds two values which both panic as they go; what a call that panics held itself, a closure that it was being given or a value of the task
  that it polled, where that panics again; a program built to abort at a panic, as on the web.

## Crash reports

- **They stay on the machine,** in a directory for each application, named by its identity, in the user's state directory;
  the user's home directory is written `~` in them. A test or a tool that runs an application gives it an `XDG_STATE_HOME`
  of its own, or it writes in the user's.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **The user alone reads them,** where the system has modes: the directory and its files are made so. Checked by
  `what_a_run_leaves_is_the_user_s_alone`.
- **They are never a reason to stop:** what fails there is told on standard error, and the run goes on.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **The hook of panics writes nothing,** since a panic within a hook aborts the process, and a write may fail. It keeps what
  a report needs; the host writes the report once it caught a panic that ends the run. A panic that the application catches
  itself, or one on another thread, leaves none: it ends no run.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **A *marker* finds the runs that did not end.** A run makes this file before its window opens, holds its lock, and removes
  it at a clean end; the system lets the lock go however the process ends. A start that finds a marker that no live run holds
  tells it on standard error, with where the system may keep its own report, counts a crash, then removes it.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **The hours of use are never overstated.** A run that was killed counts no time, its length unknown, and markers are
  counted before they are removed. What a later version wrote, a marker or the count, is left as it is, and so is a count
  that does not read: nothing is counted then, and a crash found is told all the same, once.
  ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))

## Not built yet

- **The last lines of the log** join a report once uwui keeps a log of its own; until then, the report says that none is
  kept. ([ADR-0306](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md))
- **Whether a second process writes *minidumps*,** which would tell a crash that is not a panic, is decided later, on
  figures: its wakes at rest, its memory beside a blank window's, the symbols to keep for each build.
  ([ADR-0270](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0270-uwuis-desktop-host-on-a-windowing-layer-of-its-own-cut-by-platform-m6d7-cut-in-six.md))

## See also

- [uwui's desktop host](desktop.md): an application's calls, and what closes its windows
- [Errors and open types](errors.md)
- [The contract between uwui and Yuna](yuna.md), the owner's compositor: what it does when an interface fails
