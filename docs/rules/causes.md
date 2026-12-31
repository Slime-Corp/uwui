# Who caused a change

Concerns: `crates/uwui/src/signals/graph/cause.rs`, `crates/uwui/src/signals`, `crates/uwui/src/tasks`, `crates/uwui/src/tree/person.rs`, `crates/uwui/src/tree/live.rs`

Signals and tasks put a gap between an act and its effect: an agent's press sets a signal, and a dialog opens a frame later, under the person's next Enter. So each change carries who caused it, by which the
interface holds an agent to [what it may do](agent-acts.md). The tests named are in `crates/uwui/tests/causes`. Why, and what was tried:
[ADR-0403](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0403-every-change-to-an-interface-carries-who-caused-it-what-an-agent-may-do.md).

## The rules

- **Each change has a cause** (`Origin`): the person, the program of itself, or the agent of a session, from the most trusted to the least. Signals, memos, tasks and uwui's channels
  carry it without a word from the program. `signals::cause` tells it. Checked by
  `a_dialog_that_an_agent_opened_takes_no_focus_whatever_woke_it` and, on programs drawn at random, `programs_drawn_at_random_never_take_an_agent_s_hand_for_another_s`.
- **What runs takes the least trusted cause of all that was written since anything last ran.** Refused: that of what it read alone, since what reads a source for the first time followed no change of it. What
  waits runs before another acts. What the person did on an agent's older value is theirs by any way, a message, a memo: `what_the_person_does_with_an_agent_s_old_text_is_theirs_by_each_way`.
- **A task keeps the cause that started it, or a less trusted one that it met:** a value, a message, the end of a channel. So a loop of the program's that reads an agent's older value to answer the person is the agent's from then on; by `Receiver::each`, what they asked is
  theirs there too, whoever started the loop. Checked by `a_loop_answers_the_person_on_an_agent_s_old_value_as_theirs_by_each` and `the_loop_of_a_page_answers_the_person_as_theirs_whoever_opened_it`. What the person started is the program's once they type again, or the agent's whose value it had read: it takes the focus from no one.
- **What the person asked holds for what was there then.** What an agent writes while a task of theirs goes on is the agent's to that task, and to all that it starts, wakes and sends, which began as it did. Refused: a beginning anew for
  each, by which a timer that starts a task at each tick answered an agent as the person. Checked by `what_an_agent_wrote_since_the_person_s_task_began_is_the_agent_s_one_step_on_too`.
  What two of their tasks wake runs for each apart where an agent wrote between their beginnings, else a clock that the person started would make all that they ask later an agent's. Checked by
  `what_two_tasks_of_the_person_s_wake_runs_once_unless_an_agent_wrote_between`.
- **The end of a channel is an act,** of who let the last sender go, or the receiver, at the moment that it comes, however old the work that held them. Room made in a full one is not: `limit_the_room_that_an_agent_makes_in_a_channel_is_not_the_agent_s`.
  Checked by `a_channel_that_an_agent_ends_wakes_its_task_in_the_agent_s_name`.
- **The host's own code, which nothing runs, answers what it heard:** the actions that it last took, with all that was written since it took others, until any window of the thread was drawn twice: a host that answers later does so within `Ui::as_origin`. Else an agent's act that draws nothing
  would hold what the person does an hour later. Checked by `what_the_person_does_after_an_agent_s_silent_act_is_answered_as_theirs` and `what_the_host_heard_holds_until_the_same_window_is_drawn_twice`.
  What it opens or focuses unasked, it does for the person, even over a field that they type in, unless it says otherwise by `Ui::as_origin`: `what_a_host_s_plain_code_does_unasked_it_does_for_the_person`.
- **Of two interfaces on one thread, each takes the cause that the other runs under.** The host's own code answers what it heard in any of them. Their moments do not compare: a task of the person's in one takes any value of an agent's in the other as the agent's. Checked by
  `what_an_agent_does_to_another_interface_is_the_agent_s_there` and `what_the_host_does_to_another_interface_in_answer_to_an_agent_is_the_agent_s`.
- **A value stays an agent's until someone else writes it** (owner). What the program does of itself on it, however long after, is the agent's; what the person does with it is theirs. Changed in place, it keeps the
  least trusted of the two; each entry of a `SignalList` has its own. Refused: a call by which a program takes such a value as its own.
- **Two holes are accepted** (owner), so that most dialogs still take the focus: a view that the person opens on an agent's older text may open a dialog that takes it; and one line that the person ticks in an agent's
  whole value makes it all theirs. So are two costs: a task that read an agent's value stays the agent's, and so is what the program copies in a frame where an agent wrote something else. Each has its test, `limit_…`.
- **What was made while an agent showed a page stays the agent's** (owner) for what the program does there of itself: its own notice, an hour later, takes no focus. The person who shows the page again makes theirs what is built there from then on; the effects made before keep their maker. Tests:
  `limit_what_a_page_that_an_agent_showed_does_of_itself_is_the_agent_s` and `a_page_that_an_agent_showed_first_is_the_person_s_once_they_show_it_again`.
- **What a frame does of itself follows the agent that made it do so:** a layer that closes as its opener goes is dismissed by the agent that took the opener away; what the program does of a field that an agent
  disabled comes of the agent; so do the rows that a list then shows, where an agent changed something, a text too, in the same root since the last frame; so does each step of a section that it folds; so do the press and the focus that it takes from a [widget on the contract](behaviour.md#input-and-who-acts), and what that widget does, frames later and in another window, of a box that the agent changed. Refused: the person, for whom a frame acts otherwise. Checked by `a_layer_closed_as_its_opener_goes_is_dismissed_by_who_had_it_go`, `rows_that_an_agent_s_act_shows_are_the_agent_s`, `what_an_agent_shortens_above_a_list_shows_its_rows_as_the_agent_s`, `a_section_that_an_agent_folds_leaves_its_field_because_of_it` and
  `a_field_that_an_agent_s_task_disables_opens_nothing_under_the_person_s_key`.
- **What leaves the interface loses its cause:** a store of the program's, a thread of its own. The program keeps `signals::cause` with it, and does what comes back within `Ui::as_origin`; else it passes for the
  program's. Within an agent's act, `as_origin` makes nothing the person's. Checked by `a_handler_passes_no_agent_s_press_on_as_the_person_s`.

## See also

- [What an agent's act may do beside a person](agent-acts.md)
- [Signals](state.md) and [tasks](tasks.md)
