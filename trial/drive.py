#!/usr/bin/env python3
"""Runs the trial on real servers.

usage: SERVER=<soulshale> PLAYER=<SoulGuard's test player> drive.py <folder for the runs> <case>...

cases: ticks:<fast|real|slow>:<idle|busy>[:<rounds>]   what each operation costs the server's thread
       settle:<disk>    a visited world unloaded at once and later
       count            instructions of the server's thread, under valgrind; for callgrind_annotate
       names, kill, identity, copy, closing, again, player    the other lines of section 16
Needs target/release/libworldstrial.so and disk.so (gcc -shared -fPIC -O2 -o disk.so disk.c).
Each case has a server of its own and all run side by side, so name only as many as the machine can take.
"""

import concurrent.futures
import gzip
import hashlib
import os
import pathlib
import random
import re
import shutil
import socket
import statistics
import subprocess
import sys
import threading
import time

HERE = pathlib.Path(__file__).resolve().parent
SYNC = {"fast": "100", "real": None, "slow": "30000"}
DIMS = "world/dimensions/minecraft"
SETTINGS = """online-mode=false
level-type=minecraft\\:flat
level-seed=1
gamemode=creative
force-gamemode=true
allow-flight=true
spawn-protection=0
spawn-monsters=false
max-tick-time=-1
view-distance=8
simulation-distance=6
chat-spam-threshold-seconds=0
command-spam-threshold-seconds=0
pause-when-empty-seconds=-1
max-players=100
"""
PLUGIN = HERE / "plugin.toml", HERE / "target/release/libworldstrial.so"


class Lines:
    """What a program says, line by line."""

    def __init__(self, command, log, **more):
        self.lines, self.news = [], threading.Condition()
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", **more)
        threading.Thread(target=self.read, args=[log], daemon=True).start()

    def read(self, log):
        with open(log, "a") as out:
            for line in self.process.stdout:
                line = re.sub(r"\x1b\[[0-9;]*m", "", line.rstrip())
                print(line, file=out, flush=True)
                with self.news:
                    self.lines.append(line)
                    self.news.notify_all()
        with self.news:
            self.news.notify_all()

    def say(self, line):
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()

    def wait(self, pattern, seconds=90, start=0, must=True):
        find = lambda: next((l for l in self.lines[start:] if re.search(pattern, l)), None)
        with self.news:
            if self.news.wait_for(find, seconds):
                return find()
        if must:
            raise RuntimeError(f"no line like {pattern!r}, last: " + "\n".join(self.lines[-8:]))

    def ask(self, line, pattern, seconds=90, must=True):
        start = len(self.lines)
        self.say(line)
        return self.wait(pattern, seconds, start, must)


class Server(Lines):
    def __init__(self, folder, disk="real", keep=False, under=()):
        self.folder, self.disk = folder, disk
        if not keep:
            shutil.rmtree(folder, ignore_errors=True)
            own = folder / "plugins/worldstrial"
            own.mkdir(parents=True)
            for file in PLUGIN:
                shutil.copy(file, own)
            (folder / "eula.txt").write_text("eula=true\n")
        while True:
            self.port = random.randrange(10000, 32000)
            with socket.socket() as free:
                if free.connect_ex(("127.0.0.1", self.port)):
                    break
        (folder / "server.properties").write_text(f"server-port={self.port}\n{SETTINGS}")
        env = os.environ | {"LD_PRELOAD": str(HERE / "disk.so"), "SOULSHALE_PERFORMANCE__THREADS__COMPUTE_IDLE": "false", "SOULSHALE_PERFORMANCE__THREADS__COMPUTE_NICE": "0"}
        if SYNC[disk]:
            env["TRIAL_SYNC_US"] = SYNC[disk]
        super().__init__([*under, os.environ["SERVER"]], folder / "console.log", cwd=folder, env=env)
        self.wait(r"Done \(", 400)

    def player(self, name, *count):
        one = Lines([os.environ["PLAYER"], str(self.port), name, *(["localhost", *map(str, count)] if count else [])], self.folder / f"{name}.log")
        one.wait(" ready| at ")
        return one

    def trial(self, line, pattern, **more):
        return self.ask(f"trial {line}", "trial: " + pattern, **more)

    def create(self, name, kind="normal", generator="-", seed="-"):
        self.trial(f"create {name} {kind} {generator} {seed}", f"event load minecraft:{name}$")

    def gone(self, name, how="save", then=""):
        self.trial(f"unload {name} {how}{then and ' then ' + then}", f"gone {name} ")

    def stop(self):
        self.say("stop")
        self.process.wait(120)

    def is_gold(self, world):
        self.say(f"execute in minecraft:{world} run forceload add 0 0")
        for _ in range(100):
            if self.ask(f"execute in minecraft:{world} if loaded 0 100 0", "Test (passed|failed)").endswith("passed"):
                break
            time.sleep(0.2)
        else:
            raise RuntimeError(f"no chunk in {world}")
        found = self.ask(f"execute in minecraft:{world} if block 0 100 0 gold_block", "Test (passed|failed)")
        self.say(f"execute in minecraft:{world} run forceload remove all")
        return found.endswith("passed")


