#!/usr/bin/env python3
"""What SoulWorlds costs a server, by two servers side by side, one of them without it: processor time and
memory while nothing happens, how long the start takes, and the tick in which 100 players go to
another world at once, where they get another set of 41 full slots.

usage: measure_beside.py [idle | many | crowd] [<rounds>]       all, 3 rounds of the first two and 6 of the last

`many` compares 20 with 1,000 known worlds, 20 of them loaded.

Uses the release package of scripts/package.sh --native in dist/: that of scripts/trial_works.py has handlers
of its own in each tick and writes lines about each journey. What else the machine does counts for both alike,
so the difference says something and the single number does not.
"""

import os
import pathlib
import re
import statistics
import subprocess
import sys
import threading
import time

import tester
from project import ID, ROOT
from server import CACHE
from trial_works import Worlds

LOADED, KNOWN, SECONDS, PAIRS = 20, 1000, 10, 3
PLAYERS, AT_ONCE = 100, 10
SETS = "[groups.default]\nworlds = ['overworld', 'the_end']\nshares = ['all']\n[groups.deep]\nworlds = ['the_nether']\nshares = ['all']\n"


class Bare(Worlds):
    """The same server without SoulWorlds."""

    def start(self, console=False, waits=True):
        (self.folder / "plugins" / f"{ID}.soul").unlink(missing_ok=True)
        super().start(console, waits)


def table(known):
    """Worlds nobody has loaded, beside those that are made."""
    line = "[worlds.k{0}]\nname = 'k{0}'\nenvironment = 'normal'\nauto-load = false\n"
    return {"worlds.toml": "\n".join(line.format(number) for number in range(known - LOADED))}


def processor(server):
    """The time of all threads in seconds, in ns and not in the 10 ms of `stat`."""
    all_of_it = 0
    for file in pathlib.Path(f"/proc/{server.process.pid}/task").glob("*/schedstat"):
        all_of_it += int(file.read_text().split()[0])
    return all_of_it / 1e9


def own_memory(server):
    """In MB, without the files it has mapped; and how much of it is the library of the plugin, whose
    addresses the system writes in while it loads."""
    whole = library = 0
    is_library = False
    for line in pathlib.Path(f"/proc/{server.process.pid}/smaps").read_text().splitlines():
        if re.match(r"[0-9a-f]+-[0-9a-f]+ ", line):
            is_library = ID in line
        elif line.startswith("Anonymous:"):
            whole += int(line.split()[1])
            library += is_library * int(line.split()[1])
    return whole / 1024, library / 1024


def all_open(server):
    """Until the loaded worlds are there."""
    while sum("Loaded world w" in line for line in list(server.lines)) < LOADED:
        time.sleep(0.02)


def idle(rounds, kinds):
    """Several of each kind at once, which is quicker and has the same load for all."""
    took = {kind: {"start": [], "own MB": [], "library MB": [], "µs a tick": []} for kind in kinds}
    servers = [(kind, make(f"-idle-{kind.split()[0]}-{number}")) for number in range(PAIRS) for kind, make in kinds.items()]
    for kind, server in servers:
        if "known" in kind:
            for number in range(LOADED):
                server.do(f"create w{number} normal --generator void", f"w{number} is ready", 30)
    for number in range(rounds + 1):
        for _, server in servers:
            server.stop()
        # One after the other, so that they do not hold each other up.
        for kind, server in servers:
            began = time.monotonic()
            server.start()
            if "known" in kind:
                all_open(server)
            if number:
                took[kind]["start"].append(time.monotonic() - began)
        if not number:
            continue
        time.sleep(5)
        before = [processor(server) for _, server in servers]
        time.sleep(SECONDS)
        for (kind, server), since in zip(servers, before, strict=True):
            took[kind]["µs a tick"].append((processor(server) - since) / SECONDS / 20 * 1e6)
            whole, library = own_memory(server)
            took[kind]["own MB"].append(whole)
            took[kind]["library MB"].append(library)
    for _, server in servers:
        server.stop()
    for kind, whats in took.items():
        for what, all_of_it in whats.items():
            print(f"{kind:11} {what:10} median {statistics.median(all_of_it):8.2f}, all {[round(one, 2) for one in all_of_it]}")


