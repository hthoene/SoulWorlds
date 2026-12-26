#!/usr/bin/env python3
"""What worlds that come and go by themselves cost: the processor time of a server where nothing
happens, with 20 loaded worlds and with 980 more that are only known, and the longest tick while one
world after the other is unloaded and opened again for a visitor.

usage: measure_rest.py [<rounds> [ticks]]       15 rounds without; `ticks` leaves out the first part

Uses the package of scripts/trial_works.py in dist/. A busy machine makes ticks longer: only the
median says something, and its load belongs to the result.
"""

import os
import pathlib
import re
import statistics
import sys
import time

import tester
import trial_works
from project import ROOT
from server import CACHE
from trial_rest import Rest

LOADED, KNOWN, SECONDS = 20, 980, 25


def worlds(known):
    """20 worlds that go after an hour, and more that nobody has loaded."""
    table = "[worlds.{0}]\nname = '{0}'\nenvironment = 'normal'\n{1}"
    lines = [table.format(f"rest{number}", "auto-load = false\nunload-empty-after = 60\n") for number in range(known)]
    return {"worlds.toml": "\n".join(lines)}


def processor(server):
    words = pathlib.Path(f"/proc/{server.process.pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(words[11]) + int(words[12])) / os.sysconf("SC_CLK_TCK")


def idle():
    """Side by side, so that what else the machine does counts for both."""
    servers = {known: trial_works.Worlds(trial=f"-idle-{known}", files=worlds(known)) for known in (0, KNOWN)}
    for server in servers.values():
        for number in range(LOADED):
            server.do(f"create w{number} normal --generator void", f"w{number} is ready", 30)
            server.say(f"worlds modify w{number} set unload-empty-after 60")
    time.sleep(8)
    before = {known: processor(server) for known, server in servers.items()}
    time.sleep(SECONDS)
    for known, server in servers.items():
        used = (processor(server) - before[known]) / SECONDS / 20 * 1e6
        count = len(server.worlds())
        print(f"{count} known worlds, {LOADED} loaded: {used:.0f} µs of processor time a tick, {server.memory_mb('VmRSS'):.0f} MB")
        server.stop()


def ticks(rounds):
    trial = Rest(trial_works.Worlds, "-rest-ticks", tester.build(ROOT, CACHE) / "player")
    server = trial.server
    trial.create("arena")
    trial.goes_after(1, "arena")
    trial.create("lobby")
    trial.joins("Anna")
    took = {"first way to a loaded world": [], "nothing": [], "unloading": [], "opening for a visitor": []}

    def longest(what, seconds=0.3):
        time.sleep(seconds)
        line = server.ask("worldstrial ticks", "longest tick")
        took[what].append(float(re.search(r"longest tick ([\d.]+) ms", line)[1]))

    # The first change of the world takes longer on every server, whoever has asked for it.
    time.sleep(2)
    server.ask("worldstrial ticks", "longest tick")
    trial.goes("Anna", "lobby", "0 -60 0")
    longest("first way to a loaded world")
    trial.goes("Anna", "overworld", "0 -60 0")
    for _ in range(rounds):
        time.sleep(2.5)
        server.ask("worldstrial ticks", "longest tick")
        longest("nothing", 0.8)
        start = len(server.lines)
        server.say("worldstrial skip 100")
        server.wait_for("Unloaded world arena", 20, start)
        longest("unloading")
        server.do("tp Anna arena", "Anna is in arena now", 20)
        longest("opening for a visitor")
        trial.goes("Anna", "overworld", "0 -60 0")
    for what, all_ms in took.items():
        print(f"{what}: median of the longest ticks {statistics.median(all_ms):.2f} ms, all of them {all_ms}")
    print(server.ask("worlds usage", "held up a tick"))
    server.stop()


if __name__ == "__main__":
    print(f"load {os.getloadavg()[0]:.0f} on {os.cpu_count()} threads")
    if sys.argv[2:] != ["ticks"]:
        idle()
    ticks(int(sys.argv[1]) if sys.argv[1:] else 15)