def visit(server, player, world, seconds, gold=True):
    """Somebody looks at a world and changes something there, as builders do."""
    start = len(player.lines)
    server.say(f"trial send Visitor minecraft:{world} 101")
    player.wait(r" at 0\.5 101", 60, start)
    time.sleep(seconds)
    if gold:
        server.ask(f"execute in minecraft:{world} run fill -24 100 -24 24 100 24 gold_block", "filled|fill")
    start = len(player.lines)
    server.say("trial send Visitor minecraft:overworld -59")
    player.wait(r" at 0\.5 -59", 60, start)


KINDS = {"normal": ("normal", "-"), "nether": ("nether", "-"), "flat": ("normal", "flat")}


def ticks(folder, disk, load, rounds="10"):
    server = Server(folder, disk)
    visitor = server.player("Visitor")
    many = None
    if load == "busy":
        many = server.player("Bot", 20)
        for at in range(0, 300):
            server.say(f"summon {('cow', 'zombie_villager', 'sheep')[at % 3]} {at % 20 * 3 - 30} -60 {at // 20 * 3 - 20}")
    walks = iter(range(10**6))

    def walk():
        if many:
            many.say(f"walk {0.2 if next(walks) % 2 else -0.2} 0.05 200")

    for _ in range(2):
        walk()
        time.sleep(5)
    server.trial("mark rest", "mark rest$")
    for _ in range(4):
        walk()
        time.sleep(5)
    server.trial("mark rested", "mark rested$")
    for turn in range(int(rounds)):
        for kind, (environment, generator) in KINDS.items():
            walk()
            name = f"{kind}{turn}"
            aside = "aside " if turn % 2 else ""
            server.trial(f"{aside}create {name} {environment} {generator} -", f"event load minecraft:{name}$")
            visit(server, visitor, name, 1.5)
            server.gone(name, "save", f"move {folder}/moved")
            server.trial(f"move {folder}/moved {DIMS}/{name}", "move .* ok")
            server.trial(f"{aside}load {name}", f"event load minecraft:{name}$")
            time.sleep(0.5)
            server.gone(name, "drop" if turn % 3 == 2 else "save", "delete")
            time.sleep(0.5)
    server.ask(f"trial dump {folder}/ticks.csv", "trial: dumped")
    server.stop()
    return analyse(folder)


# What the server's thread used: wall processor queue syncs sync opens writes renames removes files syncs-of-all.
def numbers(text):
    return [int(n) for n in text.split(",")]


