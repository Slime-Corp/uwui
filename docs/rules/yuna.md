# The contract between uwui and Yuna, the owner's compositor

Concerns: `crates/uwui-hosting`, `crates/uwui-render`, `crates/uwui/src/host.rs`

Yuna, the owner's compositor on Wayland, puts every program's windows on the screen. It will draw its own
interfaces with uwui, within its process and on its Vulkan device, where a fault of uwui's could end the
person's whole session. Below, the *host* is Yuna, the *guest* uwui, a *target*
an interface on one screen, the *GPU half* all that the guest holds on the device.

The crate [`uwui-hosting`](../../crates/uwui-hosting/README.md) holds the contract's version 1: its types, whose rustdoc says what each call
owes, a stand-in for each side, and the cases that try them. Neither real side is written.

## The crate

- **One small crate, on `uwui-types` alone (owner):** neither uwui nor a binding to Vulkan, so that Yuna builds it without either and keeps its own `ash`. `scripts/check.sh`
  checks it. Refused: a crate in Yuna's repository, shaped by one side alone, and nothing written before uwui comes to Yuna, its faults found late.
- **Each case is written once,** for a stand-in and for a real side: each side against the other's stand-in, then both together. None is judged by a duration. Between the two
  sides, `Watched` checks every call against the contract.
- **A change of what a side must *do* is a new version (owner),** with a case that fails before it, since no compiler sees it. Yuna names one exact commit of uwui, which holds the contract
  and the guest: two versions never meet, and nothing is read as a program runs. Yuna runs the cases at each change of that commit.
- **No `unsafe` in the crate:** a handle is a number there. Each real side is made by an `unsafe` function, whose promise covers every later call: only a side that keeps the contract makes them.

## The calls

- **The guest is passive (owner):** the host calls, it answers. It has no thread and no clock, never waits, and reads no file but in the call `prepare`. So the same calls run on a task of
  the host's, or inline under a clock moved by hand.
- **`next` says when to draw,** now, at a time, or never, and is asked again after each call: at rest, nothing calls, submits nor wakes. Times are on the host's clock, the time
  asleep counted. After a draw that was a fault, the host draws again unasked: the guest may not know that its frame was lost.
- **Before a first interface opens,** there is neither task nor GPU half, and nothing calls the guest.
- **`draw` answers *drawn*, *unchanged* or a fault.** The host believes the door, not the answer: if its number did not move, a frame said drawn is a fault (`check_answer`).
- **What drops something waits for the GPU first.** `release`, `close`, and the first draw into a new set of images come once the guest's work on what they drop is done. The guest
  drops it there and then: at rest, no later call would come to do it.
- **Events, answers, questions, preferences and meaning** are no part of the contract: they stay in [uwui's API for hosts](host-api.md) (owner).

## The GPU

- **The device is lent as raw Vulkan handles (owner),** with the version, the extensions and the features turned on. The guest publishes the names that it requires, those that it wants wherever the GPU
  offers them, and what its images need. What lacks is refused by its name.
- **uwui submits through the host's *door* alone (owner):** `submit`, the last number accepted, whether a number is reached. Mesa's driver for AMD gives one graphics queue, which one thread at a time may use.
  Refused: the queue's lock lent to uwui, where one call forgotten is undefined behaviour; the driver's own lock, a recent extension that leaves out machines and cannot refuse a guest given up; and a
  device or a process of uwui's own.
- **The door's lock is held during the driver's call alone.** The door never holds work back and never panics. Closed, it refuses everything: a guest that was given up cannot come back and draw.
  Each lending has a door of its own.
- **The door has no wait for idle.** uwui never waits for the GPU.
- **The host makes the images,** two or three for each target, and new ones for a new size or scale. Version 1 has 8 bits a channel, RGBA or BGRA, sRGB-encoded *then* multiplied by alpha (owner); other
  colours stay possible, as values of the contract.
- **An image is handed over once nothing reads it any more:** *undefined* the first time and after any fault, else in the layout for sampling, in which it comes back. It shows once its number
  is reached; until then, the one before stays.
- **Too costly, an interface loses effects first, then its rate (owner):** a whole division of the screen's, kept a second at least. Refused: effects alone, since an interface still too costly would make
  the whole screen miss images; and the rate alone, less fluid on modest machines.

## Left out of version 1

- **Live windows inside an interface,** designed with Yuna's overview, which needs them; blur; what changed between two images; HDR; a second GPU, though each target names its GPU half (owner).

## Not built yet

### Yuna's three rules

- **A failure of uwui never takes Yuna down (owner):** the interface is dropped and built again. [What fails](yuna-failures.md#what-fails) names what cannot be contained.
- **uwui's time in each of Yuna's frames** is counted, and checked in CI (owner).
- **Over a game in full screen,** uwui draws nothing unless the person opens an interface (owner).

### The two real sides

- **They wait until Pluto,** the owner's client for driving agents, runs on uwui on its three platforms (owner). Yuna's side comes first, against the stand-in of uwui.
- **The cases that ask for a driver or for uwui's drawing** come with them, listed in the documentation of `uwui_hosting::cases`; on a software device in CI, on a GPU in an agent's run. Today,
  the stand-ins know a simulated device alone.
- **The task's scheduling priority is never below that of the host's own thread.** A guest that the scheduler stops with the door's lock in hand keeps the host waiting, up to 5 ms in a trial at equal
  priority, on a loaded machine.
- **The door's numbers are on a timeline semaphore of the host's.** The host may put work of its own before and after the guest's, to time it and to wake its loop.
- **Each submission has a budget,** set on the first real interface. Atlases and pipelines are made in `prepare`, in pieces.
- **Each `Ui` has its fonts,** and what is drawn names those that it is of, so that one renderer serves several interfaces: at [uwui's Stage 1](stages.md).

## See also

- [Presses that grant something in Yuna, and what fails there](yuna-failures.md)
- [How uwui reaches the GPU, and what a host lends it](gpu.md): the other way, uwui recording into its host's commands
- [Errors and open types](errors.md), [panics and crash reports](crashes.md)
