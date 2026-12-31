# uwui-hosting

The contract by which a compositor hosts uwui: it lends its GPU's device, makes the images, and says
when to draw; uwui draws in its process, and a fault of uwui's never takes it down. Yuna, the owner's
compositor, is the first host. The rules and their reasons are on two pages,
[the contract](../../docs/rules/yuna.md) and [what fails](../../docs/rules/yuna-failures.md); what each
call owes the other side is in the rustdoc.

**Neither real side is written yet:** no compositor calls uwui by this contract today. Here are its
types, a stand-in for each side, and the cases that both real sides will have to pass.

## Role

- **The types.** `Guest` is uwui as the host calls it: `lend`, `prepare`, `next`, `draw`, `close`,
  `release`. `Door` is the one way to the queue, which the host holds. `Needs` are the names that uwui
  asks of the device, `LentGpu` is what is lent, by Vulkan's raw handles, and `LentImage` what a frame is
  drawn into. `Standing` says which presses may grant something.
- **`watch`.** `Watched`, a guest around a guest, writes down each call and checks that neither side
  breaks a rule.
- **`stand_in`.** `StandInGuest` and `StandInHost`, on a GPU that is simulated: nothing is drawn, and time
  is moved by hand.
- **`cases`.** What each side must do, written once. A side takes part by a trait, `HostInCase` or
  `GuestInCase`, then runs every case by one line.

## Entry points

A host asks for what the GPU offers, then checks each draw's answer; this one opens on a GPU that lacks a
name:

```rust
use uwui_hosting::{Guest, Name, TurnedOn};
use uwui_hosting::stand_in::StandInGuest;

let needs = StandInGuest::needs();
let bare = TurnedOn { version: needs.version, names: Vec::new() };
let lacking = needs.turned_on(&bare).expect_err("the GPU offers nothing");
assert_eq!(lacking.names, [Name::DeviceExtension("VK_KHR_image_format_list")]);
```

A real side will run the cases in a test, against a stand-in of the other that knows a real device, which
comes with it:

```rust,ignore
uwui_hosting::contract_cases!(StandInHost<Watched<MyGuest>>, MyGuest);
```

## Changing the contract

- The owner validated it: a change of what a side must do is the owner's to decide.
- The host names one exact commit of uwui, which holds the contract and the guest, so that no version is
  read as a program runs. The compiler tells a change of a type. A change of what a side must *do* comes
  with a case that fails before it.

## Depends on

`uwui-types` alone: the host's clock, and what an image's numbers mean.

## Must not

- Depend on `uwui`, on a binding to Vulkan, or on any other crate. `scripts/check.sh` checks it.
- Hold code of a real side.
- Hold an `unsafe` block: a handle is a number here. Whoever gives one to Vulkan answers for it.

## Tests

`tests/stand_ins.rs` runs every case between the two stand-ins, the calls made inline, then on a task.
What waits for a real side is listed in the documentation of `cases`.
