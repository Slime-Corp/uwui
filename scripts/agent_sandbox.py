"""Where scripts/agent-bench.py runs an agent, and the program that it wrote: apart from the machine.

A run sees its project, uwui's source as its crates ship it, the tools of the development shell, the crates that
the project builds from, and nothing else of the machine: neither the hidden tests, nor the repository, nor the
person's files. It has no network but the hosts that it is given, those of its model, reached through a relay: the
relay runs outside, on a Unix socket, and lets no other name through. This file run as a program is the relay's
end inside.
"""

import contextlib
import os
import re
import shutil
import socket
import subprocess
import sys
import threading
import tomllib
from pathlib import Path

PROJECT = "/work/program"
UWUI = "/work/uwui"
HOME = "/home/agent"
INSIDE_SOCKET = "/run/relay.sock"
INSIDE_PORT = 3128
STORE_PATH = re.compile(r"/nix/store/[0-9a-z]{32}-[^/:\s'\"]+")
# What the compiler's wrappers of the development shell read.
KEPT = re.compile(r"NIX_(CC|CFLAGS|LDFLAGS|BINTOOLS|HARDENING)|PKG_CONFIG|CARGO_TARGET_|LD_LIBRARY_PATH$|SSL_CERT_FILE$")
MEMORY = "12G"


# The relay, both ends.


def pump(source, sink):
    """Gives `sink` all that `source` says, then its end."""
    with contextlib.suppress(OSError):
        while data := source.recv(65536):
            sink.sendall(data)
    with contextlib.suppress(OSError):
        sink.shutdown(socket.SHUT_WR)


def join(one, other):
    """Has two sockets speak to each other until both are done."""
    back = threading.Thread(target=pump, args=(other, one), daemon=True)
    back.start()
    pump(one, other)
    back.join()
    one.close()
    other.close()


def accept(listener, serve):
    """Has `serve` answer each connection, on a thread of its own, until the listener closes."""
    while True:
        try:
            connection, _ = listener.accept()
        except OSError:
            return
        threading.Thread(target=serve, args=(connection,), daemon=True).start()


