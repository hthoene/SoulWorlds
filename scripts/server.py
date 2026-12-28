#!/usr/bin/env python3
"""A real Soulshale server with this plugin, in a new world below target/server.

usage: server.py run                      starts it with its console; `stop` ends it
       server.py test                     commands and settings, on servers side by side
       server.py measure <command>...     tick time and peak memory after each command

Builds the package first; SKIP_BUILD=1 uses the one in dist/, such as that of a release. `test` runs
fewer servers on a busy machine and SERVERS=<n> at most. The server is the release of Soulshale the
plugin needs, or the program SERVER names. By starting the server you accept Minecraft's EULA
(https://aka.ms/MinecraftEULA). `measure` needs Linux.
"""

import contextlib
import functools
import hashlib
import os
import pathlib
import platform
import re
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request

import tester
import trial_travel
from project import ID, ROOT, TARGET, VERSION
from side_by_side import claimed, free_port, launched, share_out, unpacked_once

# The release of Soulshale the plugin needs, with the SHA-256 of its programs.
RELEASE = "0.1.0-beta.41"
GAME = "26.4.1"
BUILDS = {
    ("Linux", "x86_64"): ("linux-x86_64-gnu", "f8819952281fa496b375ec75f959e3275bd49251d31f5af84867089d99cfc7ef"),
    ("Linux", "aarch64"): ("linux-aarch64-gnu", "b1ca047291056a85925cae97563c3ee9e7f8faba22113c4c806bb2b2edaf4f5e"),
    ("Darwin", "arm64"): ("macos-aarch64", "3e26d62648c24610b363e283868f3d950b81ef8a376b28781d0a22285748db2a"),
    ("Darwin", "x86_64"): ("macos-x86_64", "3968d7a45e942bfa1c81d4fa3a50a05979d26dc8c2e89c3e1a5442b249345960"),
}
# Nobody is thrown out for typing fast: how fast that is counts in ticks, which a busy machine has few of.
SETTINGS = """online-mode=false
level-type=minecraft\\:flat
level-seed=1
gamemode=creative
allow-flight=true
spawn-protection=0
spawn-monsters=false
max-tick-time=-1
chat-spam-threshold-seconds=0
command-spam-threshold-seconds=0
pause-when-empty-seconds=-1
max-players=1000
"""
CACHE = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache") / "soulshale-plugin-tools"
START_SECONDS = 120
STOP_SECONDS = 60
# On a loaded machine a server stands still for a while. So much longer than expected is waited for
# what has to come.
PATIENCE = 4


@functools.cache
def server_program():
    """The server of the variable SERVER, or the release, downloaded once and checked."""
    if named := os.environ.get("SERVER"):
        return pathlib.Path(named).resolve(strict=True)
    key = (platform.system(), platform.machine())
    if key not in BUILDS:
        sys.exit(f"no server build for {key}; name a program with SERVER=<path>")
    build, sha256 = BUILDS[key]
    name = f"soulshale-{RELEASE}-mc{GAME}-{build}"
    program = CACHE / name
    if program.exists():
        return program
    url = f"https://github.com/hthoene/soulshale/releases/download/v{RELEASE}%2Bmc{GAME}/{name}"
    print(f"downloading {url}", flush=True)
    try:
        with urllib.request.urlopen(url) as answer:
            content = answer.read()
    except urllib.error.URLError as error:
        sys.exit(f"{name} cannot be downloaded ({error}); name a program with SERVER=<path>")
    if hashlib.sha256(content).hexdigest() != sha256:
        sys.exit(f"{name}: the download has another SHA-256 than expected")
    CACHE.mkdir(parents=True, exist_ok=True)
    part = CACHE / f"part-{os.getpid()}"
    part.write_bytes(content)
    part.chmod(0o755)
    part.replace(program)
    return program


