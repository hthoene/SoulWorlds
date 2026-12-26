#!/usr/bin/env python3
"""The longest tick while worlds are created, loaded, unloaded, copied, made anew and so on, how long it takes until
somebody has arrived in a new one, and in how many ticks they are in a loaded one.

usage: measure_works.py [<rounds> [<players>]]       10 rounds without, and nobody else

So many players walk about in the main world meanwhile.

Uses the package of scripts/trial_works.py in dist/. A busy machine makes ticks longer: only the
median of many rounds says something, and its load belongs to the result.
"""

import contextlib
import os
import re
import statistics
import subprocess
import sys
import threading
import time

import tester
import trial_works
from project import ROOT
from server import CACHE
from trial_travel import Player

# Not by chance: a spawn in deep powder snow has no safe place, and nobody would arrive.
SEEDS = 1


class Many:
    """Players who walk up and down."""

    def __init__(self, program, server, count):
        command = [program, str(server.port), "Walker", "localhost", str(count)]
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        next(line for line in self.process.stdout if "ready" in line)
        threading.Thread(target=self.process.stdout.read, daemon=True).start()

    def walk(self):
        step = 0.2
        # They end with the server.
        with contextlib.suppress(BrokenPipeError):
            while True:
                self.process.stdin.write(f"walk {step} {step / 2} 100\n")
                self.process.stdin.flush()
                step = -step
                time.sleep(6)


def main():
    rounds, players = [int(word) for word in sys.argv[1:]] + [10, 0][len(sys.argv) - 1 :]
    server = trial_works.Worlds(trial="-measure", files={"config.toml": "misc.global-debug = 1\ncommand.confirm-mode = 'disable_console'\n"})
    program = tester.build(ROOT, CACHE) / "player"
    took, seconds, ticks_until = {}, [], []
    others = Many(program, server, players) if players else None
    anna = Player(program, server, "Anna")
    walk = threading.Thread(target=others.walk, daemon=True) if others else None
    if walk:
        walk.start()

    def one(what, line, pattern):
        server.ask("worldstrial ticks", "longest tick")
        start = len(server.lines)
        if line:
            server.say(f"worlds {line}")
            server.wait_for(pattern, 10, start)
        longest(what)

    def longest(what):
        # What the server does right after it counts as well.
        time.sleep(0.3)
        ms = re.search(r"longest tick ([\d.]+) ms", server.ask("worldstrial ticks", "longest tick"))
        took.setdefault(what, []).append(float(ms[1]))

    def arrive(line, done, world):
        """Somebody sets out as soon as the world is opening."""
        server.ask("worldstrial ticks", "longest tick")
        start, began = len(server.lines), time.monotonic()
        server.say(f"worlds {line}")
        server.wait_for("has changed, Opening", 10, start)
        server.say(f"worlds tp Anna {world}")
        server.wait_for(f"Anna is in {world} now", 20, start)
        seconds.append((line.split()[0], time.monotonic() - began))
        server.wait_for(done, 10, start)
        longest(f"{line.split()[0]} + go")

    def jump(world):
        """The ticks from the command until somebody is in a world that is loaded."""
        start = len(server.lines)
        server.say(f"worldstrial now\nworlds tp Anna {world}")
        now = re.search(r"this is tick (\d+)", server.wait_for("this is tick", 10, start))
        there = re.search(r"in tick (\d+)", server.wait_for("Anna changes the world", 10, start))
        server.wait_for(f"Anna is in {world} now", 10, start)
        return int(there[1]) - int(now[1])

    def home():
        server.ask("worlds tp Anna overworld", "Anna is in world now")

    for number in range(rounds + 1):
        if number == 1:
            # The first of each is slower: nothing has been read or compiled yet.
            took.clear()
            seconds.clear()
            ticks_until.clear()
        name = f"w{number}"
        one("nothing", None, None)
        one("create", f"create {name} normal --seed {SEEDS + number}", f"{name} is ready")
        one("unload", f"unload {name}", f"{name} is unloaded")
        one("load", f"load {name}", f"{name} is loaded")
        one("unload", f"unload {name}", f"{name} is unloaded")
        arrive(f"load {name}", f"{name} is loaded", name)
        # Else the chunks go with the last player.
        server.ask("execute at Anna run forceload add ~-20 ~-20 ~20 ~20", "force loaded")
        for _ in range(3):
            home()
            ticks_until.append(jump(name))
        home()
        one("remove", f"remove {name}", f"{name} is not known")
        one("import", f"import {name} normal", f"{name} is known now")
        one("drop", f"unload {name} --no-save", f"{name} is unloaded")
        arrive(f"create n{number} normal --seed {SEEDS + number}", f"n{number} is ready", f"n{number}")
        home()
        one(None, f"remove n{number}", f"n{number} is not known")
        one("load", f"load {name}", f"{name} is loaded")
        one("clone", f"clone {name} c{number}", f"c{number} is there")
        server.settled()
        one("regenerate", f"regen {name} --seed {number}", f"{name} is new")
        one("exchange", f"restore {name} exchange", f"{name} is back")
        one("purge", f"purge-deleted {name}", "is gone for good")
        one("delete", f"delete {name}", f"{name} is deleted")
        one("restore", f"restore {name}", f"{name} is back")
        one("delete now", f"delete {name} --now", f"{name} is deleted for good")
    anna.leave()
    server.stop()
    print(f"load {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors, {rounds} rounds, {players} players")
    for what, ticks in took.items():
        if what:
            print(f"{what:11} median {statistics.median(ticks):6.2f} ms, longest {max(ticks):6.2f} ms")
    for kind in ("create", "load"):
        until = [time for what, time in seconds if what == kind]
        print(f"arrived after {kind}: median {statistics.median(until):.2f} s, longest {max(until):.2f} s")
    print(f"in a loaded world after {statistics.median(ticks_until):.0f} ticks, at most {max(ticks_until)}")


if __name__ == "__main__":
    main()
