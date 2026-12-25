#!/usr/bin/env python3
"""Killed while `unload(true)` writes a world: is anything lost or there twice?

usage: SERVER=… PLAYER=… torn.py <folder> <slow|real> <tries>

Nine goods, one of each. Functions move them between the player and a chest in the world that goes, until it
goes, and between the player and a chest in the main world after that. Each function takes and puts in one go.
However the server ends, each has to be there once after the next start."""
import pathlib
import random
import re
import sys
import time

from drive import Server

GOODS = [f"{colour}_wool" for colour in "white orange magenta lime pink gray cyan purple blue".split()]
WORLDS = {"far": "minecraft:torn", "near": "minecraft:overworld"}


def pack(folder):
    root = folder / "world/datapacks/trial"
    functions = root / "data/trial/function"
    functions.mkdir(parents=True)
    (root / "pack.mcmeta").write_text('{"pack":{"description":"trial","pack_format":101,"min_format":88,"max_format":999}}')
    for at, goods in enumerate(GOODS):
        for where, world in WORLDS.items():
            # With what is known to lie there, not `from` the other place: a command for another world runs later
            # than its function, when the slot is already empty.
            chest = f"execute in {world} run item replace block 0 101 0 container.{at} with"
            mine = f"item replace entity Visitor hotbar.{at} with"
            (functions / f"{where}_put{at}.mcfunction").write_text(f"{chest} {goods}\n{mine} air\n")
            (functions / f"{where}_take{at}.mcfunction").write_text(f"{mine} {goods}\n{chest} air\n")


def tally(server):
    said = [server.ask("data get entity Visitor Inventory", "Visitor has the following")]
    for world in WORLDS.values():
        said.append(server.ask(f"execute in {world} run data get block 0 101 0 Items", "0, 101, 0 has the following|Found no"))
    return ["".join("pfn"[i] * line.count(f'minecraft:{goods}"') for i, line in enumerate(said)) for goods in GOODS]


def enter(server, first=False):
    visitor, many = server.player("Visitor"), server.player("Bot", 20)
    server.say("forceload add 0 0")
    if first:
        server.create("torn")
    else:
        server.trial("load torn", "event load minecraft:torn$")
    server.say("execute in minecraft:torn run forceload add 0 0")
    time.sleep(1.5)
    return visitor, many


def main(folder, disk, tries):
    server, out, bad = Server(folder, disk), [], 0
    server.process.kill()
    server.process.wait()
    pack(folder)
    server = Server(folder, disk, keep=True)
    held = enter(server, True)
    for world in WORLDS.values():
        server.say(f"execute in {world} run setblock 0 101 0 chest")
    for at, goods in enumerate(GOODS):
        server.say(f"item replace entity Visitor hotbar.{at} with {goods}")
    time.sleep(0.5)
    where = tally(server)
    print("at the start:", *where, flush=True)
    assert where == ["p"] * 9
    server.ask("save-all flush", "Saved the game")
    longest = 2.2
    for turn in range(tries):
        def swap(which, at):
            """The other way than the good lies, or nothing if it is in the other chest."""
            if where[at] == "p":
                where[at] = which[0]
                return f"function trial:{which}_put{at}"
            if where[at] == which[0]:
                where[at] = "p"
                return f"function trial:{which}_take{at}"

        for at in range(9):
            if where[at] == "n" and random.random() < 0.6:
                server.say(swap("near", at))
        for _ in range(12):
            if line := swap("far", random.randrange(9)):
                server.say(line)
            time.sleep(0.03)
        time.sleep(0.15)
        assert tally(server) == where, (tally(server), where)
        # The last one probably in the tick of the unload.
        server.say("execute in minecraft:torn run forceload remove all")
        start = len(server.lines)
        line = next((l for l in (swap("far", at) for at in random.sample(range(9), 9)) if l), None)
        server.process.stdin.write((line + "\n" if line else "") + "trial unload torn save\n")
        server.process.stdin.flush()
        asked = time.time()
        due = asked + (longest * 1.15 * (turn + 0.5) / tries)
        while time.time() < due:
            if any("event unload " in l for l in server.lines[start:]) and (line := swap("near", random.randrange(9))):
                server.say(line)
            time.sleep(0.03)
        server.process.kill()
        server.process.wait()
        said = " ".join(server.lines[start:])
        stage = "gone" if "gone torn" in said else "being written" if "event unload " in said else "asked"
        if gone := re.search(r"gone torn after (\d+) ms", said):
            longest = min(longest, max(0.15, int(gone[1]) / 1000 * 1.5))
        expected = list(where)
        server = Server(folder, disk, keep=True)
        held = enter(server)
        where = tally(server)
        whole = all(len(one) == 1 for one in where)
        bad += not whole
        print(f"{turn} killed {(due - asked) * 1000:5.0f} ms after the call, world {stage}: before {' '.join(expected)}, after the start {' '.join(where)}{'' if whole else '   WRONG'}", flush=True)
        if not whole:
            for at, goods in enumerate(GOODS):
                if where[at] == "":
                    server.say(f"item replace entity Visitor hotbar.{at} with {goods}")
            break
        server.ask("save-all flush", "Saved the game")
    server.process.kill()
    print(*[l for l in server.lines if re.search("ERROR|panick", l)], sep="\n")
    print(f"{bad} of {tries} wrong")


main(pathlib.Path(sys.argv[1]).resolve(), sys.argv[2], int(sys.argv[3]))
