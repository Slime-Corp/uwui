# Actions declared once

Concerns: `crates/uwui-testing/src/lib.rs`, `crates/uwui/src/declaration.rs`, `crates/uwui/src/action.rs`, `crates/uwui/src/agents/actions.rs`, `crates/uwui-agent/src/actions.rs`, `crates/uwui-mcp/src/actions.rs`

An *action* is something that a program can do and that has a name, `file.save`. How a program declares one, and who runs it.

## Declaring

- **One declaration for each action,** in uwui's core. Menus, shortcuts, the palette of commands, notifications and agents all read it.
  Refused: a second model of commands for agents.
- **The declaration is in every build, behind no feature.** Only answering agents is behind a feature, `uwui-desktop`'s `agents`, which each
  application turns on or not: [who lets an agent in](agent-rights.md).
- **The person's by default** (`Asks::Person`): an agent runs an action only if its declaration says `for_agents`. Refused: the contrary,
  since a payment, or the door to agents itself, would be open wherever a program forgot a word. Checked by
  `an_action_is_the_person_s_until_it_says_it_is_for_agents`.
- **One set, the same at each run of a version,** the answer of one public function that takes nothing: a system lists a program's actions
  without running it. Refused: a set built from what is open. What cannot run now is said otherwise, below.
- **A name never comes back for another action,** in a later version either: shortcuts, layouts and agents keep names. No test holds this
  rule, nor the one before.
- **A set that contradicts itself is refused as the program starts** (`DeclarationError`): a name given twice, two undos, an action for
  agents without a description. A component that the program holds adds its own (`Actions::with`), under the same check. Checked by
  `a_set_that_contradicts_itself_is_refused` and `a_set_takes_a_component_s_after_its_own_and_refuses_a_name_of_both`.
- **Parameters are of few kinds** (`ParameterKind`), **and a call gives every one:** no system gives a default to rely on. Refused: a JSON
  Schema as the declaration, whose values the program would check again. uwui writes one for agents from it.
- **What a button of the mouse does while it is held is a *gesture*, not an action** (`Ui::set_gestures`): it is read as it lasts, and no
  agent runs it.

## Running

- **Only `Actions::call` makes a `Call`,** the name with its arguments. A name that nothing declares, or an argument missing, unknown or
  of another kind, never becomes one, so that the program has no other check to write. Checked by
  `a_call_that_its_declaration_does_not_take_is_refused_saying_why`.
- **The program runs it.** Whatever asked, it reads `ActionKind::Run`, with the call and its author, in the same queue as the rest. What
  the interface's set does not declare never reaches that queue. Checked by
  `a_press_runs_the_action_that_an_element_names_and_the_palette_lists_those_without_parameters`.
- **An element names its action** (`Element::runs`) rather than have its press matched by hand: it is then greyed and guarded with it.
  `Ui::menu_item_for` also takes the action's label and its chord.
- **A table of shortcuts that names no declared action is refused at its line,** as is one that names an action with parameters, which a
  key cannot give; the shortcuts before stay. So a program gives its actions before its shortcuts. Checked by
  `a_table_is_refused_at_its_line_for_each_thing_wrong_on_any_platform` and
  `a_keys_chord_gives_an_action_that_the_program_declares_without_parameters`.
- **One rule says who may run what** (`Actions::allowed`): the interface, an agent's call and a program without an interface all ask it,
  as must any new way to run an action.
- **An action on what the window shows says so** (`Declaration::in_the_window`), and a run without a window refuses it. Refused: an
  interface built unseen for it, whose effects nobody would see.

- **What no agent may run is listed by the tests,** so that a program sees what it forgot to open: `Tested::actions_kept_from_agents`, which its own test holds to the
  actions that it means to keep, and the report of a test that fails. Refused: a failure for each, since keeping one is a choice. Checked by
  `the_actions_that_no_agent_may_run_are_listed`.

## Undo, and what cannot run now

- **Undo and the history are the program's.** The declaration only names the action that undoes and the one that redoes; running them is
  running any other. uwui keeps no history but [a field's typing](fields.md). Refused: a history in uwui, which would model each program's
  changes, and a trait of undo, which nothing in uwui would call.
- **What cannot run now is greyed, not refused to the person.** The program says so, and why (`Ui::set_unavailable`). A key still reaches
  it, and it judges: what the interface was told is a frame old, and would lose an undo pressed right after a change. Checked by
  `an_action_that_cannot_run_greys_what_runs_it_and_refuses_no_key`.
- **An agent is refused it,** with the reason that the program gave: it can ask again. Checked by
  `a_run_reaches_the_program_as_the_agent_s_with_its_arguments_and_its_window`.

## What agents get

- **A family of messages of their own, `actions`:** one lists, one runs, for every program alike ([two tools](mcp.md) of the MCP server).
  The list gives the person's actions too, marked as such, so that an agent can ask the person. Checked by
  `every_action_is_listed_with_whom_it_asks_and_why_it_cannot_run`.
- **A refusal says why, and never repeats a value,** since agents read logs. It is `Fault::REFUSED`, never `NOT_ALLOWED`,
  which would send the agent to ask the person for more rights in vain. A log names the action, not its arguments. Checked by
  `a_call_is_refused_saying_why_and_never_what_it_was_given`.
- **The answer says how far the action went:** `DONE`, `STARTED`, or `GIVEN` where it only joined the interface's queue. A program that
  can say more answers by itself, through the same checks (`read`, then `barred` where it has an interface).
- **What a declared action may do beside a person** is on [another page](agent-acts.md).

The systems that the declaration was read against are in
[ADR-0382](https://github.com/Slime-Corp/SlimeEngine/blob/main/docs/adr/0382-the-declared-action-its-names-text-and-typed-parameters-asked-of-the-person-by-default.md).

## Not built yet

- **An element declares actions of its own,** a surface first, with uwui's [Stage 1](stages.md). Until then an element's actions are [its
  kind's](widgets.md), and what a program draws itself is reached by its declared actions.
- **A label and a description become [messages to translate](messages.md)** as the kinds that show them move. Until then they are plain text, in one
  language.
- **The systems' own agents reach the actions,** by an adapter to Android's AppFunctions, Apple's App Intents or Windows' registry. None
  is written, nor has a milestone. The declaration holds what each asks, so that an adapter never changes it.

## See also

- [Input](input.md): the tables of shortcuts
- [Screens in files](screens.md): an element that names an action