def analyse(folder):
    """The dearest tick of each operation, as `first part of the tick`: there the server opens and unloads."""
    out, rows, windows, calls, now, seen = [], {}, [], {}, {}, {}
    for line in open(folder / "ticks.csv"):
        if line.startswith("tick,"):
            part = line.rstrip().split(",")
            if len(part) >= 38:
                rows[int(part[1])] = int(part[3]), numbers(",".join(part[4:15])), numbers(",".join(part[15:26]))
            continue
        _, tick, _, text = line.rstrip().split(",", 3)
        tick, words = int(tick), text.split(" ")
        kind = lambda name: re.sub(r"\d+$", "", name.removeprefix("minecraft:"))
        if words[0] in ("create", "load", "unload", "move", "delete") and " ok " in text:
            cost = numbers(words[words.index("ok") + 1])
            aside = words[0] in ("create", "load") and int(re.search(r"\d+$", words[1])[0]) % 2
            what = f"{words[0]}{' aside' if aside else ''}"
            if words[0] == "unload":
                turn = seen[words[1]] = seen.get(words[1], 0) + 1
                what = "unload changed" if turn == 1 else "unload unsaved" if int(re.search(r"\d+$", words[1])[0]) % 3 == 2 else "unload clean"
            calls.setdefault(what, []).append(cost)
            now[words[1]] = what, tick
        if words[:2] in (["event", "load"], ["mark", "rested"]) or words[0] == "gone":
            name = {"event": words[-1].removeprefix("minecraft:"), "gone": words[1]}.get(words[0], "rest")
            if name in now:
                what, since = now.pop(name)
                windows.append((what, kind(name), since, tick + 1))
        if words == ["mark", "rest"]:
            now["rest"] = "rest", tick
    groups = {}
    for what, kind, since, until in windows:
        inside = [rows[t] for t in range(since, until + 1) if t in rows]
        if what == "rest":
            for row in inside:
                groups.setdefault((what, kind), []).append((row, row[0], row[1][0] - row[1][2] > 5000))
        elif inside:
            worst = max(inside, key=lambda row: row[1][0])
            long_ones = sum(row[1][0] - row[1][2] > 5000 for row in inside)
            groups.setdefault((what, kind), []).append((worst, max(row[0] for row in inside), long_ones))
    ms = lambda values: f"{statistics.median(values) / 1000:7.2f} {max(values) / 1000:7.2f}"
    out.append("ms, median and most:      n | first part of the tick | without queue | processor | own sync | opens writes, syncs of all | parts above 5 ms | whole tick")
    for (what, kind), all_ in sorted(groups.items()):
        first = [row[1] for row, *_ in all_]
        out.append(
            f"{what:15} {kind:7} {len(first):4} | {ms([f[0] for f in first])} | {ms([f[0] - f[2] for f in first])} | {ms([f[1] for f in first])} | {ms([f[4] for f in first])} | "
            + " ".join(f"{statistics.median([f[at] for f in first]):.0f}" for at in (5, 6, 10))
            + f" | {sum(one[2] for one in all_)} | {ms([one[1] for one in all_])}"
        )
    out.append("the call itself")
    for what, all_ in sorted(calls.items()):
        out.append(f"{what:21} {len(all_):4} | {ms([c[0] for c in all_])} | {ms([c[0] - c[2] for c in all_])} | {ms([c[1] for c in all_])} | {ms([c[4] for c in all_])} | " + " ".join(f"{statistics.median([c[at] for c in all_]):.0f}" for at in (3, 5, 6)))
    return "\n".join(out)


def pieces(file):
    """For each operation of a run: `what, kind, longest piece, ms until it was done, ticks meanwhile, longest way
    from one tick's end to the next`. A piece is a stretch of the server's thread without the ticks of the worlds:
    the first part of a tick (opening, ending an unload; in the old servers the unload too) and what follows
    `WORLD_UNLOAD` in the same tick. Each is `without queue, processor, waited, queue`, in ms."""
    rows, open_, out, seen = {}, {}, [], {}
    for line in open(file):
        if line.startswith("tick,"):
            part = line.rstrip().split(",")
            if len(part) == 38:
                part[37:] = ["0"] * 11
            if len(part) == 48:
                rows[int(part[1])] = int(part[2]), *(numbers(",".join(part[at:at + 11] if part[at] else ["0"] * 11)) for at in (4, 15, 26, 37))
            continue
        _, tick, at, text = line.rstrip().split(",", 3)
        tick, at, words = int(tick), int(at), text.split(" ")
        name = words[1] if len(words) > 1 else ""
        turn = int(re.search(r"\d*$", name)[0] or 0)
        if words[0] in ("create", "load", "unload") and " ok " in text:
            what = words[0]
            if what == "unload":
                seen[name] = seen.get(name, 0) + 1
                what = "unload changed" if seen[name] == 1 else "unload unsaved" if turn % 3 == 2 else "unload clean"
            open_[name] = what, tick, at
        elif words[:2] == ["mark", "rest"]:
            open_["rested"] = "rest", tick, at
        elif words[:2] in (["event", "load"], ["mark", "rested"]) or words[0] == "gone":
            name = words[-1].removeprefix("minecraft:") if words[0] == "event" else name
            if name in open_:
                out.append((*open_.pop(name), tick, at, re.sub(r"\d+$", "", name)))
    result = []
    split = lambda u: ((u[0] - u[2]) / 1000, u[1] / 1000, max(0, u[0] - u[1] - u[2]) / 1000, u[2] / 1000)
    for what, since, began, until, ended, kind in out:
        inside = [rows[t] for t in range(since, until + 1) if t in rows]
        if not inside:
            continue
        every = [split(r[1]) for r in inside] + [split(r[4]) for r in inside if r[4][0]]
        ends = [rows[t][0] for t in range(since - 1, until + 2) if t in rows]
        apart = max((b - a for a, b in zip(ends, ends[1:])), default=0) / 1000
        if what == "rest":
            result += [(what, "-", one, 0, 1, 0) for one in every]
        else:
            result.append((what, kind, max(every), (ended - began) / 1000, until - since, apart))
    return result


