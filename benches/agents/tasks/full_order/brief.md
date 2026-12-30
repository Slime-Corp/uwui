# Four toppings checked, three ordered

`src/program.rs` holds a pizza to order, of three toppings at most. A person reports:

> I had three toppings, and checked a fourth. The status still said `Toppings: 3 of 3`, which is right, but the box of
> the fourth stayed checked, so I thought that I would have it.

Find the cause and mend it: a press on a fourth box leaves it unchecked, as it was, and the box can still be pressed.
The program has no other fault to look for, and all else that it does stays as it is.
