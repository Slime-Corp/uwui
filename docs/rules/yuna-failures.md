# Presses that grant something in Yuna, and what fails there

Concerns: `crates/uwui-hosting`, `crates/uwui-render`, `crates/uwui/src/host.rs`, `crates/uwui/src/tree/boxes.rs`

Two parts of [the contract between uwui and Yuna](yuna.md), the owner's compositor, whose words it uses: a press by which the person grants something, and what becomes of a fault on either side. The
stand-ins of `uwui-hosting` keep these rules, and its cases check them; neither real side is written.

- **An interface, a `Ui`, holds nothing of the GPU's:** its renderer is made again, or replaced, without touching it. So a fault of the GPU leaves its state whole.

## A press that grants something

- **It counts only if it began once the layout shown had stood 500 ms (owner),** `GRANT_DELAY`, as long as uwui's own prompts wait, `PERSON_ROOT_DELAY`: a click or an Enter already on its way answers nothing. The delay starts
  again when an interactive box moves, comes, goes, is enabled or not, or when a root or a layer comes over it or leaves it, which the guest tells by a number that changes, `Ui::boxes_shown`. What only draws over a box, in its
  own root, is not told. Refusing works at once. Refused: a delay at the opening alone, since a list that moves later still shares the wrong window; and a second press to confirm, a gesture more each
  time, which an Enter on its way still confirms.
- **The layout shown must be the guest's own as the press reaches it,** before the press changes anything: one that ends after a box moved, and before the move shows, grants nothing, even if the move is not drawn yet. The
  answer carries its layout, and `Standing` judges both.
- **The keyboard's choice follows the item,** never its rank in a list that moves (owner).
- **A session that locks refuses the question that is open (owner).** So does any fault, closing it, or the end of the program that asked: never a grant. Refused: the question suspended while locked, whose asker
  may be gone.

## What fails

- **`release` drops the GPU half without waiting.** The host calls it once the guest's last number is reached, or the device is lost: on a lost device, the door says every number reached.
- **Two failures in a row close the interface (owner),** no frame of it shown between: the GPU refuses it something, or is lost on its drawing. The person opens it again. Refused: trying again without
  end, where Yuna works for an interface that shows nothing, or whose drawing stops the whole screen each time.
- **The person is told when an interface closes after a failure (owner):** a short message, in plain words, says what closed and that it may be opened again; the cause goes to
  the log. Several that close at once may share one. Yuna draws it without uwui, which has just failed. Closed because it was asked, nothing is told. Refused: the log alone,
  where a panel goes without a word.
- **A fault refuses the question of its own interface;** one in `lend`, or a lost device, refuses them all. What a call answers once the host has closed the door refuses none:
  the loss has refused what was open.
- **A question that a failure refuses is told too, though its interface stays open (owner):** the same short message says that nothing was granted, and that the program must ask again. A question whose
  interface closes with it has one message for both. Refused by the person, by a session that locks or by the end of the program, it is not told. Refused: the log alone, which would leave the refusal
  looking like the program's doing.
- **A device lent that lacks what uwui requires closes every interface at the first fault,** since it would lack it again. The person is told, and not that they may be opened again.
- **What counts:** any fault, a frame said drawn that was not submitted among them, but not what a call answers once the host has closed the door that it lent. One in `lend` counts for every interface
  open. After any fault, the interface is drawn once unasked, so that a failure long after is a first one.
- **A lost device counts for the interface whose work the GPU was on,** the oldest not finished, since the others only waited behind it. The host keeps what was finished before the loss: after it,
  the door says every number reached. The interface whose call told the loss counts it by half, or wholly with no such work: a driver that refuses its submissions so would else be asked without end. Lost
  at rest, it counts for none.
- **What this does not stop:** a drawing whose second frame always hangs the GPU, since a frame shows between; the interfaces told of its losses may even close before it. Nor work that loses the device after it was
  taken, while the GPU is still on another's: that one is counted, and its next frame clears it.
- **The cases give an interface 100 ms to be back,** on the host's clock, from the fault or the loss.
- **Each fault has its answer (owner):**

| What fails | What happens |
|---|---|
| A panic in uwui or an interface | Caught around the call alone, inline too. That interface closes, the GPU half is made again, the others keep their state |
| A panic as an interface is dropped | uwui [still drops the rest](crashes.md#an-interface-that-panicked), and tells how many panicked |
| The GPU refuses memory, an object or a submission | `release`, then lent again; states kept. The second failure in a row closes the interface |
| The device lost or replaced | `release`, then lent again; states kept. It counts as a failure as said above |
| A call past its limit, which the host sets | On a task: the door and the interfaces close, the session goes on, the person is told. They open again if the call returns, else once Yuna restarts. A device lost meanwhile is leaked with its images, a new one made beside. Inline: *not contained* |
| The guest stuck inside the driver; a second panic while the first unwinds, an abort, a stack overflow, undefined behaviour | *Not contained:* Yuna's keeper, which comes with its Stage 2b, restarts it |
| GPU work without end | *Not contained:* the screen stops until the driver resets; then the device is lost, as above |

## Not built yet

- **A device lost on work of Yuna's own** is no interface's failure: the stand-in host does not tell it apart, Yuna's side will.
- **A limit longer for `prepare` and on a software device** comes with Yuna's side: the stand-in host has one for every call.
- **Yuna's own panic hook lets a call of uwui's unwind inline:** Yuna marks its thread for that call alone. It comes with Yuna's side.
- **A test holds `GRANT_DELAY` equal to `PERSON_ROOT_DELAY`,** with uwui's side, the first crate that sees both.

## See also

- [Who lets an agent in](agent-rights.md): the same delay, in uwui today