def compare(root):
    """All runs `<build>.<round>/ticks-<disk>-<load>*` below `root`, each build beside the other."""
    groups, out = {}, []
    for file in sorted(root.glob("*.*/ticks-*/ticks.csv")):
        build = file.parent.parent.name.split(".")[0]
        _, disk, load = file.parent.name.split("-")[:3]
        for what, kind, *rest in pieces(file):
            groups.setdefault((what, kind, disk, load, build), []).append(rest)
    out.append("longest piece in ms      disk load build |   n | without queue: median, 90 %, most | processor: median, most | waited: least, median, most | above 5 ms: all, processor | done after, median, most | ticks | tick to tick: median, most")
    for key, all_ in sorted(groups.items()):
        at = lambda i: sorted(one[0][i] for one in all_)
        whole, cpu, waited = at(0), at(1), at(2)
        mid = statistics.median
        out.append(f"{key[0]:15} {key[1]:7} {key[2]:5} {key[3]:5} {key[4]:4} | {len(all_):4} | {mid(whole):8.2f} {whole[int(len(whole) * 0.9)]:8.2f} {whole[-1]:8.2f} | {mid(cpu):7.2f} {cpu[-1]:7.2f} | {waited[0]:7.2f} {mid(waited):8.2f} {waited[-1]:8.2f} | {sum(v > 5 for v in whole):3} {sum(v > 5 for v in cpu):3} | {mid(o[1] for o in all_):7.0f} {max(o[1] for o in all_):7.0f} | {mid(o[2] for o in all_):4.0f} | {mid(o[3] for o in all_):6.0f} {max(o[3] for o in all_):6.0f}")
    return "\n".join(out)


def tree(folder):
    return {str(f.relative_to(folder)): hashlib.sha256(f.read_bytes()).hexdigest()[:12] for f in sorted(folder.rglob("*")) if f.is_file()}


def about(server, world):
    return server.trial(f"about {world}", f"{world} uid|about {world}").split("trial: ")[1]


def names(folder):
    server, out = Server(folder), []
    visitor = server.player("Visitor")
    for turn in range(10):
        kind = ("normal", "nether", "end")[turn % 3]
        server.create("same", kind)
        gold = server.is_gold("same")
        out.append(f"{turn} asked {kind}: {about(server, 'same')}, block of the one before: {gold}")
        visit(server, visitor, "same", 1)
        out[-1] += f", placed: {server.is_gold('same')}"
        server.gone("same", "save" if turn % 2 else "drop", "delete")
        server.wait("delete same ok")
    server.stop()
    out += [l for l in server.lines if re.search("ERROR|WARN|panick", l)]
    return "\n".join(out)


def kill(folder):
    server, out = Server(folder), []
    for turn in range(5):
        visitor = server.player("Visitor")
        for world in ("gone", "stays"):
            if world == "gone" or not turn:
                server.create(world)
            visit(server, visitor, world, 1)
        moved = folder / f"moved{turn}"
        server.say(f"trial unload gone save then movekill {moved}")
        server.process.wait(60)
        before = tree(moved)
        there = (folder / DIMS / "gone").exists()
        server = Server(folder, keep=True)
        time.sleep(2)
        back = (folder / DIMS / "gone").exists()
        same = tree(moved) == before
        found = server.trial("about gone", "about gone failed|gone uid").split("trial: ")[1]
        server.create("gone")
        fresh = server.is_gold("gone")
        server.gone("gone", "drop", "delete")
        server.wait("delete gone ok")
        server.trial(f"move {moved} {DIMS}/again{turn}", "move .* ok")
        server.trial(f"load again{turn}", f"event load minecraft:again{turn}$")
        out.append(f"{turn} {len(before)} files; at the kill still there: {there}; after the start back: {back}, moved one unchanged: {same}, {found}; new one has the old block: {fresh}; moved one has it: {server.is_gold(f'again{turn}')}")
        server.trial("load stays", "event load minecraft:stays$|load stays ok")
    server.stop()
    out += [l for l in server.lines if re.search("ERROR|WARN|panick", l)]
    return "\n".join(out)


