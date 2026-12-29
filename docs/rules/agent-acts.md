# What an agent's act may do beside a person

Concerns: `crates/uwui/src/agents.rs`, `crates/uwui/src/agents`, `crates/uwui/src/tree/person.rs`

What the interface refuses an *agent*, an AI that works through tools and that the person [let in](agent-rights.md), so that it never
answers in their place nor takes away what they are doing. In doubt, it may do less. The interface refuses, not each program, since one
would forget. A screen reader acts for the person: nothing refused to an agent is refused to it, and what holds for a person's press holds
for its own.

## Who did it

- **Each action carries its author** (`Origin`): the person, or the agent of a session. A program passes it on to what it records.
- **What a program does to its interface for an agent, it does within `Ui::as_origin`:** a dialog opened, a focus given, the palette
  shown. Else the interface takes it for the person's, and most rules below do not hold. Nothing catches one forgotten. Checked by
  `an_agent_sets_nothing_through_the_program_s_own_calls`.

## What is the person's alone

- **An element that asks something of the person is guarded** (`Element::guarded`): a change that an agent proposes, to keep or to refuse.
  No agent presses, sets, focuses or drops there, nor in what the element holds, nor in the layers that open from it; nor does it move the
  person's focus away. It still reads them. Checked by `no_agent_answers_it` and `crates/uwui/src/tree/guarded_layer_tests.rs`.
- **The person's own press waits a moment there** (`PERSON_ROOT_DELAY`), each time that the element shows, moves, is uncovered or asks
  something else, and as its window takes the focus: a click or a key meant for something else answers nothing. Nor does a press begun too
  early, or a key held. Checked by `it_waits_again_once_it_asks_another_answer_moves_or_shows_again` and
  `a_press_begun_too_early_answers_nothing_when_let_go`.
- **The program gives another `answer` number whenever a press would mean something else.** uwui cannot see it: a proposal replaced by
  another would be kept unread.
- **What runs an action of the person's is guarded alike,** without a word from the program ([declared actions](actions.md)). A program
  built without the feature `agents` guards none of these: the wait would only slow the person down. Checked by
  `an_agent_presses_no_button_whose_action_asks_the_person`.
- **Nor does an agent go round a guard by an action's name.** While a guarded element that runs it shows, the action is refused to agents.
  Better, declare it the person's. Checked by `an_action_that_a_guarded_element_runs_is_not_run_by_its_name`.
- **While the person is asked whether an agent may enter,** none acts on that window (`Ui::asks_person`); a host may refuse it on all. The
  prompt itself, [no agent sees](agent-rights.md); a [secret](fields.md), none reads nor sets.

## The person's next key

- **The focus remembers who gave it,** since an agent could put a button under the key that the person is about to press. Where an agent
  gave it, neither Enter nor a chord that this focus alone brings runs what asks the person; a click, or a focus that they give again,
  does. Refused: judging it only as it is given, since an agent focused a harmless row of the palette, then searched until that row held the
  person's action. Checked by `an_agent_puts_no_action_of_the_person_s_under_the_person_s_next_key` and
  `a_row_of_the_palette_that_an_agent_focused_then_searched_under_runs_nothing_of_the_person_s`.
- **In a palette that an agent opened or searched,** Enter runs no action that asks the person; a press of the row does. Checked by
  `what_an_agent_searched_in_the_palette_the_person_s_enter_runs_only_if_the_agent_may`.
- **An agent replaces no palette that the person opened.** Checked by `an_agent_leaves_the_palette_that_the_person_opened`.
- **A layer opened for an agent takes the focus as any other,** in the agent's name, but not from what is the person's alone. Checked by
  `a_menu_opened_for_an_agent_leaves_the_focus_on_what_is_the_person_s`.

## While the person types

- **In a window where the person is typing, an agent only scrolls.** *Typing* is a field whose text is not committed yet, or an input
  method composing there (`Ui::typing_in`), or a [secret](fields.md)'s as soon as the person or the program gave it the
  focus, still empty: an agent that moved the focus would read the password typed next in the field beside. The focus that an agent gave a
  secret is the agent's to move on, or it would lock itself out of the window. Any other act could replace that text, or send the next keys elsewhere. What a program opens
  for an agent takes no focus from that field either.
- **By name, it runs only what does not work on the window** (`Declaration::in_the_window`): a save goes on, a panel moved is refused. A
  program whose other actions would take the field away refuses them itself, by `Ui::typing_in`. Checked by
  `an_agent_takes_no_focus_from_a_field_that_the_person_is_typing_in`, `an_agent_takes_no_focus_from_a_secret_field_still_empty` and
  `an_agent_moves_on_from_a_secret_field_that_it_gave_the_focus`.

## What the program judges

- **Whether an agent knew what it changed** is not the interface's to say. The engine's editor, for one, refuses it [a change of what it
  has not read](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/rules/engine/editor-core.md).

## Not built yet

uwui's [Stage 1](stages.md) replaces who acts by *what caused it*, since signals put a gap between an act and its effect: an agent's press
sets a signal, and a dialog opens a frame later. Until then the rules above hold. The reasons, and what was tried, are in
[ADR-0403](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0403-every-change-to-an-interface-carries-who-caused-it-what-an-agent-may-do.md).

- **Each change has a cause:** the person, the program itself, or an agent. What runs takes the least trusted cause of what was written
  since anything last ran.
- **A value stays an agent's until someone else writes it** (owner). Refused: a call by which a program takes such a value as its own.
- **What an agent caused takes no focus.** In a palette, the row alone counts (owner): Enter is the person's if the active row is the one
  that they saw after their last key.
- **A widget says itself that a text is not committed.** One that takes characters and says nothing keeps agents out for a few seconds
  after each. Until then only fields do.
- **By name, an agent runs nothing while the person types, unless the action's declaration says that it may** (owner), a word of its own beside
  `for_agents`, which 1.16 names: a save says it, what archives or closes does not. An action that has this word and `in_the_window` is refused.
  Refused: every action open to agents, as today, where one could close what the person is writing; and none at all, where even a save waits.
- **For these actions, typing ends a few seconds after the last key** (owner), five at first, to be tried: half a sentence left in a message
  would else keep agents out all night. The text not committed stays protected after it: no agent changes it nor takes its field away.
  The refusal says why, and an agent may wait for the end of the typing rather than ask again.
- **An agent acts on what it read:** each answer carries a mark, which the request gives back; if the element changed since, the act is
  refused. This comes [beside Pluto](../ROADMAP.md#beside-pluto-what-stage-1-left).
- **Two holes are accepted** (owner), so that most dialogs still take the focus: a view that the person opens on an agent's older text may
  open a dialog that takes it; and one line that the person ticks in an agent's list makes the whole list theirs.
- **A kit of tests for the author of any widget** tries each rule by each way in, by an agent and by the person.

## See also

- [What agents see of an interface](agent-interface.md)
- [Layers](layers.md) and [input](input.md)
