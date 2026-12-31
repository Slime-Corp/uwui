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

[The rules](../../docs/rules/for-agents.md) say when, on which tasks and with which models; the figures of the last runs are below. The milestone that changes the API mends the answers and the starts that no longer compile, in the same change.

## The first run

At `1d5b0a639b`, on 2026-12-30, before Stage 1 changes how a program is written: what the runs after 1.10, 1.18, 1.25 and 1.32 are compared with. `scripts/agent-bench.py run --agent <agent> --model <model> --effort high --runs 3 --jobs 2 --out <directory>`, once for each model, on an AMD Ryzen 7
7800X3D, Linux 7.4.0. The agents: Claude Code 2.1.358 with Claude Opus 5.6, Codex 0.180.0 with GPT-6.3 Astra, and OpenCode 2.6.7 with DeepSeek V4.1 Flash, the cheaper model.

**Stopped at 111 runs of 180,** by the owner's choice, once Codex had spent its five hours' allowance: DeepSeek made its three runs of each task, Claude Code between one and two, Codex one, and a second of `actions_menu`. A
figure for each run is the median of the runs.

| | DeepSeek V4.1 Flash | Claude Opus 5.6 | GPT-6.3 Astra |
|---|---|---|---|
| Tasks passed | 58 of 60 | 30 of 30 | 21 of 21 |
| Screens / widgets | 18 of 18 / 11 of 12 | 9 of 9 / 6 of 6 | 6 of 6 / 5 of 5 |
| Features / bugs | 14 of 15 / 15 of 15 | 7 of 7 / 8 of 8 | 5 of 5 / 5 of 5 |
| Runs that met an error of the compiler's or uwui's | 31 of 60 | 15 of 30 | 6 of 21 |
| Errors met, for each run, on average | 0.87 | 0.70 | 0.29 |
| Tokens written, for each run | 12,000 | 11,500 | 4,200 |
| Tokens read, new / cached, for each run | 84,000 / 1,325,000 | 102,000 / 788,000 | 43,000 / 523,000 |
| Time, for each run | 1.1 min | 2.1 min | 1.9 min |
| Price, for all the runs | $1.44 | $36.64 at the public price, on a subscription | not told; a subscription's five hours |

The five tasks that DeepSeek does again after 1.10, 1.18 and 1.25, `contacts`, `task_board`, `tag_field`, `sort_songs` and `full_order`, from the same runs: 14 of 15 passed, 10 of 15 met an error, 18 errors in all, 17,800 tokens
written for each run at the median, $0.43 in all.

- **The two runs that failed.** `tag_field`: the field emptied by its build alone kept the comma typed, a trap that [the debt](../../docs/debt.md) holds. `confirm_delete`: a dialog named `Photo.png?` where the brief says `Delete Photo.png?`.
- **What the agents met most,** rows of the report that tell one thing put together: a text that the test looks for and that nothing shows, 22 runs; a name that uwui does not have, or not there (E0599 and E0432), 14, among them `uwui_testing`, which the project does not name, in 3,
  and `Dimension::Percent`; an element that `find` does not find, 8; mismatched types, 6; a text still there that should have gone, 5.
- **A hidden test was wrong,** and is mended at `21d17efc49`: it failed a right `undo` of Claude Code's, whose button is greyed by its action. That run counts here as passed, judged again. So were the other programs of the nine tasks whose tests
  changed, with the same verdicts, but 12 of several files, of which one alone was kept; those had passed.
- **What it does not say.** The three runs of a task tell large differences alone, and Claude Code's and Codex's are fewer. The times were taken while the three benches shared the machine. Codex asked for a host besides its model's service, `ab.chatgpt.com`,
  in each of its runs, and was refused it: whether it does otherwise with it is not known.

## After 1.10

On the core as 1.10 left it, `3b8176e6a1`, on 2026-12-31: DeepSeek V4.1 Flash again, OpenCode 2.6.7, the effort `high`, three runs of each of the five tasks. It was reached by DeepSeek's own API, `deepseek/deepseek-flash`, its version of 17 October;
by which service the first run reached it was not noted, nor which version.

| The same five tasks | Before Stage 1 | After 1.10 |
|---|---|---|
| Runs passed | 14 of 15 | 13 of 15 |
| Runs that met an error | 10 of 15 | 12 of 15 |
| Errors met, in all | 18 | 17 |
| Tokens written, for each run, at the median | 17,800 | 20,700 |
| Price, in all | $0.43 | $0.48 |

- **No difference that so few runs can show,** for better or worse. Seven of the 15 programs use signals, the others build again as before; none uses a task nor a widget written on the contract, of which the bench says nothing.
- **The two runs that failed** are both `tag_field`, by the trap of the first one: the field emptied by what the program gives it, empty before as after, keeps the comma typed. Of the six runs of this task, three fell into it, one of them by a signal set to the text that it had.
- **What it met most,** grouped as in the first run: a name that uwui does not have, or not there (E0599 and E0432), 4 runs, `Dimension::Percent` and `uwui_testing` among them again; a text that the test looks for and that nothing shows, 4; a text still
  there that should have gone, 4.
- **The times are not compared:** these runs had two cores of a machine that worked for others, one run at a time.
