"""The runs of scripts/agent-bench.py: an agent given a task in a sandbox, then judged by its hidden tests."""

import concurrent.futures
import contextlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import threading
import time
from pathlib import Path

from agent_sandbox import HOME, Relay, Sandbox, copy_crates

# How long an agent has, and the building and the running of its hidden tests.
AGENT_SECONDS = 30 * 60
JUDGE_SECONDS = 10 * 60
# What an agent is told to leave as it is, given again before its program is judged.
GIVEN = ("Cargo.toml", "Cargo.lock", "src/lib.rs", "src/main.rs", "src/look.rs", "look")
TEST = re.compile(r"^test (\S+) \.\.\. (ok|FAILED)$", re.MULTILINE)
HIDDEN = re.compile(r"#\[test\]\s+fn (\w+)")
# What the compiler, then uwui, tell of a mistake, at the start of a line: in what a command printed, not in a
# source that the agent read.
COMPILER = re.compile(r"^error(?:\[(E\d+)\])?: (?!could not compile|test failed|aborting)(.*)", re.MULTILINE)
MENDING = re.compile(r"^  fix: (.*)", re.MULTILINE)


class Refused(Exception):
    """What keeps a command from doing what it is asked, for the person to read."""


def verdicts(output):
    """Each test that the harness's `output` tells, by its last name, and whether it passed."""
    return {test.rpartition("::")[2]: verdict == "ok" for test, verdict in TEST.findall(output)}


# The agents. Each has `hosts`, its model's; `home(directory, model)`, which writes there what it signs in with;
# `command(...)`; and `spent(events)`, what its transcript says that the run took.
#
# A run signs in as the person who starts it, by a copy of what the agent's own program keeps, in a directory in
# memory, deleted after. The copy is without what renews it: a run that renewed it would sign the person out.


