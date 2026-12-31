"""The runs of scripts/agent-bench.py: an agent given a task in a sandbox, then judged by its hidden tests."""

import base64
import concurrent.futures
import contextlib
import fcntl
import json
import os
import re
import shutil
import signal
import subprocess
import tempfile
import threading
import time
from pathlib import Path

from agent_sandbox import HOME, Relay, Sandbox, copy_crates

# How long an agent has, and the building and the running of its hidden tests.
AGENT_SECONDS = 30 * 60
JUDGE_SECONDS = 10 * 60
# An agent stopped at the limit after a silence as long had lost its model's service, not its way.
SILENT_SECONDS = 10 * 60
# What an agent is told to leave as it is, given again before its program is judged.
GIVEN = ("Cargo.toml", "Cargo.lock", "src/lib.rs", "src/main.rs", "src/look.rs", "look")
# What the figures depend on, which the commit that they name last changed. Not scripts/agent-bench.py: all that it
# gives a run, the task, the agent, the model and the effort, is written with the run's figures.
DECIDES = (
    "crates", "Cargo.toml", "Cargo.lock", "benches/agents", "scripts/agent_runs.py", "scripts/agent_sandbox.py",
    "flake.nix", "flake.lock", "rust-toolchain.toml",
)
# What stops a bench.
SIGNALS = (signal.SIGTERM, signal.SIGINT, signal.SIGHUP)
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


# The agents. Each has `hosts`, those of each `provider` of a model; `home(directory, model)`, which writes there
# what it signs in with; `command(...)`; `spent(events)`, what its transcript says that the run took;
# `printed(event)`, what the commands that an event tells of printed; and `cut_off(event)`, whether it tells of a
# service that does not answer. None may start other agents, whose tokens OpenCode does not tell.
#
# A run signs in as the person who starts it, by a copy of what the agent's own program keeps, in a directory in
# memory, deleted after. The copy is without what renews it: a run that renewed it would sign the person out.