def identity(folder):
    server, out = Server(folder), []
    visitor = server.player("Visitor")
    for kind in ("normal", "nether"):
        world = f"id{kind}"
        server.create(world, kind, "-", "5")
        visit(server, visitor, world, 1)
        out.append(about(server, world))
        server.gone(world, "save", f"move {folder}/kept-{world}")
        server.wait("move .* ok")
        data = folder / DIMS / world / "data/paper"
        data.mkdir(parents=True)
        shutil.copy(folder / f"kept-{world}/data/paper/metadata.dat", data)
        server.create(world, kind, "-", "6")
        out.append(f"  new one with it: {about(server, world)}, old block: {server.is_gold(world)}")
    server.stop()
    out += [l for l in server.lines if re.search("ERROR|WARN|panick", l)]
    return "\n".join(out)


def copy(folder):
    server, out = Server(folder), []
    visitor = server.player("Visitor")
    server.create("made", "normal", "flat")
    visit(server, visitor, "made", 1)
    server.gone("made")
    made = folder / DIMS / "made"
    out.append("a world as the server makes it: " + " ".join(sorted(tree(made))))
    leave_out = shutil.ignore_patterns("metadata.dat", "uid.dat", "session.lock", "soulshale-unfinished-world")

    def attempt(what, name):
        said = server.trial(f"load {name}", f"event load minecraft:{name}$|load {name} failed|event load-failed minecraft:{name}").split("trial: ")[1]
        works = said.startswith("event load ")
        out.append(f"{what}: {said}" + (f"; {about(server, name)}; block there: {server.is_gold(name)}" if works else ""))
        if works:
            server.gone(name)

    shutil.copytree(made, folder / DIMS / "copy1", ignore=leave_out)
    attempt("copy in the server's place", "copy1")
    # As servers made them before: everything in <name>/, the chunks below dimensions/, by the game's key
    # or by the world's own.
    for old, key in (("bukkit", "overworld"), ("older", "older")):
        own = folder / old
        inner = own / "dimensions/minecraft" / key
        inner.mkdir(parents=True)
        for entry in made.iterdir():
            if entry.name in ("region", "entities", "poi"):
                shutil.copytree(entry, inner / entry.name)
            elif entry.name == "data":
                shutil.copytree(entry, own / "data", ignore=leave_out)
            elif entry.name not in ("session.lock",):
                (shutil.copytree if entry.is_dir() else shutil.copy)(entry, own / entry.name)
        for file in own.rglob("world_gen_settings.dat"):
            data = gzip.decompress(file.read_bytes())
            name = b"minecraft:overworld"
            new = f"minecraft:{key}".encode()
            data = data.replace(b"\x0a" + len(name).to_bytes(2) + name, b"\x0a" + len(new).to_bytes(2) + new)
            file.write_bytes(gzip.compress(data))
        attempt(f"own folder, key {key}", old)
        shutil.copytree(own, folder / f"{old}2", ignore=leave_out)
        attempt("  its copy under another name", f"{old}2")
        shutil.copytree(own, folder / f"{old}3", ignore=leave_out)
        inside = folder / f"{old}3/dimensions/minecraft"
        if key == old:
            (inside / key).rename(inside / f"{old}3")
            attempt("  its copy, the chunks' folder renamed too", f"{old}3")
    server.stop()
    out += [l for l in server.lines if re.search("ERROR|WARN|panick", l)]
    return "\n".join(out)