def secret(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.touch(mode=0o600)
    path.write_text(json.dumps(value))


def kept(path):
    try:
        return json.loads(path.expanduser().read_text())
    except OSError as error:
        raise Refused(f"{path}: {error.strerror}: sign in with the agent's own program first") from None


class Claude:
    program = "claude"
    hosts = {"api.anthropic.com"}
    environment = {
        "CLAUDE_CONFIG_DIR": f"{HOME}/.claude",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        "DISABLE_AUTOUPDATER": "1",
    }

    @staticmethod
    def home(directory, model):
        signed = dict(kept(Path("~/.claude/.credentials.json"))["claudeAiOauth"])
        if signed["expiresAt"] / 1000 < time.time() + AGENT_SECONDS:
            raise Refused("claude's sign-in ends before a run would: use claude once, which renews it")
        signed.pop("refreshToken", None)
        signed.pop("refreshTokenExpiresAt", None)
        secret(directory / ".claude/.credentials.json", {"claudeAiOauth": signed})

    @staticmethod
    def command(program, model, effort, prompt):
        options = ["--output-format", "stream-json", "--verbose", "--dangerously-skip-permissions"]
        options += ["--setting-sources", "", "--strict-mcp-config", "--no-session-persistence"]
        options += ["--disallowedTools", "WebSearch,WebFetch", "--model", model]
        return [program, "-p", *options, *(["--effort", effort] if effort else [])], prompt

    @staticmethod
    def spent(events):
        ends = [each for each in events if each.get("type") == "result"]
        if not ends or ends[-1].get("is_error"):
            return None
        usage = ends[-1]["usage"]
        fresh = usage["input_tokens"] + usage.get("cache_creation_input_tokens", 0)
        return {
            "input": fresh,
            "cached": usage.get("cache_read_input_tokens", 0),
            "output": usage["output_tokens"],
            "dollars": ends[-1].get("total_cost_usd"),
        }


class Codex:
    program = "codex"
    hosts = {"chatgpt.com"}
    environment = {"CODEX_HOME": f"{HOME}/.codex"}

    @staticmethod
    def home(directory, model):
        signed = kept(Path("~/.codex/auth.json"))
        signed["tokens"] = signed["tokens"] | {"refresh_token": ""}
        secret(directory / ".codex/auth.json", signed)

    @staticmethod
    def command(program, model, effort, prompt):
        options = ["--json", "--dangerously-bypass-approvals-and-sandbox", "--skip-git-repo-check", "--ephemeral"]
        options += ["--ignore-user-config", "--web-search", "disabled", "--model", model]
        return [program, "exec", *options, *(["--effort", effort] if effort else []), "-"], prompt

    @staticmethod
    def spent(events):
        ends = [each["usage"] for each in events if each.get("type") == "turn.completed"]
        if not ends:
            return None
        cached = sum(each.get("cached_input_tokens", 0) for each in ends)
        return {
            "input": sum(each["input_tokens"] for each in ends) - cached,
            "cached": cached,
            "output": sum(each["output_tokens"] for each in ends),
            "dollars": None,
        }


class OpenCode:
    program = "opencode"
    hosts = {"opencode.ai", "models.dev"}
    environment = {}

    @staticmethod
    def home(directory, model):
        told = subprocess.run(["opencode", "auth", "export"], capture_output=True, text=True)
        if told.returncode:
            raise Refused("opencode gives no sign-in: use `opencode auth login` first")
        # The model's own provider alone: `opencode-go/…` is a plan of OpenCode's.
        provider = "opencode" if model.startswith("opencode") else model.partition("/")[0]
        signed = [each for each in json.loads(told.stdout) if each["integrationID"] == provider]
        for each in signed:
            value = each["value"]
            if "refresh" in value:
                value["refresh"] = ""
            for personal in ("email", "orgName"):
                if personal in value.get("metadata", {}):
                    value["metadata"][personal] = ""
        secret(directory / "keys.json", signed)

    @staticmethod
    def command(program, model, effort, prompt):
        named = f"{model}#{effort}" if effort else model
        run = [program, "run", "--standalone", "--format", "json", "--auto", "--model", named, prompt]
        script = f'"$1" auth import {HOME}/keys.json >/dev/null && rm {HOME}/keys.json && exec "$@"'
        return ["/bin/sh", "-c", script, "sh", *run], None

    @staticmethod
    def spent(events):
        steps = [each["part"] for each in events if each.get("type") == "step_finish"]
        if not steps:
            return None
        tokens = [each["tokens"] for each in steps]
        return {
            "input": sum(each["input"] + each["cache"]["write"] for each in tokens),
            "cached": sum(each["cache"]["read"] for each in tokens),
            "output": sum(each["output"] + each.get("reasoning", 0) for each in tokens),
            "dollars": sum(each.get("cost", 0) for each in steps),
        }


AGENTS = {"claude": Claude, "codex": Codex, "opencode": OpenCode}


# What a transcript tells.


def read_events(transcript):
    """The events of a transcript, one a line, without what is none."""
    events = []
    for line in transcript.splitlines():
        with contextlib.suppress(json.JSONDecodeError):
            event = json.loads(line)
            if isinstance(event, dict):
                events.append(event)
    return events


def texts(value):
    """Every text in `value`, however deep."""
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict | list):
        for each in value.values() if isinstance(value, dict) else value:
            yield from texts(each)


def mistakes(events):
    """What the compiler and uwui told the agent, each once a message, in order.

    An event may hold one output twice, for the model and for the program: it counts once.
    """
    told = []
    for event in events:
        found = []
        for text in dict.fromkeys(texts(event)):
            found += [f"{code or 'error'}: {what}" for code, what in COMPILER.findall(text)]
            found += [f"fix: {what}" for what in MENDING.findall(text)]
        told += dict.fromkeys(found)
    return told


# A run.


