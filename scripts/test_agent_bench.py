"""Tests of scripts/agent-bench.py and of what it runs agents with, that need neither an agent nor a sandbox."""

import importlib.util
import socket
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
from agent_runs import (  # noqa: E402
    SILENT_SECONDS, Bench, Claude, Codex, Homes, OpenCode, cleared, keep, lost_its_service, mistakes, read_events,
    run_all, secret, verdicts,
)
from agent_sandbox import Relay, index_file  # noqa: E402


def load():
    spec = importlib.util.spec_from_file_location("agent_bench", SCRIPTS / "agent-bench.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Judging(unittest.TestCase):
    TASK = {"kind": "feature", "holds_at_start": ["kept"], "faults": {"a mistake": ["new"]}}
    SOURCE = 'if fault("a mistake") {}'

    def wrong(self, task=None, source=SOURCE, good=None, faulty=None, start=None, empty=None):
        def run(environment):
            if "AGENT_BENCH_FAULT" in environment:
                return faulty or {"kept": True, "new": False}
            if environment.get("AGENT_BENCH_PROGRAM") == "start":
                return start or {"kept": True, "new": False}
            if environment.get("AGENT_BENCH_PROGRAM") == "empty":
                return empty or {"kept": False, "new": False}
            return good or {"kept": True, "new": True}

        return load().wrong_with("task", task or self.TASK, source, "", run)

    def test_tests_that_see_what_they_are_there_for(self):
        self.assertEqual(self.wrong(), [])

    def test_a_test_that_nothing_fails_is_told(self):
        # `kept` holds on the start, no mistake breaks it, and it passes on a program that does nothing.
        self.assertEqual(self.wrong(empty={"kept": True, "new": False}), ["task: nothing here fails kept"])

    def test_what_is_not_there_yet_proves_no_test(self):
        # `kept` fails on what the agent starts from, and no mistake breaks it.
        neither = {"kept": False, "new": False}
        for kind in ("screen", "widget", "feature"):
            task = {"kind": kind, "faults": self.TASK["faults"]}
            self.assertEqual(self.wrong(task, start=neither), ["task: nothing here fails kept"])
            self.assertEqual(self.wrong(task | {"first_screen": ["kept"]}, start=neither), [])
        self.assertEqual(self.wrong({"kind": "bug", "faults": self.TASK["faults"]}, start=neither), [])

    def test_an_answer_that_fails_is_told(self):
        self.assertIn("task: its answer fails new", self.wrong(good={"kept": True, "new": False}))

    def test_a_mistake_that_nothing_sees_is_told(self):
        unseen = self.wrong(faulty={"kept": True, "new": True})
        self.assertTrue(any("'a mistake' fails []" in line for line in unseen), unseen)

    def test_a_mistake_named_on_one_side_alone_is_told(self):
        self.assertIn("task: the answer never makes the mistake 'a mistake'", self.wrong(source=""))
        told = self.wrong(source=self.SOURCE + 'fault("another")')
        self.assertIn("task: task.toml does not say what 'another' fails", told)

    def test_the_harness_is_read(self):
        output = "running 2 tests\ntest undo::hidden::a ... ok\ntest hidden::b ... FAILED\ntest result: FAILED.\n"
        self.assertEqual(verdicts(output), {"a": True, "b": False})


class Transcripts(unittest.TestCase):
    def test_what_each_agent_spent(self):
        claude = '{"type":"result","modelUsage":{"m":{"inputTokens":1,"cacheCreationInputTokens":3,"cacheReadInputTokens":5,"outputTokens":7},"n":{"inputTokens":1,"cacheCreationInputTokens":0,"cacheReadInputTokens":0,"outputTokens":0}},"total_cost_usd":0.5}'
        self.assertEqual(Claude.spent(read_events(claude)), {"input": 5, "cached": 5, "output": 7, "dollars": 0.5})
        codex = '{"type":"turn.completed","usage":{"input_tokens":10,"cached_input_tokens":4,"output_tokens":3}}'
        self.assertEqual(Codex.spent(read_events(codex)), {"input": 6, "cached": 4, "output": 3, "dollars": None})
        step = '{"type":"step_finish","part":{"cost":0.25,"tokens":{"input":1,"output":2,"reasoning":3,"cache":{"read":4,"write":5}}}}'
        self.assertEqual(OpenCode.spent(read_events(f"{step}\n{step}")), {"input": 12, "cached": 8, "output": 10, "dollars": 0.5})

    def test_a_run_cut_short_spent_nothing_known(self):
        for agent in (Claude, Codex, OpenCode):
            self.assertIsNone(agent.spent(read_events('not json\n[1]\n{"type":"other"}\n{"type":')))
        self.assertIsNone(Claude.spent([{"type": "result", "is_error": True}]))

    def test_the_mistakes_met(self):
        output = "error[E0308]: mismatched types\n --> src\nerror: could not compile `program`\n  fix: name it"
        met = ["E0308: mismatched types", "fix: name it"]
        result = {"type": "user", "message": {"content": [{"type": "tool_result", "content": [{"text": output}]}]}}
        # What the agent says of it is not another one.
        said = {"type": "assistant", "message": {"content": [{"type": "text", "text": "error[E0001]: quoted"}]}}
        self.assertEqual(mistakes(Claude, [result, said, result]), met)
        done = {"type": "item.completed", "item": {"type": "command_execution", "aggregated_output": output}}
        self.assertEqual(mistakes(Codex, [done, {"type": "item.completed", "item": {"text": output}}]), met)
        self.assertEqual(mistakes(OpenCode, [{"type": "tool_use", "part": {"state": {"output": output, "input": {}}}}]), met)


    def test_a_run_that_ends_without_its_service_is_told_from_a_long_one(self):
        lost = {
            Claude: {"type": "system", "subtype": "api_retry", "attempt": 3},
            Codex: {"type": "error", "message": "Reconnecting... waiting for network (Connection failed)"},
            OpenCode: {"type": "retry", "attempt": 2},
        }
        for agent, event in lost.items():
            self.assertTrue(lost_its_service(agent, [{"type": "other"}, event], silent=5))
            self.assertFalse(lost_its_service(agent, [event, {"type": "other"}], silent=5))
            self.assertTrue(lost_its_service(agent, [{"type": "other"}], silent=SILENT_SECONDS + 1))
            self.assertFalse(lost_its_service(agent, [], silent=5))


class Stopping(unittest.TestCase):
    def written(self, stopping):
        """The figures written of a run during which the bench was stopped, or not."""
        bench = mock.Mock(commit="c", stopping=False)

        def run(*_):
            bench.stopping = stopping
            return {"tests": {"a": False}, "seconds": 1}

        bench.run.side_effect = run
        with tempfile.TemporaryDirectory() as out, mock.patch("signal.signal"), mock.patch("builtins.print"):
            run_all(bench, "claude", "m", None, ["undo", "pager"], 1, 1, Path(out))
            return len(list(Path(out).glob("*.json"))), bench.run.call_count

    def test_a_run_judged_as_the_bench_stops_is_not_written_down(self):
        self.assertEqual(self.written(stopping=False), (2, 2))
        self.assertEqual(self.written(stopping=True), (0, 1))


class Directories(unittest.TestCase):
    def test_what_an_agent_closed_or_linked_is_cleared(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "kept").mkdir()
            (root / "kept/file").write_text("the person's")
            homes = Homes(root)
            with homes.one() as home:
                (home / "closed/deep").mkdir(parents=True)
                (home / "closed/deep/file").touch()
                (home / "link").symlink_to(root / "kept")
                (home / "unread/deep").mkdir(parents=True)
                (home / "unread/deep/file").touch()
                (home / "unread/deep").chmod(0)
                (home / "unread").chmod(0)
                (home / "closed/deep").chmod(0o500)
                (home / "closed").chmod(0o500)
            self.assertFalse(home.exists())
            (root / "link").symlink_to(root / "kept")
            cleared(root / "link")
            cleared(root / "nothing")
            self.assertEqual([each.name for each in root.iterdir()], ["kept"])
            self.assertTrue((root / "kept/file").exists())


    def test_a_program_is_kept_and_no_link_is_followed(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "machine").mkdir()
            (root / "machine/private").touch()
            (root / "src").mkdir()
            (root / "src/program.rs").write_text("new")
            (root / "src/link").symlink_to(root / "machine")
            # Of an earlier run, cut.
            (root / "kept/closed").mkdir(parents=True)
            (root / "kept/closed/old.rs").touch()
            (root / "kept/closed").chmod(0o500)
            (root / "src").chmod(0)
            keep(root / "src", root / "kept")
            self.assertEqual(sorted(each.name for each in (root / "kept").iterdir()), ["link", "program.rs"])
            self.assertTrue((root / "kept/link").is_symlink())
            (root / "linked").symlink_to(root / "machine")
            keep(root / "linked", root / "kept")
            self.assertFalse((root / "kept").exists())

    def test_a_stop_leaves_no_sign_in_in_a_directory_that_the_agent_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            homes = Homes(Path(directory))
            with homes.one() as home, mock.patch("os._exit") as left:
                secret(home / ".claude/.credentials.json", {})
                (home / ".claude").chmod(0o500)
                bench = mock.Mock(homes=homes, projects=mock.Mock(open=set()), signing=threading.Lock())
                Bench.stop(bench, 15, None)
                self.assertFalse(home.exists())
                left.assert_called_once_with(143)
                self.assertTrue(bench.signing.locked(), "a run could sign in after")

    def test_a_stop_waits_for_a_run_that_signs_in(self):
        with tempfile.TemporaryDirectory() as directory:
            homes = Homes(Path(directory))
            bench = mock.Mock(homes=homes, projects=mock.Mock(open=set()), signing=threading.Lock())
            with homes.one() as home, mock.patch("os._exit"):
                bench.signing.acquire()
                stop = threading.Thread(target=Bench.stop, args=(bench, 15, None))
                stop.start()
                secret(home / ".claude/.credentials.json", {})
                self.assertTrue(home.exists())
                bench.signing.release()
                stop.join()
                self.assertFalse(home.exists())


class Sandboxes(unittest.TestCase):
    def test_where_the_index_keeps_a_crate(self):
        self.assertEqual([index_file(name) for name in ("a", "cc", "log", "serde")], ["1/a", "2/cc", "3/l/log", "se/rd/serde"])

    def test_the_relay_lets_no_other_host_through(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "relay.sock"
            relay = Relay(path, {"model.example"})
            for asked in ("CONNECT other.example:443 HTTP/1.1", "CONNECT model.example:22 HTTP/1.1", "GET http://model.example/ HTTP/1.1"):
                with socket.socket(socket.AF_UNIX) as client:
                    client.connect(str(path))
                    client.sendall(f"{asked}\r\n\r\n".encode())
                    self.assertTrue(client.recv(100).startswith(b"HTTP/1.1 403 "), asked)
            relay.close()
            self.assertEqual(relay.refused, {"other.example:443", "model.example:22", "http://model.example/"})


class Figures(unittest.TestCase):
    def test_the_report_counts_whole_tasks_and_what_was_met(self):
        run = {"task": "undo", "model": "m", "effort": "high", "seconds": 60, "mistakes": ["E0308: a | b"], "late": False, "refused_hosts": ["web.example"]}
        spent = {"input": 1000, "cached": 0, "output": 2000, "dollars": None}
        other = ["E0308: c", 'fix: name one that is there: Button "Add"']
        runs = [
            run | {"tests": {"a": True, "b": passed}, "spent": spent, "mistakes": met}
            for passed, met in ((True, run["mistakes"]), (False, other))
        ]
        told = load().figures(runs, {"undo": "feature"})
        self.assertIn("| m, high | 1 of 2 | — | — | 1 of 2 | — | 75 % | 2.0 | 1 | 0 | — | 1.0 | 2 of 2 | 1.50 | 0 |", told)
        self.assertIn("| 1 | undo | `b` |", told)
        self.assertIn("refused: web.example.", told)
        # Two runs met the same sort of mistake, told of other names; one met uwui's.
        self.assertIn("| 2 | E0308 | E0308: a \\| b<br>E0308: c |", told)
        self.assertIn("| 1 | fix: name one that is there | fix: name one that is there: Button \"Add\" |", told)


if __name__ == "__main__":
    unittest.main()
