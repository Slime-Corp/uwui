#!/usr/bin/env python3
"""The bench of the agents that write with uwui: judges its hidden tests, runs its tasks, gives its figures.

    scripts/agent-bench.py check [<task>...]
    scripts/agent-bench.py run --agent claude|codex|opencode --model <model> [--effort <effort>]
                               [--runs <n>] [--jobs <n>] --out <directory> [<task>...]
    scripts/agent-bench.py report <directory>

`check` runs each task's hidden tests on its answer, which passes them, then on each of the answer's own
mistakes and on what the agent starts from, which fail those that `task.toml` names. scripts/check.sh runs it.
`run` spends the subscription or the credit of who runs it. benches/agents/README.md says what each does.
Run both in the development shell, on Linux.
"""

import argparse
import concurrent.futures
import json
import os
import re
import statistics
import subprocess
import sys
import tomllib
from collections import Counter, defaultdict
from pathlib import Path

from agent_runs import AGENTS, HIDDEN, Bench, Refused, run_all, verdicts

ROOT = Path(__file__).resolve().parent.parent
BENCH = ROOT / "benches/agents"
WORK = ROOT / "target/agent-bench"
TASKS = BENCH / "tasks"
KINDS = ["screen", "widget", "feature", "bug"]
FAULT = re.compile(r'\bfault\(\s*"([^"]+)"\s*\)')


def names(asked):
    """The tasks `asked`, or all of them, in order."""
    there = sorted(path.parent.name for path in TASKS.glob("*/task.toml"))
    unknown = sorted(set(asked) - set(there))
    if unknown:
        raise Refused(f"no such task: {', '.join(unknown)}")
    return [name for name in there if not asked or name in asked]


def read(name):
    """What `task.toml` says of the task `name`."""
    return tomllib.loads((TASKS / name / "task.toml").read_text())


# Judging the hidden tests.