class Server:
    """A running server; its console output is kept in console.log and in `lines`."""

    def __init__(self, console=False, trial="", files=None):
        """Servers side by side are a `trial` each. `files` are those of the plugin by name, such as
        config.toml."""
        self.folder = TARGET / "server" / f"native{trial}"
        claimed(self.folder).close()
        # Everything is new but Minecraft's data, which is unpacked once for all servers.
        shutil.rmtree(self.folder, ignore_errors=True)
        unpacked_once(self.folder, CACHE, GAME)
        own = self.folder / "plugins" / ID
        own.mkdir(parents=True)
        shutil.copy(ROOT / "dist" / f"{ID}.soul", own.parent)
        for name, text in (files or {}).items():
            (own / name).write_text(text)
        self.reader = None
        self.port, self.rcon_port = 25565 if console else free_port(CACHE), free_port(CACHE)
        rcon = "" if console else f"enable-rcon=true\nrcon.port={self.rcon_port}\nrcon.password=trial-trial\n"
        (self.folder / "eula.txt").write_text("eula=true\n")
        (self.folder / "server.properties").write_text(f"server-port={self.port}\n{rcon}{SETTINGS}")
        self.start(console)

    def start(self, console=False, waits=True):
        """Starts it with everything as it is, also after `stop`, and `waits` until it is ready."""
        # One killed right after its start may leave a reader that has not begun yet. It would read
        # from the new server as well, and two readers of one pipe lose lines.
        if self.reader:
            self.reader.join()
        self.lines = []
        self.news = threading.Condition()
        self.process = launched(self.folder, [server_program()], console)
        if not console:
            self.reader = threading.Thread(target=self.read, args=(self.process, self.lines), daemon=True)
            self.reader.start()
            if waits:
                self.wait_for(r"Done \(", START_SECONDS)

    def read(self, process, lines):
        """Of its own process, since the next one may have started before this gets its turn."""
        # The process stays known until the end, so its pipes are closed here and in `ended`.
        with open(self.folder / "console.log", "w") as log, process.stdout as output:
            for line in output:
                line = re.sub(r"\x1b\[[0-9;]*m", "", line.rstrip())
                print(line, file=log, flush=True)
                with self.news:
                    lines.append(line)
                    self.news.notify_all()

    def wait_for(self, pattern, seconds, start=0):
        """The first line from `start` on that matches."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            if self.news.wait_for(find, seconds * PATIENCE):
                return find()
        self.process.kill()
        tail = "\n".join(self.lines[-30:])
        sys.exit(f"no line like {pattern!r} within {seconds} s:\n{tail}")

    def say(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def ask(self, command, pattern, seconds=10):
        start = len(self.lines)
        self.say(command)
        return self.wait_for(pattern, seconds, start)

    def from_afar(self, command):
        """What an RCON client reads after a command, and after how many seconds."""
        with socket.create_connection(("127.0.0.1", self.rcon_port), 10) as line, line.makefile("rb") as answers:

            def say(kind, text):
                body = struct.pack("<ii", 1, kind) + text.encode() + b"\0\0"
                line.sendall(struct.pack("<i", len(body)) + body)
                return answers.read(struct.unpack("<i", answers.read(4))[0])[8:-2].decode()

            say(3, "trial-trial")
            start = time.monotonic()
            return say(2, command), time.monotonic() - start

    def stop(self):
        self.process.stdin.write("stop\n")
        self.process.stdin.flush()
        try:
            code = self.process.wait(STOP_SECONDS)
        except subprocess.TimeoutExpired:
            self.process.kill()
            sys.exit(f"the server did not stop within {STOP_SECONDS} s")
        self.ended()
        if code:
            sys.exit(f"the server ended with {code}, see {self.folder / 'console.log'}")

    def kill(self):
        """Ends it at once, as a crash does: nothing more is saved."""
        self.process.kill()
        self.process.wait(STOP_SECONDS)
        self.ended()

    def ended(self):
        with contextlib.suppress(BrokenPipeError):
            self.process.stdin.close()

    def memory_mb(self, field):
        status = pathlib.Path(f"/proc/{self.process.pid}/status").read_text()
        return int(re.search(rf"{field}:\s+(\d+)", status)[1]) // 1024

    def reset_peak(self):
        pathlib.Path(f"/proc/{self.process.pid}/clear_refs").write_text("5")


def report(*words):
    # In one piece, since several servers are tried at the same time.
    sys.stdout.write(" ".join(str(word) for word in words) + "\n")
    sys.stdout.flush()


def test():
    def one(_kind, _number, tasks):
        for _, trial in tasks:
            trial()

    # Each on servers of its own.
    kinds = {trial.__name__: {trial.__name__: trial} for trial in (test_build, test_settings, test_files, test_worlds, test_travel)}
    failed = share_out(kinds, one, TARGET / "server/took-test.json")
    for kind, _, error in failed:
        report("FAILED", f"{kind}:", error)
    if failed:
        sys.exit(1)


def test_build():
    server = Server(trial="-build")
    version = rf"Version {re.escape(VERSION)}, native, on Soulshale \S+ for Minecraft \d"
    for name in ("worlds", "soulworlds", "wo"):
        report("ok ", server.ask(f"{name} version", version))
    report("ok ", server.ask("worlds version", "https://github.com/hthoene/SoulWorlds"))
    # A text of the library, and the marked line.
    report("ok ", server.ask("worlds version nonsense", "worlds version nonsense ← here"))
    settings = (server.folder / "plugins" / ID / "config.toml").read_text()
    for line in ("short-names = true", 'prefix = "SoulWorlds"', 'name = "#e6b04a"'):
        if f"\n{line}\n" not in settings:
            sys.exit(f"config.toml lacks {line}:\n{settings}")
    server.stop()
    server.start()
    report("ok ", server.ask("worlds version", version))
    server.stop()
    report("ok ", "stopped")


def test_settings():
    """A setting that takes a name away, and a mistake that holds up nothing."""
    text = '[commands]\nshort-names = false\n[colors]\nvalue = "reddish"\n'
    server = Server(trial="-settings", files={"config.toml": text})
    report("ok ", server.wait_for(r"config\.toml:\d+: colors\.value", 10))
    report("ok ", server.ask("wo version", "Unknown or incomplete command"))
    report("ok ", server.ask("worlds version", "Version "))
    server.stop()


def test_files():
    """Changes by hand and by commands, a damaged file of worlds, and another name for the command."""
    arena = "[worlds.arena]\nenvironment = 'normal'\n"
    files = {"worlds.toml": "[worlds.arena\n", "config.toml": 'commands.extra-names = ["welten"]\n'}
    server = Server(trial="-files", files=files)
    own = server.folder / "plugins" / ID
    report("ok ", server.wait_for(r"worlds\.toml:1: ", 10))
    report("ok ", server.ask("welten version", "Version "))
    if (own / "worlds.toml").read_text() != files["worlds.toml"]:
        sys.exit("a damaged file was written over")
    (own / "worlds.toml").write_text(arena + "pvp = false\n")
    report("ok ", server.ask("worlds reload", "arena is new"))
    report("ok ", server.ask("worlds config messages.prefix", "messages.prefix is"))
    report("ok ", server.ask("worlds config messages.prefix My Worlds", 'is now "My Worlds"'))
    report("ok ", server.ask("worlds config commands.short-names false", "Only after a restart"))
    server.stop()
    server.start()
    report("ok ", server.ask("worlds config messages.prefix", '"My Worlds"'))
    report("ok ", server.ask("wo version", "Unknown or incomplete command"))
    server.stop()


def test_worlds():
    """Showing and changing worlds: at once in force, soon in the file, and there after a restart."""
    arena = "# mine\n[worlds.arena]\nname = 'Arena'\nenvironment = 'normal'\n"
    server = Server(trial="-worlds", files={"worlds.toml": arena, "config.toml": "misc.global-debug = 3\n"})
    file = server.folder / "plugins" / ID / "worlds.toml"
    for command, answer in {
        "worlds": "/worlds create",
        "worlds help modify": "Permission: soulworlds.core.modify",
        "worlds list": "Arena · normal · cannot be loaded",
        "worlds list --filter ^x": "Nothing fits",
        "worlds generators": "void · ",
        "worlds who world": "Nobody is in world.",
        "worlds whoall": "Nobody is in the game",
        "worlds modify arena set pvp maybe": "arena set pvp maybe ← here",
        "worlds modify arena set alias &aThe Hall": "alias of Arena is now &aThe Hall",
        "worlds modify arena set pvp no": "pvp of Arena is now false",
        "worlds info the\\ hall --filter pvp": "pvp: false",
        "worlds confirm": "There is nothing to confirm",
        "worlds debug": "Worlds: 4 known, 3 of them loaded",
    }.items():
        report("ok ", server.ask(command, re.escape(answer)))
    start = len(server.lines)
    server.say("worlds modify arena set hunger no")
    report("ok ", server.wait_for("minecraft:arena has changed", 10, start))
    report("ok ", server.wait_for(r"worlds\.toml is written", 10, start))
    text = file.read_text()
    if not text.startswith("# mine") or "pvp = false" not in text or "hunger = false" not in text:
        sys.exit(f"worlds.toml lacks a change:\n{text}")
    server.say("worlds modify arena reset pvp")
    server.stop()
    if "pvp = true" not in file.read_text():
        sys.exit("a change right before the end was lost")
    server.start()
    report("ok ", server.ask("worlds info arena --filter hunger", "hunger: false"))
    server.stop()


def test_travel():
    program = tester.build(ROOT, CACHE) / "player"
    trial_travel.test(lambda files: Server(trial="-travel", files=files), program, report)


def measure(commands):
    server = Server()
    for command in commands:
        server.reset_peak()
        before = server.memory_mb("VmRSS")
        start = len(server.lines)
        server.process.stdin.write(command + "\n")
        server.process.stdin.flush()
        # `tick query` covers the last 100 ticks, so they shall all be ticks after the command.
        time.sleep(5.5)
        for line in server.lines[start:]:
            print("   ", line)
        ticks = server.ask("tick query", r"[Pp]ercentiles")
        print(f"{command}: {ticks.split(': ', 1)[1]}")
        print(f"{command}: peak memory {server.memory_mb('VmHWM')} MiB, {before} MiB before", flush=True)
    server.stop()


def main():
    match sys.argv[1:]:
        case ["run" | "test" as mode]:
            commands = []
        case ["measure" as mode, *commands] if commands:
            pass
        case _:
            sys.exit(__doc__)
    # Once for all servers that start side by side, and before the build takes its time.
    server_program()
    if not os.environ.get("SKIP_BUILD"):
        subprocess.run([ROOT / "scripts/package.sh", "--native"], check=True)
    if mode == "run":
        Server(console=True).process.wait()
    elif mode == "test":
        test()
    else:
        measure(commands)


if __name__ == "__main__":
    main()
