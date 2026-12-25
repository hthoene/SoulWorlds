#!/usr/bin/env python3
"""What the rules of a world cost: SoulWorlds' share of the ticks without and with rules, and the
longest tick while thousands of beings are removed beside players.

usage: measure_rules.py [<rounds> [<players>]]       10 rounds and 20 players without

The players walk about in the world that has the rules, too far from the beings to see them: telling
players about thousands of beings costs the server many times what is measured here. The figures of
the profile contain 2 calls in each tick of the clock of `/worldstrial`. Uses the package of scripts/trial_works.py in
dist/. A busy machine makes ticks longer, so its load belongs to the result.
"""

import os
import re
import statistics
import sys
import threading
import time

import tester
import trial_rules
import trial_works
from measure_works import Many
from project import ID, ROOT
from server import CACHE

SECONDS = 10
DOUBLED = 12
RULES = {
    "hunger": "false",
    "auto-heal": "false",
    "pvp": "false",
    "allow-weather": "false",
    "allow-advancement-grant": "false",
    "portal-form": "none",
    "allow-flight": "true",
}


def share(server):
    """What the server's own profile says about SoulWorlds."""
    start = len(server.lines)
    server.say(f"soulshale profile {SECONDS}")
    server.wait_for("Report: profile", SECONDS + 10, start)
    report = max((server.folder / "profiles").glob("*.txt")).read_text().splitlines()
    ours = [" ".join(line.split()) for line in report if ID in line.lower()]
    return ours or ["not called"]


def main():
    rounds, players = [int(word) for word in sys.argv[1:]] + [10, 20][len(sys.argv) - 1 :]
    program = tester.build(ROOT, CACHE) / "player"
    trial = trial_rules.begin(trial_works.Worlds, "-measure-rules")
    server = trial.server
    start = len(server.lines)
    many = Many(program, server, players)
    server.wait_for(rf"Walker{players - 1}\[.*logged in", 10, start)
    trial.do("tp @a e:arena:8,-60,8", "have arrived")
    threading.Thread(target=many.walk, daemon=True).start()
    trial.inside("time set midnight")
    trial.ask("worlds debug", "All handlers rest")
    without = share(server)
    for name, value in RULES.items():
        trial.modify(name, value)
    trial.do("entity-spawn-config modify arena monster set exceptions husk", "is now")
    with_rules = share(server)

    trial.inside("forceload add 400 400", "force loaded")
    took = {"nothing": [], "removing": []}
    ticks, removed = [], 0

    def longest(what):
        found = re.search(r"longest tick ([\d.]+) ms", server.ask("worldstrial ticks", "longest tick"))
        if what:
            took[what].append(float(found[1]))

    def now():
        return int(re.search(r"tick (\d+)", server.ask("worldstrial now", "this is tick"))[1])

    for _ in range(rounds):
        trial.inside("summon item_display 408 -60 408 {Tags:[many]}", "Summoned new")
        for _ in range(DOUBLED):
            trial.inside(
                "execute as @e[tag=many,distance=0..] run summon item_display 408 -60 408 {Tags:[many]}",
                "Summoned new",
            )
        time.sleep(0.5)
        longest(None)
        time.sleep(0.5)
        longest("nothing")
        begun = now()
        done = server.ask("worlds purge-all-entities arena misc", "Beings removed from arena", 20)
        ticks.append(now() - begun)
        longest("removing")
        removed = int(re.search(r"arena: (\d+)", done)[1])
    server.stop()
    print(f"load {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors, {rounds} rounds, {players} players")
    print("without rules:", *without, sep="\n  ")
    print("with rules:", *with_rules, sep="\n  ")
    for what, all_ticks in took.items():
        print(f"{what:9} median {statistics.median(all_ticks):6.2f} ms, longest {max(all_ticks):6.2f} ms")
    print(f"{removed} beings gone after {statistics.median(ticks):.0f} ticks, at most {max(ticks)}")


if __name__ == "__main__":
    main()