def judge(binary, name, environment):
    """The hidden tests of the task `name` run with `environment` besides: their verdicts."""
    own = {key: value for key, value in os.environ.items() if not key.startswith("AGENT_BENCH_")}
    # A test that fails draws its windows: on the processor, as scripts/check.sh has all of them drawn.
    own["VK_DRIVER_FILES"] = os.environ["SLIME_LAVAPIPE_ICD"]
    # One at a time, or a test's failure would be written in the middle of another's line.
    command = [binary, f"{name}::hidden::", "--test-threads=1"]
    try:
        done = subprocess.run(command, env=own | environment, capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        raise Refused(f"{name}: its tests did not end within five minutes, with {environment}") from None
    return verdicts(done.stdout)


def wrong_with(name, task, source, shared, run):
    """What is wrong with the task `name`, of the table `task`, the answer `source` and what the answers `shared`.

    `run` gives the verdicts of its hidden tests in an environment.
    """
    wrong = []
    good = run({})
    if not good:
        return [f"{name}: no hidden test"]
    wrong += [f"{name}: its answer fails {test}" for test, passed in good.items() if not passed]
    told, made = task.get("faults", {}), set(FAULT.findall(source))
    # The answers share some mistakes, which each task has fail its tests or not.
    never = told.keys() - made - set(FAULT.findall(shared))
    wrong += [f"{name}: the answer never makes the mistake {fault!r}" for fault in sorted(never)]
    wrong += [f"{name}: task.toml does not say what {fault!r} fails" for fault in sorted(made - told.keys())]
    # What shows at first, which no mistake but its absence fails.
    seen = set(task.get("first_screen", []))
    runs = [({"AGENT_BENCH_FAULT": fault}, repr(fault), tests) for fault, tests in told.items()]
    runs.append(({"AGENT_BENCH_PROGRAM": "start"}, "what the agent starts from", None))
    for environment, what, expected in runs:
        failed = {test for test, passed in run(environment).items() if not passed}
        if expected is None:
            # A feature's tests of what was there already, which its agent must keep, pass from the start.
            expected = good.keys() - set(task.get("holds_at_start", []))
        # Where what is asked is not there at all, a test that no more than finds an element fails too: that
        # proves nothing of it. The start of a bug is itself a mistake.
        if task["kind"] == "bug" or "AGENT_BENCH_FAULT" in environment:
            seen |= failed
        if failed != set(expected) or not failed:
            wrong.append(f"{name}: {what} fails {sorted(failed)}, where task.toml says {sorted(expected)}")
    if task.get("holds_at_start"):
        # They see that it is there, at least.
        seen |= {test for test, passed in run({"AGENT_BENCH_PROGRAM": "empty"}).items() if not passed}
    wrong += [f"{name}: nothing here fails {test}" for test in sorted(good.keys() - seen)]
    return wrong


def built():
    """The binary that holds every answer and its hidden tests, built."""
    command = ["cargo", "test", "--locked", "--no-run", "--message-format=json-render-diagnostics", "-p", "uwui-agent-bench"]
    done = subprocess.run([*command, "--test", "tasks"], cwd=ROOT, stdout=subprocess.PIPE, text=True)
    if done.returncode:
        raise Refused("the answers and their hidden tests do not build")
    for line in done.stdout.splitlines():
        message = json.loads(line)
        if message.get("executable") and message["target"]["name"] == "tasks":
            return message["executable"]
    raise Refused("cargo named no binary of the tasks")


def check(asked):
    binary = built()
    shared = (TASKS / "common.rs").read_text()

    def one(name):
        there = HIDDEN.findall((TASKS / name / "hidden.rs").read_text())
        source = "".join(path.read_text() for path in sorted((TASKS / name).glob("answer*.rs")))

        def run(environment):
            told = judge(binary, name, environment)
            # One whose verdict is not read would pass for one that failed, in every run of an agent.
            if sorted(told) != sorted(there):
                raise Refused(f"{name}: the harness tells {sorted(told)}, where hidden.rs has {sorted(there)}")
            return told

        return wrong_with(name, read(name), source, shared, run)

    tasks = names(asked)
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("CARGO_BUILD_JOBS", os.cpu_count()))) as pool:
        wrong = [line for lines in pool.map(one, tasks) for line in lines]
    for line in wrong:
        print(line)
    if wrong:
        return 1
    print(f"{len(tasks)} tasks: each answer passes its hidden tests, each of its mistakes fails them")
    return 0


# The figures.


def middle(values):
    """The median of `values`, or none."""
    values = [each for each in values if each is not None]
    return statistics.median(values) if values else None


def shown(value, unit=1, digits=0):
    return "—" if value is None else f"{value / unit:.{digits}f}"


def table(head, rows):
    """A table in Markdown."""
    lines = [head, ["---"] * len(head), *rows]
    return "\n".join(f"| {' | '.join(map(str, line))} |" for line in lines)


def sort_of(mistake):
    """What `mistake` has in common with those that name other things.

    It is the compiler's code, `error` for all those without one, or uwui's fix up to its first colon.
    """
    if mistake.startswith("fix: "):
        return "fix: " + mistake.removeprefix("fix: ").partition(": ")[0]
    return mistake.partition(": ")[0]