def closing(folder):
    server, out = Server(folder, "slow"), []
    visitor = server.player("Visitor")
    server.create("shut")
    events = lambda start: "; ".join(l.split("trial: ")[1] for l in server.lines[start:] if "trial: " in l)

    def attempt(what, *lines, wait="gone shut|event unload-failed|unload shut failed", after=1.0):
        start = len(server.lines)
        for line in lines:
            server.say(line)
        server.wait(wait, 80, start, must=False)
        time.sleep(after)
        out.append(f"{what}: {events(start)}; then: {about(server, 'shut')}")

    server.trial("refuse shut", "refuses")
    attempt("a plugin refuses", "trial unload shut save")
    server.trial("refuse -", "refuses")
    start = len(visitor.lines)
    server.say("trial send Visitor minecraft:shut 101")
    visitor.wait(r" at 0\.5 101", 60, start)
    attempt("somebody inside", "trial unload shut save")
    server.say("trial send Visitor minecraft:overworld -59")
    time.sleep(3)
    server.say("execute in minecraft:shut run forceload add 0 0 200 200")
    time.sleep(2)
    attempt("somebody comes while it closes", "trial unload shut save", "trial send Visitor minecraft:shut 101")
    server.say("trial send Visitor minecraft:overworld -59")
    time.sleep(3)
    if server.ask("trial load shut", "event load minecraft:shut|load shut ok", 20, must=False):
        time.sleep(1)
    attempt("load right after unload", "trial unload shut save", "trial load shut", after=3)
    server.say("trial load shut")
    time.sleep(2)
    attempt("backup", "backup", "soulshale backup", "trial unload shut save", after=4)
    server.trial("load shut", "event load minecraft:shut|load shut ok", must=False, seconds=10)
    time.sleep(1)
    attempt("at last", "trial unload shut save")
    server.stop()
    out += [l for l in server.lines if re.search("ERROR|WARN|panick|ackup", l)]
    return "\n".join(out)


def again(folder):
    """`create` for a world whose unloading was just asked for: in the same tick, and while it is written."""
    server, out = Server(folder, "slow"), []
    server.create("twice")
    for gap in (0, 0, 0, 0.3, 0.3, 0.3):
        start = len(server.lines)
        if gap:
            server.say("trial unload twice save")
            time.sleep(gap)
            server.say("trial load twice")
        else:
            server.process.stdin.write("trial unload twice save\ntrial load twice\n")
            server.process.stdin.flush()
        time.sleep(6)
        ticks_of = [l.split("trial: ")[1].split(" ok ")[0] for l in server.lines[start:] if "trial: " in l]
        out.append(f"gap {gap} s: {'; '.join(ticks_of)}; then: {about(server, 'twice')[:40]}")
        if "failed" in out[-1]:
            server.trial("load twice", "event load minecraft:twice$")
    server.ask(f"trial dump {folder}/ticks.csv", "trial: dumped")
    asked = [l.split(",", 3) for l in open(folder / "ticks.csv") if re.search(r",(un)?load twice ", l)]
    server.process.kill()
    return "\n".join(out + ["ticks: " + " ".join(f"{a[3].split()[0]}@{a[1]}" for a in asked)])


def player(folder):
    server, out = Server(folder), []
    visitor = server.player("Visitor")
    server.create("home", "normal", "flat")
    told = lambda line, pattern: out.append(server.trial(line, pattern).split("trial: ")[1])
    told("respawn Visitor", "respawn is")
    told('respawn Visitor {dimension:"minecraft:home",pos:[I;3,-60,4],yaw:90f,pitch:0f,forced:1b}', "respawn is")
    out.append(next(l for l in reversed(server.lines) if "respawn set" in l).split("trial: ")[1])
    start = len(visitor.lines)
    server.say("kill Visitor")
    time.sleep(1)
    visitor.say("respawn")
    out.append("dies and wakes at: " + visitor.wait(r" at 3", 20, start))
    told("respawn Visitor {}", "respawn is")
    data = lambda: next((folder / "world/players/data").glob("*.dat")).stat().st_size
    for how in ("plain", "rich"):
        server.trial(f"fill Visitor {how}", "filled")
        for count in (0, 1, 20):
            told(f"sets Visitor {how} {count}", f"sets {count}")
            for _ in range(5):
                told("save Visitor", "save ok")
            out.append(f"  {how}, {count} sets: file {data()} bytes")
    server.stop()
    return "\n".join(out)