class Bench:
    """What the runs share: uwui's source, the crates, and a project already built once."""

    def __init__(self, root, tasks, project, work, agents):
        self.root, self.tasks, self.project, self.work = root, tasks, project, work
        self.commit = self.git("rev-parse", "--short=10", "HEAD").strip()
        stamp = work / "commit"
        if not stamp.exists() or stamp.read_text() != self.commit:
            shutil.rmtree(work, ignore_errors=True)
            self.lay()
        tools = [shutil.which(name) for name in ("git", "rg", *(AGENTS[each].program for each in agents))]
        self.sandbox = Sandbox(work / "uwui", work / "crates", root, [tool for tool in tools if tool])
        self.sandbox.environment["CARGO_BUILD_JOBS"] = os.environ.get("CARGO_BUILD_JOBS", "4")
        if not stamp.exists():
            print("building the project once, for every run to start from", flush=True)
            with tempfile.TemporaryDirectory() as home:
                command = ["cargo", "test", "--offline", "--locked", "--no-run"]
                if self.sandbox.run(command, work / "base", home, timeout=3600).returncode:
                    raise Refused("the project that the runs start from does not build")
            stamp.write_text(self.commit)

    def git(self, *arguments):
        return subprocess.run(["git", *arguments], cwd=self.root, check=True, capture_output=True, text=True).stdout

    def lay(self):
        """Writes uwui's source, as its crates ship it, and the project, both at the commit."""
        uwui, base = self.work / "uwui", self.work / "base"
        uwui.mkdir(parents=True)
        archive = subprocess.Popen(
            ["git", "archive", self.commit, "crates", "Cargo.toml", "Cargo.lock"], cwd=self.root, stdout=subprocess.PIPE
        )
        subprocess.run(["tar", "--extract", "--directory", uwui], stdin=archive.stdout, check=True)
        if archive.wait():
            raise Refused("git gives no archive of the commit")
        manifest = (uwui / "Cargo.toml").read_text()
        # The bench, and its hidden tests, are not to be heard of.
        manifest, changed = re.subn(r"^members = \[.*?\]", 'members = ["crates/*"]', manifest, flags=re.M | re.S)
        if changed != 1:
            raise Refused("Cargo.toml no longer says its members as this reads them")
        (uwui / "Cargo.toml").write_text(manifest)

        shutil.copytree(self.project / "src", base / "src")
        (base / "tests").mkdir()
        shutil.copy2(self.project / "tests/program.rs", base / "tests")
        shutil.copytree(uwui / "crates/uwui/tests/look", base / "look")
        look = (uwui / "crates/uwui-desktop/examples/application/look.rs").read_text()
        (base / "src/look.rs").write_text(look.replace("../../../uwui/tests/look/", "../look/"))
        (base / ".gitignore").write_text("/target\n")
        profiles = "\n".join(re.findall(r"^\[profile\.dev.*?(?=^\[|^#|\Z)", manifest, flags=re.M | re.S))
        (base / "Cargo.toml").write_text(
            '[package]\nname = "program"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n'
            '[dependencies]\nuwui = { path = "../uwui/crates/uwui" }\n'
            'uwui-desktop = { path = "../uwui/crates/uwui-desktop" }\n\n'
            '[dev-dependencies]\nuwui-desktop = { path = "../uwui/crates/uwui-desktop", features = ["testing"] }\n\n'
            f"[workspace]\n\n{profiles}"
        )
        shutil.copy2(uwui / "Cargo.lock", base)
        # uwui's versions, less what the project does not use: no network, so none changes.
        subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"], cwd=base, check=True, stdout=subprocess.DEVNULL)
        copy_crates(base / "Cargo.lock", Path(os.environ.get("CARGO_HOME", "~/.cargo")).expanduser() / "registry", self.work / "crates")

    def copied(self, project, name):
        """A project to start the task `name` from, built already but for its own code."""
        subprocess.run(["cp", "--archive", "--reflink=auto", self.work / "base", project], check=True)
        start = self.tasks / name / "start.rs"
        if start.exists():
            shutil.copyfile(start, project / "src/program.rs")

    def judged(self, project, name, home):
        """The verdict of each hidden test of the task `name` on what `project` holds, and whether it builds."""
        for given in GIVEN:
            # Whatever the agent put there.
            there = project / given
            if there.is_dir() and not there.is_symlink():
                shutil.rmtree(there)
            else:
                there.unlink(missing_ok=True)
            source = self.work / "base" / given
            shutil.copytree(source, there) if source.is_dir() else shutil.copy2(source, there)
        hidden = project / "tests/hidden"
        shutil.rmtree(hidden, ignore_errors=True)
        hidden.mkdir(parents=True)
        shutil.copyfile(self.project / "tests/hidden.rs", hidden / "main.rs")
        shutil.copyfile(self.tasks / name / "hidden.rs", hidden / "hidden.rs")
        output = ""
        command = ["cargo", "test", "--offline", "--test", "hidden"]
        try:
            built = self.sandbox.run([*command, "--no-run"], project, home, timeout=JUDGE_SECONDS, capture_output=True, text=True)
            if built.returncode:
                return dict.fromkeys(HIDDEN.findall((hidden / "hidden.rs").read_text()), False), False
            done = self.sandbox.run(
                [*command, "--", "--test-threads=1"], project, home, timeout=JUDGE_SECONDS, capture_output=True, text=True
            )
            output = done.stdout
        except subprocess.TimeoutExpired as late:
            output = (late.stdout or b"").decode(errors="replace")
        told = verdicts(output)
        # One that never ended, or that none reached after it, did not pass.
        return {test: told.get(test, False) for test in HIDDEN.findall((hidden / "hidden.rs").read_text())}, True

    def run(self, agent, model, effort, name, transcript):
        """Gives the task `name` to an agent, and what came of it; `transcript` keeps all that it told."""
        kind = AGENTS[agent]
        program = os.path.realpath(shutil.which(kind.program))
        prompt = (self.project / "brief.md").read_text() + "\n" + (self.tasks / name / "brief.md").read_text()
        command, given = kind.command(program, model, effort, prompt)
        with (
            tempfile.TemporaryDirectory(dir=self.work) as directory,
            # In memory: what signs in is never on the disk.
            tempfile.TemporaryDirectory(dir=os.environ["XDG_RUNTIME_DIR"]) as home,
            tempfile.TemporaryDirectory() as clean,
        ):
            project = Path(directory) / "program"
            self.copied(project, name)
            kind.home(Path(home), model)
            relay = Relay(Path(clean) / "relay.sock", kind.hosts)
            late, code = False, None
            start = time.monotonic()
            try:
                with transcript.open("w") as output, transcript.with_suffix(".stderr").open("w") as errors:
                    code = self.sandbox.run(
                        command, project, home, relay=Path(clean) / "relay.sock", extra=kind.environment,
                        timeout=AGENT_SECONDS, input=given, text=True, stdout=output, stderr=errors,
                        **({} if given else {"stdin": subprocess.DEVNULL}),
                    ).returncode
            except subprocess.TimeoutExpired:
                late = True
            finally:
                relay.close()
            seconds = time.monotonic() - start
            events = read_events(transcript.read_text())
            spent = kind.spent(events)
            if not late and (code or not spent):
                raise Refused(f"{agent} did not run to its end on {name} (code {code}): {transcript}")
            written = transcript.with_suffix(".rs")
            with contextlib.suppress(OSError):
                shutil.copyfile(project / "src/program.rs", written)
            tests, builds = self.judged(project, name, clean)
        return {
            "task": name, "agent": agent, "model": model, "effort": effort, "commit": self.commit,
            "seconds": round(seconds), "late": late, "builds": builds, "tests": tests, "spent": spent,
            "mistakes": mistakes(events), "refused_hosts": sorted(relay.refused),
        }