class Relay:
    """Lets a sandbox reach the hosts `allowed`, port 443, and no other, by HTTP's `CONNECT`.

    It reads the name there, not in what follows, which is encrypted: a site served from the same address as an
    allowed one could be reached by a program that lies.
    """

    def __init__(self, path, allowed):
        self.allowed = allowed
        # The names asked for and refused, for the report: an agent, or its tool, that looked for the network.
        self.refused = set()
        self.listener = socket.socket(socket.AF_UNIX)
        self.listener.bind(str(path))
        self.listener.listen(64)
        threading.Thread(target=accept, args=(self.listener, self.serve), daemon=True).start()

    def serve(self, connection):
        with contextlib.suppress(OSError):
            asked = b""
            while b"\r\n\r\n" not in asked and len(asked) < 65536:
                data = connection.recv(4096)
                if not data:
                    break
                asked += data
            words = asked.partition(b"\r\n")[0].decode("latin-1").split()
            target = words[1] if len(words) == 3 else ""
            host = target.removesuffix(":443")
            if words[:1] != ["CONNECT"] or target == host or host not in self.allowed:
                self.refused.add(target)
                connection.sendall(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
                connection.close()
                return
            try:
                reached = socket.create_connection((host, 443), timeout=30)
            except OSError:
                connection.sendall(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                connection.close()
                return
            reached.settimeout(None)
            connection.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
            join(connection, reached)

    def close(self):
        self.listener.close()


def inside(command):
    """Within the sandbox: runs `command` with the relay at a port of its own, where programs look for one."""

    def serve(connection):
        relay = socket.socket(socket.AF_UNIX)
        try:
            relay.connect(INSIDE_SOCKET)
        except OSError:
            connection.close()
            return
        join(connection, relay)

    listener = socket.create_server(("127.0.0.1", INSIDE_PORT), backlog=64)
    threading.Thread(target=accept, args=(listener, serve), daemon=True).start()
    proxy = f"http://127.0.0.1:{INSIDE_PORT}"
    names = ("HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy")
    return subprocess.run(command, env=os.environ | dict.fromkeys(names, proxy)).returncode


# What the sandbox holds.


def index_file(name):
    """Where cargo's index keeps the crate `name`."""
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    return f"3/{name[0]}/{name}" if len(name) == 3 else f"{name[:2]}/{name[2:4]}/{name}"


def copy_crates(lock, registry, into):
    """Copies from cargo's `registry` the crates that `lock` names, and nothing of the others."""
    packages = [each for each in tomllib.loads(lock.read_text())["package"] if "source" in each]
    [source] = (registry / "index").iterdir()
    index = into / "index" / source.name
    index.mkdir(parents=True)
    shutil.copy2(source / "config.json", index)
    for package in packages:
        name, release = package["name"], f"{package['name']}-{package['version']}"
        cached = Path(".cache") / index_file(name)
        (index / cached).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source / cached, index / cached)
        crate = registry / "cache" / source.name / f"{release}.crate"
        # A crate of another platform alone, which nothing fetched here.
        if crate.exists():
            (into / "cache" / source.name).mkdir(parents=True, exist_ok=True)
            shutil.copy2(crate, into / "cache" / source.name)
        if (registry / "src" / source.name / release).exists():
            shutil.copytree(registry / "src" / source.name / release, into / "src" / source.name / release)


class Sandbox:
    """The tools and the sources that every run reads, and how to run a command among them."""

    def __init__(self, uwui, crates, repository, tools):
        """`uwui`: its source; `crates`: cargo's registry, as `copy_crates` makes it; `repository`: this one, whose
        path no variable is to tell; `tools`: the programs to have besides the development shell's."""
        self.uwui, self.crates = uwui, crates
        shell = [each for each in os.environ["PATH"].split(":") if each.startswith("/nix/store/")]
        beside = [str(Path(os.path.realpath(tool)).parent) for tool in tools]
        kept = {name: value for name, value in os.environ.items() if KEPT.match(name)}
        self.environment = {name: value.replace(str(repository), UWUI) for name, value in kept.items()} | {
            "PATH": ":".join(dict.fromkeys(shell + beside)),
            "HOME": HOME,
            "CARGO_HOME": f"{HOME}/.cargo",
            "CARGO_NET_OFFLINE": "true",
            "CARGO_TERM_COLOR": "never",
            "LANG": "C.UTF-8",
            "TERM": "dumb",
            "VK_DRIVER_FILES": os.environ["SLIME_LAVAPIPE_ICD"],
        }
        certificates = os.environ.get("SSL_CERT_FILE") or os.environ.get("NIX_SSL_CERT_FILE", "")
        self.certificates = os.path.realpath(certificates or "/etc/ssl/certs/ca-bundle.crt")
        self.environment["SSL_CERT_FILE"] = "/etc/ssl/certs/ca-bundle.crt"
        roots = set(STORE_PATH.findall(" ".join(self.environment.values())))
        roots |= set(STORE_PATH.findall(" ".join(map(os.path.realpath, tools))))
        roots = sorted(root for root in roots if os.path.exists(root))
        needed = subprocess.run(["nix-store", "--query", "--requisites", *roots], check=True, capture_output=True, text=True)
        # A copy of a source, which could be this repository's, hidden tests and all, is no tool.
        self.store = [path for path in needed.stdout.split() if not path.endswith("-source")]
        self.shell = os.path.realpath(shutil.which("bash"))
        self.env = os.path.realpath(shutil.which("env"))
        self.python = os.path.realpath(sys.executable)

    def arguments(self, project, home, relay, extra):
        """bubblewrap's, for a run on `project`, writing in `home`."""
        yield from ("--unshare-all", "--die-with-parent", "--new-session", "--clearenv", "--hostname", "bench")
        yield from ("--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--dir", "/run")
        for path in self.store:
            yield from ("--ro-bind", path, path)
        yield from ("--symlink", self.shell, "/bin/sh", "--symlink", self.shell, "/bin/bash")
        yield from ("--symlink", self.env, "/usr/bin/env")
        yield from ("--ro-bind", self.certificates, "/etc/ssl/certs/ca-bundle.crt")
        yield from ("--bind", str(home), HOME, "--bind", str(project), PROJECT, "--ro-bind", str(self.uwui), UWUI)
        yield from ("--ro-bind", str(self.crates), f"{HOME}/.cargo/registry")
        if relay:
            yield from ("--ro-bind", str(relay), INSIDE_SOCKET, "--ro-bind", str(Path(__file__).resolve()), "/run/relay.py")
        for name, value in (self.environment | extra).items():
            yield from ("--setenv", name, value)
        yield from ("--chdir", PROJECT)

    def run(self, command, project, home, *, relay=None, extra=None, timeout, **options):
        """Runs `command` in `project`; raises `subprocess.TimeoutExpired` past `timeout` seconds.

        All that it started ends with it, and it may use `MEMORY` at most.
        """
        if relay:
            command = [self.python, "-I", "/run/relay.py", *command]
        given = "\0".join(self.arguments(project, home, relay, extra or {})).encode() + b"\0"
        reads, writes = os.pipe()

        def give():
            with contextlib.suppress(BrokenPipeError), os.fdopen(writes, "wb") as sink:
                sink.write(given)

        # Longer than a pipe holds, perhaps: a thread writes it.
        threading.Thread(target=give, daemon=True).start()
        limit = ["systemd-run", "--user", "--scope", "--quiet", "-p", f"MemoryMax={MEMORY}", "-p", "MemorySwapMax=0"]
        try:
            return subprocess.run(
                [*limit, "--", "bwrap", "--args", str(reads), "--", *command],
                pass_fds=(reads,), timeout=timeout, **options,
            )
        finally:
            os.close(reads)


if __name__ == "__main__":
    sys.exit(inside(sys.argv[1:]))
