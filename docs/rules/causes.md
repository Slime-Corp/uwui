# Who caused a change

Concerns: `crates/uwui/src/signals/graph/cause.rs`, `crates/uwui/src/signals`, `crates/uwui/src/tasks`, `crates/uwui/src/tree/person.rs`, `crates/uwui/src/tree/live.rs`

Signals and tasks put a gap between an act and its effect: an agent's press sets a signal, and a dialog opens a frame later, under the person's next Enter. So each change carries who caused it, by which the
interface holds an agent to [what it may do](agent-acts.md). The tests named are in `crates/uwui/tests/causes.rs`. Why, and what was tried:
[ADR-0403](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0403-every-change-to-an-interface-carries-who-caused-it-what-an-agent-may-do.md).

## The rules

- **Each change has a cause** (`Origin`): the person, the program of itself, or the agent of a session, from the most trusted to the least. Signals, memos, tasks and uwui's channels
  carry it without a word from the program. `signals::cause` tells it. Checked by
  `a_dialog_that_an_agent_opened_takes_no_focus_whatever_woke_it` and, on programs drawn at random, `programs_drawn_at_random_never_take_an_agent_s_hand_for_another_s`.
- **What runs takes the least trusted cause of all that was written since anything last ran.** Refused: that of what it read alone, since what reads a source for the first time followed no change of it. What
  waits runs before another acts. The program's own code outside any act, what a host builds, takes the least trusted of what it heard since the last frame.
- **A task keeps the cause that started it, or a less trusted one that it met:** a value, a message. What the person started is the program's once they type again: it takes the focus from no one.
- **A value stays an agent's until someone else writes it** (owner). What the program does of itself on it, however long after, is the agent's; what the person does with it is theirs. Changed in place, it keeps the
  least trusted of the two; each entry of a `SignalList` has its own. Refused: a call by which a program takes such a value as its own.
- **Two holes are accepted** (owner), so that most dialogs still take the focus: a view that the person opens on an agent's older text may open a dialog that takes it; and one line that the person ticks in an agent's
  whole value makes it all theirs. So are two costs: a task that read an agent's value stays the agent's, and so is what the program copies in a frame where an agent wrote something else. Each has its test, `limit_…`.
- **What leaves the interface loses its cause:** a store of the program's, a thread of its own. The program keeps `signals::cause` with it, and does what comes back within `Ui::as_origin`; else it passes for the
  program's. Within an agent's act, `as_origin` makes nothing the person's. Checked by `a_handler_passes_no_agent_s_press_on_as_the_person_s`.

## See also

- [What an agent's act may do beside a person](agent-acts.md)
- [Signals](state.md) and [tasks](tasks.md)
