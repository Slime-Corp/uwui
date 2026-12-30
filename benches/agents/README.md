# The bench of the agents that write with uwui

Twenty tasks that an agent does with uwui alone, and hidden tests that judge what it wrote. It says whether a change of
the API, of the documentation or of the errors has agents write better programs or worse ones. It is a bench of uwui,
not of the models: with three runs of a task, it shows large differences alone.

```sh
nix develop
scripts/agent-bench.py check [<task>...]        # the hidden tests, judged; scripts/check.sh runs it
scripts/agent-bench.py run --agent claude --model <model> --effort high --runs 3 --jobs 2 --out <directory> [<task>...]
scripts/agent-bench.py report <directory>       # the figures of these runs, in Markdown
```

`run` spends the subscription or the credit of who starts it. A run whose figures are in `<directory>` already is not
made again, so that a bench that a limit stopped goes on where it was.

## The tasks

| Kind | What it asks | Tasks |
|---|---|---|
| `screen` | A program from a brief | `contacts`, `shopping_list`, `sign_up`, `sound_settings`, `split_the_bill`, `task_board` |
| `widget` | A widget that uwui does not have, and a program that shows it | `actions_menu`, `pager`, `star_rating`, `tag_field` |
| `feature` | More from a program that works | `close_unsaved`, `confirm_delete`, `sort_songs`, `total_window`, `undo` |
| `bug` | The cause of what a person reports, where nothing fails nor warns | `dead_buttons`, `full_order`, `silent_load`, `stale_total`, `wrong_section` |

Each is a directory of [`tasks`](tasks):

- `brief.md`, after [the one that all share](project/brief.md): all that the agent is told;
- `start.rs`, for a feature or a bug: the program that it starts from;
- `hidden.rs`: the tests, which find an element by its role and its name and use it as a person does. They name no function of
  uwui but those of a program's tests, so that a change of its API does not change them;
- `answer.rs`: a program that passes them, and that makes, asked by its name, each mistake that the tests are there to see;
- `task.toml`: the tests that each mistake fails, those that hold on what the agent starts from, and those of the first screen.

`check` runs the tests on the answer, on each of its mistakes and on the start. It refuses a mistake that no test sees,
and a hidden test that nothing fails, which would judge nothing. That it fails where what is asked is not there yet proves
nothing either, since any test does: each is failed by a mistake, but those of what shows at first, which `task.toml` names.

The tests see what a person reads and does through roles, names and texts: not how it looks, nor a drag.

## A run

An agent works in a sandbox ([`scripts/agent_sandbox.py`](../../scripts/agent_sandbox.py)): its project, uwui's source as its
crates ship it, the development shell's tools and the crates that the project builds from. It sees neither the hidden
tests, nor this repository, nor the machine's files. It reaches its model's service and no other host, but the one that
OpenCode reads the list of models from as it starts. Its own tools for the web, those of the person's account, and the one that
starts other agents, whose tokens would not all be told, are turned off. The report of the runs names the hosts that were asked
for besides. It has 30 minutes and 12 GB of memory.

It signs in as the person who starts the bench, by a copy of what the agent's own program keeps, less what
renews it. The copy lies in memory for the time of the run, where the agent can read it, as it can on any machine.

Then the files that it was to leave as they are come back, the hidden tests are laid beside its program, and they run in the
sandbox without a network. A run succeeds where all of them pass. Its figures say besides what it spent, how long it
took, and the traps that it met: what the compiler and uwui's own errors told it. The transcripts and the programs stay with
the figures, in `<directory>`, out of the repository.

A run cut at 30 minutes counts as it stands, and is told apart. One whose model's service refused it, no longer
answered at the end, or fell silent for the last ten minutes, counts for nothing and stops the bench: the same command, given
again, goes on, as long as no commit changed uwui, the tasks, the tools, or how a run is made and judged.

## When it runs

[The rules](../../docs/rules/for-agents.md) say when, on which tasks and with which models; [the figures](../../docs/measurements.md) are with
uwui's others. The milestone that changes the API mends the answers and the starts that no longer compile, in the same change.