def secret(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.touch(mode=0o600)
    path.write_text(json.dumps(value))


def outlasts_a_run(ends):
    """Refuses a sign-in that `ends`, in seconds of the epoch, before a run may."""
    if ends < time.time() + AGENT_SECONDS:
        raise Refused("this sign-in ends before a run would: use the agent's own program once, which renews it")


def kept(path):
    try:
        return json.loads(path.expanduser().read_text())
    except OSError as error:
        raise Refused(f"{path}: {error.strerror}: sign in with the agent's own program first") from None


class Claude:
    program = "claude"
    hosts = {"anthropic": {"api.anthropic.com"}}
    provider = staticmethod(lambda model: "anthropic")
    environment = {
        "CLAUDE_CONFIG_DIR": f"{HOME}/.claude",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        "DISABLE_AUTOUPDATER": "1",
    }

    @staticmethod
    def home(directory, model):
        own = Path(os.environ.get("CLAUDE_CONFIG_DIR", "~/.claude"))
        signed = dict(kept(own / ".credentials.json")["claudeAiOauth"])
        outlasts_a_run(signed["expiresAt"] / 1000)
        signed.pop("refreshToken", None)
        signed.pop("refreshTokenExpiresAt", None)
        secret(directory / ".claude/.credentials.json", {"claudeAiOauth": signed})

    @staticmethod
    def command(program, model, effort, prompt):
        options = ["--output-format", "stream-json", "--verbose", "--dangerously-skip-permissions"]
        options += ["--setting-sources", "", "--strict-mcp-config", "--no-session-persistence"]
        options += ["--disallowedTools", "WebSearch,WebFetch,Agent", "--model", model]
        return [program, "-p", *options, *(["--effort", effort] if effort else [])], prompt

    @staticmethod
    def spent(events):
        ends = [each for each in events if each.get("type") == "result"]
        if not ends or ends[-1].get("is_error"):
            return None
        # Every model's, those of the agents that it started included, where `usage` tells its own alone.
        models = ends[-1]["modelUsage"].values()
        return {
            "input": sum(each["inputTokens"] + each["cacheCreationInputTokens"] for each in models),
            "cached": sum(each["cacheReadInputTokens"] for each in models),
            "output": sum(each["outputTokens"] for each in models),
            "dollars": ends[-1].get("total_cost_usd"),
        }

    @staticmethod
    def printed(event):
        if event.get("type") == "user":
            content = event["message"]["content"]
            yield from (each.get("content") for each in content if isinstance(each, dict))

    @staticmethod
    def cut_off(event):
        return event.get("subtype") == "api_retry"


class Codex:
    program = "codex"
    hosts = {"openai": {"chatgpt.com"}}
    provider = staticmethod(lambda model: "openai")
    environment = {"CODEX_HOME": f"{HOME}/.codex"}

    @staticmethod
    def home(directory, model):
        signed = kept(Path("~/.codex/auth.json"))
        claims = signed["tokens"]["access_token"].split(".")[1]
        outlasts_a_run(json.loads(base64.urlsafe_b64decode(claims + "=" * (-len(claims) % 4)))["exp"])
        signed["tokens"] = signed["tokens"] | {"refresh_token": ""}
        # A key, which is another sign-in than the subscription's.
        signed["OPENAI_API_KEY"] = None
        secret(directory / ".codex/auth.json", signed)

    @staticmethod
    def command(program, model, effort, prompt):
        options = ["--json", "--dangerously-bypass-approvals-and-sandbox", "--skip-git-repo-check", "--ephemeral"]
        options += ["--ignore-user-config", "--web-search", "disabled", "--model", model]
        # What the person connected to their account, and what reaches out of the sandbox.
        reaching = ("apps", "plugins", "remote_plugin", "browser_use", "browser_use_external", "computer_use")
        for feature in (*reaching, "multi_agent"):
            options += ["--disable", feature]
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

    @staticmethod
    def printed(event):
        if event.get("type") == "item.completed":
            yield event["item"].get("aggregated_output")

    @staticmethod
    def cut_off(event):
        return event.get("type") == "error" and str(event.get("message")).startswith("Reconnecting")


class OpenCode:
    program = "opencode"
    # The service, and the list of models that it reads as it starts.
    hosts = {"opencode": {"opencode.ai", "models.opencode.ai"}, "deepseek": {"api.deepseek.com", "models.opencode.ai"}}

    @staticmethod
    def provider(model):
        """The provider alone that `model` needs: `opencode-go/…` is a plan of OpenCode's."""
        return "opencode" if model.startswith("opencode") else model.partition("/")[0]

    environment = {"OPENCODE_CONFIG_CONTENT": '{"permission": {"webfetch": "deny", "websearch": "deny", "subagent": "deny"}}'}

    @staticmethod
    def home(directory, model):
        # A stop waits for it.
        told = subprocess.run(["opencode", "auth", "export"], capture_output=True, text=True, timeout=30)
        if told.returncode:
            raise Refused("opencode gives no sign-in: use `opencode auth login` first")
        provider = OpenCode.provider(model)
        signed = [each for each in json.loads(told.stdout) if each["integrationID"] == provider]
        if not signed:
            raise Refused(f"opencode has no sign-in for {provider}")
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

    @staticmethod
    def printed(event):
        if event.get("type") == "tool_use":
            yield event["part"]["state"].get("output")

    @staticmethod
    def cut_off(event):
        return event.get("type") == "retry"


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


def mistakes(kind, events):
    """What the compiler and uwui told the agent `kind` in what its commands printed, each once, in order."""
    told = []
    for event in events:
        for text in texts(list(kind.printed(event))):
            told += [f"{code or 'error'}: {what}" for code, what in COMPILER.findall(text)]
            told += [f"fix: {what}" for what in MENDING.findall(text)]
    return list(dict.fromkeys(told))


def lost_its_service(kind, events, silent):
    """Whether a run cut at the limit had lost its model's service, after `silent` seconds without a word."""
    return silent > SILENT_SECONDS or bool(events and kind.cut_off(events[-1]))


# The directories of a run, each named after the process that made it.


def cleared(path):
    """Deletes what an agent put at `path`, whatever it is; a link goes, not what it names.

    What cannot go keeps nothing else: the first error is raised once all the rest is gone.
    """
    if path.is_dir() and not path.is_symlink():
        errors = []

        def gone_on(delete, inside, why):
            try:
                if not isinstance(why, PermissionError):
                    raise why
                opened(delete, Path(inside))
            except Exception as error:
                errors.append(error)

        def opened(delete, inside):
            # The agent closed it, or the directory that holds it, to writing or to reading.
            for each in (inside.parent, inside):
                if not each.is_symlink():
                    each.chmod(0o700)
            if delete in (os.unlink, os.rmdir):
                delete(inside)
            else:
                # It could not be read: all that it holds is there still.
                cleared(inside)

        shutil.rmtree(path, onexc=gone_on)
        if errors:
            raise errors[0]
    else:
        path.unlink(missing_ok=True)


def keep(source, written):
    """Copies the program at `source`, to be judged again should a hidden test prove wrong."""
    cleared(written)
    # The agent may have closed them.
    source.parent.chmod(0o700)
    # What a link names is the machine's, not the agent's: none is followed, `source` itself no more than the others.
    if source.is_dir() and not source.is_symlink():
        source.chmod(0o700)
        try:
            for directory, inside, files in os.walk(source):
                for each in (Path(directory, name) for name in (*inside, *files)):
                    if not each.is_symlink():
                        each.chmod(each.stat().st_mode | (0o700 if each.is_dir() else 0o600))
            shutil.copytree(source, written, symlinks=True)
        except (OSError, shutil.Error) as why:
            print(f"{written}: not kept whole: {why}", flush=True)


class Homes:
    PREFIX = "uwui-agent-bench-"

    def __init__(self, root):
        self.root = root
        self.open = set()
        # A bench killed left its own.
        for left in self.root.glob(f"{self.PREFIX}*"):
            if not Path(f"/proc/{left.name.removeprefix(self.PREFIX).partition('-')[0]}").exists():
                cleared(left)

    @contextlib.contextmanager
    def one(self):
        home = Path(tempfile.mkdtemp(prefix=f"{self.PREFIX}{os.getpid()}-", dir=self.root))
        self.open.add(home)
        try:
            yield home
        finally:
            cleared(home)
            self.open.discard(home)


# A run.


class Bench:
    """What the runs share: uwui's source, the crates, and a project already built once."""

    def __init__(self, root, work, agents):
        self.root, self.work = root, work
        # As the commit has them, out of what a sandbox sees: an edit made meanwhile judges no run.
        self.tasks, self.project = work / "bench/benches/agents/tasks", work / "bench/benches/agents/project"
        missing = [name for name in ("bwrap", "systemd-run", "nix-store") if not shutil.which(name)]
        if missing:
            raise Refused(f"no {', '.join(missing)}: run it in the development shell, on Linux")
        self.stopping = False
        # Held while a run signs in, then for good by a stop.
        self.signing = threading.Lock()
        if self.git("status", "--porcelain", *DECIDES):
            raise Refused("commit the changes of uwui and of the bench first: the figures name a commit")
        # The last that changed them: a commit of anything else lets a bench go on.
        self.commit = self.git("log", "-1", "--format=%H", "--", *DECIDES).strip()[:10]
        # In memory: what signs in is never on the disk.
        self.homes = Homes(Path(os.environ["XDG_RUNTIME_DIR"]))
        stamp = work / "commit"

        def ready():
            return stamp.exists() and stamp.read_text() == self.commit

        # Held as long as this process runs, so that none lays another commit under its runs.
        work.parent.mkdir(parents=True, exist_ok=True)
        self.lock = work.with_suffix(".lock").open("w")
        fcntl.flock(self.lock, fcntl.LOCK_SH)
        if not ready():
            try:
                fcntl.flock(self.lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise Refused("another bench runs, on another commit or not built yet: wait for it") from None
        laid = ready()
        if not laid:
            shutil.rmtree(work, ignore_errors=True)
            self.lay()
        tools = [shutil.which(name) for name in ("git", "rg", *(AGENTS[each].program for each in agents))]
        self.sandbox = Sandbox(work / "uwui", work / "crates", root, [tool for tool in tools if tool])
        self.sandbox.environment["CARGO_BUILD_JOBS"] = os.environ.get("CARGO_BUILD_JOBS", "4")
        if not laid:
            print("building the project once, for every run to start from", flush=True)
            with tempfile.TemporaryDirectory() as home:
                command = ["cargo", "test", "--offline", "--locked", "--no-run"]
                if self.sandbox.run(command, work / "base", home, timeout=3600).returncode:
                    raise Refused("the project that the runs start from does not build")
            stamp.write_text(self.commit)
            fcntl.flock(self.lock, fcntl.LOCK_SH)
            # The lock is let go for an instant as it becomes a shared one.
            if not ready():
                raise Refused("another bench began meanwhile, on another commit: wait for it")
        self.projects = Homes(work)

    def stop(self, number, _):
        """On a signal: deletes what the runs hold, their sign-ins first; the sandboxes end with this process.

        A run that was beginning may leave an empty home or a project, and an agent what it wrote last, which the next
        bench deletes: never a sign-in.
        """
        for each in SIGNALS:
            signal.signal(each, signal.SIG_IGN)
        # First: a run whose project goes as it is judged is not to be written down as one that does not build.
        self.stopping = True
        # A run that signs in ends doing so, in a home that is then seen here; none does after.
        self.signing.acquire()
        # The homes again at the end, for an agent that wrote in its own as it went.
        for directory in [*self.homes.open, *self.projects.open, *self.homes.open]:
            # An agent, which still runs, may have written behind it: no error keeps the next from going.
            with contextlib.suppress(Exception):
                cleared(directory)
        os._exit(128 + number)

    def git(self, *arguments):
        return subprocess.run(["git", *arguments], cwd=self.root, check=True, capture_output=True, text=True).stdout

    def extracted(self, into, *paths):
        """Writes `paths` in `into`, as the commit has them."""
        into.mkdir(parents=True)
        archive = subprocess.Popen(["git", "archive", self.commit, *paths], cwd=self.root, stdout=subprocess.PIPE)
        subprocess.run(["tar", "--extract", "--directory", into], stdin=archive.stdout, check=True)
        if archive.wait():
            raise Refused("git gives no archive of the commit")

    def lay(self):
        """Writes the bench, uwui's source, as its crates ship it, and the project, all at the commit."""
        uwui, base = self.work / "uwui", self.work / "base"
        self.extracted(self.work / "bench", "benches/agents")
        self.extracted(uwui, "crates", "Cargo.toml", "Cargo.lock")
        manifest = (uwui / "Cargo.toml").read_text()
        # The bench, and its hidden tests, are not to be heard of.
        manifest, changed = re.subn(r"^members = \[.*?\]", 'members = ["crates/*"]', manifest, flags=re.M | re.S)
        if changed != 1:
            raise Refused("Cargo.toml no longer says its members as this reads them")
        (uwui / "Cargo.toml").write_text(manifest)
        lock = (uwui / "Cargo.lock").read_text()
        (uwui / "Cargo.lock").write_text(re.sub(r'\[\[package\]\]\nname = "uwui-agent-bench"\n.*?\n\n', "", lock, flags=re.S))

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
            'uwui-components = { path = "../uwui/crates/uwui-components" }\n'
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
        project.chmod(0o700)
        if (project / "src").is_symlink() or not (project / "src").is_dir():
            cleared(project / "src")
            (project / "src").mkdir()
        (project / "src").chmod(0o700)
        for given in GIVEN:
            there = project / given
            cleared(there)
            source = self.work / "base" / given
            # Dated now: cargo builds again what is newer than its last build, not what is other.
            if source.is_dir():
                shutil.copytree(source, there, copy_function=shutil.copyfile)
            else:
                shutil.copyfile(source, there)
        # The agent's own tests judge nothing, and one of theirs may bear the name of the hidden ones.
        cleared(project / "tests")
        hidden = project / "tests/hidden"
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
            output = late.stdout or b""
            output = output if isinstance(output, str) else output.decode(errors="replace")
        told = verdicts(output)
        # One that never ended, or that none reached after it, did not pass.
        return {test: told.get(test, False) for test in HIDDEN.findall((hidden / "hidden.rs").read_text())}, True

    def run(self, agent, model, effort, name, transcript):
        """Gives the task `name` to an agent, and what came of it; `transcript` keeps all that it told."""
        kind = AGENTS[agent]
        if kind.provider(model) not in kind.hosts:
            raise Refused(f"{model}: this does not know the hosts of its provider")
        program = os.path.realpath(shutil.which(kind.program))
        prompt = (self.project / "brief.md").read_text() + "\n" + (self.tasks / name / "brief.md").read_text()
        command, given = kind.command(program, model, effort, prompt)
        with (
            self.projects.one() as directory,
            self.homes.one() as home,
            self.homes.one() as clean,
        ):
            project = directory / "program"
            self.copied(project, name)
            with self.signing:
                if self.stopping:
                    raise Refused("stopped")
                kind.home(home, model)
            relay = Relay(clean / "relay.sock", kind.hosts[kind.provider(model)])
            late, code = False, None
            start = time.monotonic()
            try:
                with transcript.open("w") as output, transcript.with_suffix(".stderr").open("w") as errors:
                    code = self.sandbox.run(
                        command, project, home, relay=clean / "relay.sock", extra=kind.environment,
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
            silent = time.time() - transcript.stat().st_mtime
            if late and lost_its_service(kind, events, silent):
                raise Refused(f"{agent} was cut at the limit without its model's service on {name}: {transcript}")
            if not late and (code or not spent):
                raise Refused(f"{agent} did not run to its end on {name} (code {code}): {transcript}")
            keep(project / "src", transcript.with_suffix(".src"))
            tests, builds = self.judged(project, name, clean)
        return {
            "task": name, "agent": agent, "model": model, "effort": effort, "commit": self.commit,
            "seconds": round(seconds), "late": late, "builds": builds, "tests": tests, "spent": spent,
            "mistakes": mistakes(kind, events), "refused_hosts": sorted(relay.refused),
        }


def run_all(bench, agent, model, effort, tasks, runs, jobs, out):
    """Runs each task `runs` times, `jobs` at once, one file a run in `out`: those there already are kept.

    The first run that does not reach its end, a limit or a refusal of the model's service, stops those that did
    not begin: it is never tried again on its own.
    """
    out.mkdir(parents=True, exist_ok=True)
    others = {json.loads(path.read_text())["commit"] for path in out.glob("*.json")} - {bench.commit}
    if others:
        raise Refused(f"{out} holds the figures of {', '.join(sorted(others))}, not of {bench.commit}: give another directory")
    for number in SIGNALS:
        # One ignored already stays so: `nohup` has the bench outlive its terminal.
        if signal.getsignal(number) != signal.SIG_IGN:
            signal.signal(number, bench.stop)
    label = re.sub(r"[^A-Za-z0-9.]+", "-", f"{model}-{effort}" if effort else model)
    # Held until the end: the same command given twice would write the same transcripts.
    alone = (out / f"{label}.lock").open("w")
    try:
        fcntl.flock(alone, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        raise Refused(f"another bench gives {label} its tasks in {out}") from None
    stopped = threading.Event()
    failures = []

    def one(name, number):
        figures = out / f"{name}.{label}.{number}.json"
        if stopped.is_set() or bench.stopping or figures.exists():
            return
        try:
            done = bench.run(agent, model, effort, name, figures.with_suffix(".jsonl"))
        except Exception as why:
            # Whatever it is, the runs that did not begin would spend for nothing.
            stopped.set()
            failures.append(str(why) if isinstance(why, Refused) else f"{name} {number}: {why!r}")
            return
        if bench.stopping:
            return
        written = figures.with_suffix(".new")
        written.write_text(json.dumps(done, indent=1, ensure_ascii=False) + "\n")
        written.replace(figures)
        passed = sum(done["tests"].values())
        print(f"{name} {number}: {passed} of {len(done['tests'])} hidden tests, {done['seconds']} s", flush=True)

    with alone, concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        each = [pool.submit(one, name, number) for number in range(1, runs + 1) for name in tasks]
        for future in each:
            future.result()
    if failures:
        raise Refused("; ".join(failures))