def run_all(bench, agent, model, effort, tasks, runs, jobs, out):
    """Runs each task `runs` times, `jobs` at once, one file a run in `out`: those there already are kept.

    The first run that does not reach its end, a limit or a refusal of the model's service, stops those that did
    not begin: it is never tried again on its own.
    """
    out.mkdir(parents=True, exist_ok=True)
    label = re.sub(r"[^A-Za-z0-9.]+", "-", f"{model}-{effort}" if effort else model)
    stopped = threading.Event()
    failures = []

    def one(name, number):
        figures = out / f"{name}.{label}.{number}.json"
        if stopped.is_set() or figures.exists():
            return
        try:
            done = bench.run(agent, model, effort, name, figures.with_suffix(".jsonl"))
        except Refused as why:
            stopped.set()
            failures.append(str(why))
            return
        written = figures.with_suffix(".new")
        written.write_text(json.dumps(done, indent=1, ensure_ascii=False) + "\n")
        written.replace(figures)
        passed = sum(done["tests"].values())
        print(f"{name} {number}: {passed} of {len(done['tests'])} hidden tests, {done['seconds']} s", flush=True)

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        each = [pool.submit(one, name, number) for number in range(1, runs + 1) for name in tasks]
        for future in each:
            future.result()
    if failures:
        raise Refused("; ".join(failures))