def settle(folder, disk):
    """The same visited world unloaded at once, and later, when its chunks have gone by themselves."""
    server = Server(folder, disk)
    visitor = server.player("Visitor")
    left = {}
    for turn in range(3):
        for wait, how in ((0, "save"), (10, "save"), (45, "save"), (46, "drop")):
            name = f"{how}{wait}x{turn}"
            server.create(name)
            visit(server, visitor, name, 1.5)
            left[name] = time.time(), wait
            for due in [n for n, (at, wait) in left.items() if time.time() >= at + wait]:
                server.gone(due, due[:4])
                del left[due]
    for name, (at, wait) in sorted(left.items(), key=lambda one: sum(one[1])):
        time.sleep(max(0, at + wait - time.time()))
        server.gone(name, name[:4])
    kept = []
    for turn in range(3):
        server.trial(f"load drop46x{turn}", f"event load minecraft:drop46x{turn}$")
        kept.append(server.is_gold(f"drop46x{turn}"))
    server.ask(f"trial dump {folder}/ticks.csv", "trial: dumped")
    server.process.kill()
    rows, since, out = {}, {}, []
    lines = [l.rstrip() for l in open(folder / "ticks.csv")]
    for part in (l.split(",") for l in lines if l.startswith("tick,")):
        if len(part) >= 26:
            rows[int(part[1])] = numbers(",".join(part[4:15]))
    for line in (l for l in lines if l.startswith("mark,")):
        _, tick, _, text = line.split(",", 3)
        words = text.split(" ")
        if words[0] == "unload":
            since[words[1]] = int(tick)
        elif words[0] == "gone":
            worst = max((rows[t] for t in range(since[words[1]], int(tick) + 2) if t in rows), key=lambda r: r[0])
            out.append(f"{words[1]:9} ms {worst[0] / 1000:7.1f} without queue {(worst[0] - worst[2]) / 1000:7.1f} processor {worst[1] / 1000:5.1f} syncs of all {worst[10]}")
    return "\n".join(sorted(out)) + f"\nafter 46 s and without saving the changes are there: {kept}"


def count(folder):
    """Instructions of the server's thread for one operation each, which no other load changes."""
    server, out = Server(folder, under=("valgrind", "--tool=callgrind", "--separate-threads=yes", "--callgrind-out-file=callgrind.out")), []
    control = lambda what: subprocess.run(["callgrind_control", what, str(server.process.pid)], check=True, capture_output=True)

    def counted(what, f, *given):
        time.sleep(3)
        control("--zero")
        f(*given)
        time.sleep(1)
        control(f"--dump={what}")

    counted("nothing", lambda: None)
    for kind, (environment, generator) in KINDS.items():
        # The second of its kind, when what is made once is there.
        for turn in "ab":
            name = f"{kind}{turn}"
            (counted if turn == "b" else lambda _, f, *more: f(*more))(f"create-{kind}", server.create, name, environment, generator)
        server.gone(name)
        counted(f"load-{kind}", server.trial, f"load {name}", f"event load minecraft:{name}$")
        counted(f"unload-{kind}", server.gone, name)
    server.process.kill()
    tid = {}
    for file in sorted(folder.glob("callgrind.out.*-*"), key=lambda f: int(re.search(r"out\.(\d+)", f.name)[1])):
        text = file.read_text()
        what = re.search(r"desc: Trigger: Client Request: (\S+)|--dump=(\S+)|Trigger: (.*)", text)
        total = re.search(r"^(?:totals|summary): (\d+)", text, re.M)
        out.append(f"{file.name} {what and what[0]} {int(total[1]) / 1e6 if total else 0:.1f}M")
    return "\n".join(out)


CASES = {"count": count, "settle": settle, "ticks": ticks, "names": names, "kill": kill, "identity": identity, "copy": copy, "closing": closing, "again": again, "player": player}


def one(root, case):
    name, *more = case.split(":")
    folder = root / case.replace(":", "-")
    began = os.getloadavg()[0]
    try:
        text = CASES[name](folder, *more)
    except Exception as e:
        text = f"FAILED {type(e).__name__}: {e}"
    text = f"== {case} (load {began:.0f} to {os.getloadavg()[0]:.0f} on {os.cpu_count()})\n{text}\n"
    (root / f"{folder.name}.txt").write_text(text)
    return text


if __name__ == "__main__":
    root = pathlib.Path(sys.argv[1]).resolve()
    root.mkdir(parents=True, exist_ok=True)
    if sys.argv[2] == "compare":
        print(compare(root))
        sys.exit()
    if sys.argv[2] == "analyse":
        print(analyse(pathlib.Path(sys.argv[3])))
        sys.exit()
    with concurrent.futures.ThreadPoolExecutor(len(sys.argv)) as pool:
        for text in pool.map(lambda case: one(root, case), sys.argv[2:]):
            print(text, flush=True)
    os._exit(0)