def figures(runs, kinds):
    """The report on `runs`, whose tasks are of `kinds`, in Markdown."""
    by_model = defaultdict(list)
    for run in runs:
        by_model[f"{run['model']}, {run['effort']}" if run["effort"] else run["model"]].append(run)
    models = sorted(by_model)

    def success(some):
        won = sum(all(run["tests"].values()) for run in some)
        return f"{won} of {len(some)}" if some else "—"

    def spent(some, what):
        return middle([run["spent"][what] if run["spent"] else None for run in some])

    whole = []
    for model in models:
        some = by_model[model]
        tests = [passed for run in some for passed in run["tests"].values()]
        whole.append([
            model, success(some),
            *(success([run for run in some if kinds[run["task"]] == kind]) for kind in KINDS),
            f"{100 * sum(tests) / len(tests):.0f} %",
            shown(spent(some, "output"), 1000, 1), shown(spent(some, "input"), 1000), shown(spent(some, "cached"), 1000),
            shown(spent(some, "dollars"), digits=2), shown(middle([run["seconds"] for run in some]), 60, 1),
            f"{sum(bool(run['mistakes']) for run in some)} of {len(some)}",
            f"{statistics.mean(len(run['mistakes']) for run in some):.2f}", sum(run["late"] for run in some),
        ])
    head = ["Model", "Tasks passed", *(f"{kind.capitalize()}s" for kind in KINDS), "Hidden tests passed"]
    head += ["Output, thousands", "Input", "Cached input", "Dollars", "Minutes", "Runs that met an error", "Errors met a run", "Cut at the limit"]
    parts = ["A figure of a run is the median of the runs, but the errors met, their mean. One cut at the limit of time tells no tokens, but with OpenCode, which tells them as it goes.", table(head, whole)]
    tasks = sorted({run["task"] for run in runs}, key=lambda task: (KINDS.index(kinds[task]), task))
    rows = [[task, kinds[task], *(success([run for run in by_model[model] if run["task"] == task]) for model in models)] for task in tasks]
    parts.append(table(["Task", "Kind", *models], rows))
    failed = Counter((run["task"], test) for run in runs for test, passed in run["tests"].items() if not passed)
    if failed:
        rows = [[count, task, f"`{test}`"] for (task, test), count in failed.most_common(25)]
        parts.append(table(["Runs that fail it", "Task", "Hidden test"], rows))
    # Not sets, whose order would have the same runs give another report.
    met = Counter(sort for run in runs for sort in dict.fromkeys(map(sort_of, run["mistakes"])))
    said = Counter(mistake for run in runs for mistake in dict.fromkeys(run["mistakes"]))
    if met:
        rows = []
        for sort, count in met.most_common():
            of_it = [mistake.replace("|", "\\|") for mistake, _ in said.most_common() if sort_of(mistake) == sort]
            rows.append([count, sort.replace("|", "\\|"), "<br>".join(of_it[:5])])
        parts.append(table(["Runs that met it", "What the compiler or uwui said", "For example"], rows))
    refused = sorted({host for run in runs for host in run["refused_hosts"]})
    if refused:
        parts.append(f"Hosts asked for, and refused: {', '.join(refused)}.")
    return "\n\n".join(parts)


def report(directory):
    runs = [json.loads(path.read_text()) for path in sorted(directory.glob("*.json"))]
    if not runs:
        raise Refused(f"no run in {directory}")
    print(figures(runs, {run["task"]: read(run["task"])["kind"] for run in runs}))
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    checking = commands.add_parser("check", help="judge the hidden tests")
    checking.add_argument("task", nargs="*")
    running = commands.add_parser("run", help="give the tasks to an agent")
    running.add_argument("--agent", required=True, choices=sorted(AGENTS))
    running.add_argument("--model", required=True)
    running.add_argument("--effort")
    running.add_argument("--runs", type=int, default=1)
    running.add_argument("--jobs", type=int, default=1)
    running.add_argument("--out", type=Path, required=True)
    running.add_argument("task", nargs="*")
    reporting = commands.add_parser("report", help="the figures of a directory of runs")
    reporting.add_argument("directory", type=Path)
    given = parser.parse_args()
    if given.command == "check":
        return check(given.task)
    if given.command == "report":
        return report(given.directory)
    bench = Bench(ROOT, WORK, [given.agent])
    run_all(bench, given.agent, given.model, given.effort, names(given.task), given.runs, given.jobs, given.out)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Refused as why:
        sys.exit(f"agent-bench.py: {why}")