def crowd(rounds):
    program = tester.build(ROOT, CACHE) / "player"
    servers = {"without": Bare(trial="-beside-bare"), "with": Worlds(trial="-beside-with", files={"groups.toml": SETS})}
    programs = []
    for server in servers.values():
        server.say("defaultgamemode survival")
        # Alike for both: game mode and effects go with the world only where SoulWorlds is, so nobody may need
        # them to stay alive among 99 others and without monsters.
        for world in ("overworld", "the_nether"):
            for line in ("difficulty peaceful", "gamerule spawn_mobs false", "gamerule max_entity_cramming 0"):
                server.say(f"execute in minecraft:{world} run {line}")
        server.say("forceload add -32 -32 47 47")
        server.say("execute in minecraft:the_nether run forceload add -32 -32 47 47")
        for part in range(PLAYERS // AT_ONCE):
            command = [program, str(server.port), f"P{part}x", "127.0.0.1", str(AT_ONCE)]
            one = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            next(line for line in one.stdout if "ready" in line)
            threading.Thread(target=one.stdout.read, daemon=True).start()
            programs.append(one)
    time.sleep(5)

    def fill(server, item):
        for slot in range(36):
            server.say(f"item replace entity @a container.{slot} with {item} {slot + 1}")
        for slot, piece in {"head": "helmet", "chest": "chestplate", "legs": "leggings", "feet": "boots"}.items():
            server.say(f"item replace entity @a armor.{slot} with iron_{piece}")
        server.say("item replace entity @a weapon.offhand with shield")

    def go(server, world):
        server.ask(f"execute in minecraft:{world} run tp @a 4.0 100 4.0", f"Teleported {PLAYERS} ")

    def worst(server):
        """`tick query` covers the last 100 ticks."""
        line = server.ask("tick query", r"[Pp]ercentiles")
        return [float(ms) for ms in re.findall(r"([\d.]+) ?ms", line)]

    for server in servers.values():
        for world in ("the_nether", "overworld"):
            server.ask(f"execute in minecraft:{world} run fill 0 99 0 8 99 8 stone", "filled|No blocks", 30)
    for world in ("the_nether", "overworld", "the_nether", "overworld"):
        for server in servers.values():
            go(server, world)
        time.sleep(2)
        for server in servers.values():
            fill(server, "stone" if world == "overworld" else "dirt")
        time.sleep(1)
    # Only the package of the trials knows this one; there it begins to count anew.
    servers["with"].ask("worldstrial took", "changes took|Unknown")
    took = {kind: {"with a journey": [], "nothing": []} for kind in servers}
    for number in range(rounds):
        time.sleep(5.5)
        for kind, server in servers.items():
            took[kind]["nothing"].append(worst(server)[-1])
        for server in servers.values():
            go(server, "overworld" if number % 2 else "the_nether")
        time.sleep(4)
        for kind, server in servers.items():
            took[kind]["with a journey"].append(worst(server)[-1])
    for kind, all_of_it in took.items():
        for what, ms in all_of_it.items():
            print(f"{kind:8} {what:15} P99 of 100 ticks: median {statistics.median(ms):6.1f} ms, all {ms}")
    print(servers["with"].ask("worldstrial took", "changes took|Unknown"))
    print(servers["with"].ask("worlds usage", "held up a tick"))
    for kind, server in servers.items():
        for name in ("P0x0", "P9x9"):
            count = server.ask(f"data get entity {name} Inventory", "entity data: ").count("count:")
            print(f"{kind}: {name} carries {count} stacks of 36")
    for one in programs:
        one.stdin.close()
    for server in servers.values():
        server.stop()


if __name__ == "__main__":
    words = sys.argv[1:]
    parts = [word for word in words if not word.isdigit()] or ["idle", "many", "crowd"]
    rounds = next((int(word) for word in words if word.isdigit()), None)
    for part in parts:
        print(f"{part}: load {os.getloadavg()[0]:.0f} on {os.cpu_count()} threads")
        if part == "idle":
            idle(rounds or 3, {"without": lambda trial: Bare(trial=trial), "with": lambda trial: Worlds(trial=trial)})
        elif part == "many":
            idle(rounds or 3, {f"{known} known": lambda trial, known=known: Worlds(trial=trial, files=table(known)) for known in (LOADED, KNOWN)})
        else:
            crowd(rounds or 6)
        print(f"load {os.getloadavg()[0]:.0f}")
