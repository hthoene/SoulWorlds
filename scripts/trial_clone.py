"""Loaded worlds that are copied while they run on: with people in them, the main world, beside work
that would unload a world, and cut off in the middle."""

import os
import re
import threading
import time

from server import report
from trial_kept import Kept
from trial_travel import Player

COLOURS = "white orange magenta light_blue yellow lime pink gray light_gray cyan purple blue brown green red black".split()
# In two files of the region, one of them far away.
CORNERS = ("5 -60 5", "600 -60 5")
PIECE = 8 << 20
# So large that something can be done while the server copies it.
LARGE = int(os.environ.get("LARGE", 1200))


class Running(Kept):
    def fill(self, world, megabytes=LARGE):
        """Files the server copies and never reads."""
        region = self.server.place(world) / "region"
        region.mkdir(exist_ok=True)
        for number in range(megabytes * (1 << 20) // PIECE):
            (region / f"r.{1000 + number}.1000.mca").write_bytes(os.urandom(PIECE))

    def staged(self):
        """Whether a part of a copy is there."""
        folder = self.server.folder / "world/.deleted-worlds"
        return folder.exists() and any(folder.glob("*/region/r.*.1000.mca"))

    def begins(self, line):
        """Until the server is in the middle of copying."""
        start = len(self.server.lines)
        self.server.say(f"worlds {line}")
        end = time.monotonic() + 30
        while not self.staged():
            if time.monotonic() > end:
                raise ValueError(f"never copied: {self.server.lines[start:]}")
            time.sleep(0.005)
        return start

    def colour(self, world, at):
        """The number of the wool there."""
        self.server.ask(f"execute in minecraft:{world} run forceload add {' '.join(at.split()[::2])}", "force loaded|No chunks")
        for _ in range(100):
            for number, colour in enumerate(COLOURS):
                answer = self.server.ask(
                    f"execute in minecraft:{world} if block {at} {colour}_wool", r"Test (passed|failed)|not loaded"
                )
                if "passed" in answer:
                    return number
            time.sleep(0.05)
        raise ValueError(f"no wool at {at} in {world}")

    def clean(self):
        for path in self.server.place(".").glob("*/region/r.*.1000.mca"):
            path.unlink()


def longest(server):
    return re.search(r"longest tick ([\d.]+) ms", server.ask("worldstrial ticks", "longest tick"))[1]


def running(worlds, program):
    """Somebody builds in the world meanwhile, and stays."""
    trial = Running(worlds, "clone-running")
    server = trial.server
    server.do("create arena normal --generator flat -f 8,-60,8", "arena is ready")
    trial.mark("arena", "mine")
    server.ask("execute in minecraft:arena run forceload add 5 5 600 5", "force loaded|Marked")
    trial.rule("arena", "true")
    server.do("worldborder set 5000 arena", "arena")
    anna = Player(program, server, "Anna")
    server.ask("worlds tp Anna arena", "Anna is in arena now")
    trial.fill("arena")
    is_over, count = threading.Event(), [0]

    def build():
        while not is_over.is_set():
            wool = COLOURS[count[0] % 16]
            for at in CORNERS:
                server.say(f"execute as Anna at Anna run setblock {at} {wool}_wool")
            count[0] += 1
            time.sleep(0.05)

    builder = threading.Thread(target=build)
    builder.start()
    try:
        built_in(trial, anna, count, is_over)
    finally:
        is_over.set()
        builder.join()
    server.stop()


def built_in(trial, anna, count, is_over):
    server = trial.server
    time.sleep(1)
    before = server.settled()["arena"]
    longest(server)
    start, began = len(server.lines), time.monotonic()
    server.say("worlds clone arena twin -r")
    report("ok ", server.wait_for("not needed", 5, start))
    first = count[0]
    server.wait_for("twin is there", 120, start)
    took, built = time.monotonic() - began, count[0] - first
    tick = longest(server)
    server.do("clone arena second --reset-gamerules --reset-world-border", "second is there", 120)
    is_over.set()
    server.expect(server.settled()["arena"] == before, "the original is another one or was unloaded")
    server.expect(not any("Anna changes the world" in line for line in server.lines[start:]), "Anna had to go")
    report("ok ", f"{LARGE} MB in {took:.1f} s, {built} blocks set meanwhile at each end; longest tick {tick} ms, load {os.getloadavg()[0]:.0f}")
    now = server.settled()
    server.expect(len({identity for _, identity in now.values()}) == len(now), f"two are the same: {now}")
    for world in ("twin", "second"):
        one, other = (trial.colour(world, at) for at in CORNERS)
        # The console says them one after the other, so a tick may lie between.
        server.expect((one - other) % 16 in (0, 1), f"{world}: {one} and {other} are of different moments")
        server.expect(trial.rule(world) == ("true" if world == "twin" else "false"), f"rules of {world}")
    borders = {world: server.ask(f"execute in minecraft:{world} run worldborder get", "border is") for world in ("twin", "second")}
    server.expect("5000" in borders["twin"] and "5000" not in borders["second"], f"borders: {borders}")
    trial.expect_marks({"mine": ["arena", "second", "twin"]}, "copied")
    for path in server.place("arena").glob("region/r.*.1000.mca"):
        for world in ("twin", "second"):
            other = server.place(world) / "region" / path.name
            server.expect(path.read_bytes() == other.read_bytes(), f"{other} differs")
    trial.clean()
    trial.swept()
    anna.leave()
    server.stop()
    server.start()
    server.expect(server.settled() == now, f"not as before the restart: {now}")
    server.expect(not any("another world" in line or "exchanged" in line for line in server.lines), "taken for another one")


def quiet(worlds, _program):
    """Nobody changes anything, so all files are the same but those that say who the world is."""
    trial = Running(worlds, "clone-quiet")
    server = trial.server
    trial.make()
    server.do("modify arena set pvp false", "pvp")
    server.ask("execute in minecraft:arena run summon chicken 8 100 8 {NoAI:1b,PersistenceRequired:1b}", "Summoned")
    server.ask("save-all flush", "Saved the game")
    server.do("clone arena twin", "twin is there")
    server.do("unload arena", "arena is unloaded")
    server.do("unload twin", "twin is unloaded")
    files = {}
    for world in ("arena", "twin"):
        folder = server.place(world)
        files[world] = {str(path.relative_to(folder)): path.read_bytes() for path in folder.rglob("*") if path.is_file()}
    differ = {name for name in files["arena"] | files["twin"] if files["arena"].get(name) != files["twin"].get(name)}
    report("ok ", f"{len(files['arena'])} files, these differ: {sorted(differ)}")
    server.expect("region/mark.txt" in files["twin"], "no regions")
    server.expect({name.split("/")[0] for name in files["arena"]} - {"uid.dat", "level.dat_old"} <= {name.split("/")[0] for name in files["twin"]}, "a folder is missing")
    server.do("load twin", "twin is loaded")
    server.ask("execute in minecraft:twin run forceload add 8 8", "force loaded|Marked")
    for _ in range(100):
        if "passed" in server.ask("execute in minecraft:twin if entity @e[type=chicken,distance=0..]", "Test (passed|failed)"):
            break
        time.sleep(0.05)
    else:
        raise ValueError("the chicken is missing")
    server.do("info twin", "twin")
    server.stop()


def main_world(worlds, program):
    """The main world and its Nether."""
    trial = Running(worlds, "clone-main")
    server = trial.server
    anna = Player(program, server, "Anna")
    server.ask("gamerule keep_inventory true", "keep_inventory")
    server.ask("worldborder set 4000", "border")
    server.ask("setworldspawn 40 90 40", "spawn")
    for at in ("40 100 40 gold_block", "40 89 40 stone"):
        server.ask(f"setblock {at}", "Changed")
    before = server.settled()
    start = len(server.lines)
    server.do("clone overworld spare", "spare is there", 60)
    server.do("clone the_nether hell", "hell is there", 60)
    server.expect(not any("Anna changes the world" in line for line in server.lines[start:]), "Anna had to go")
    now = server.settled()
    server.expect({name: now[name] for name in before} == before, "the main world is another one")
    server.expect(len({identity for _, identity in now.values()}) == len(now), f"two are the same: {now}")
    server.ask("execute in minecraft:spare run forceload add 40 40", "force loaded|Marked")
    for _ in range(100):
        if "passed" in server.ask("execute in minecraft:spare if block 40 100 40 gold_block", "Test (passed|failed)|not loaded"):
            break
        time.sleep(0.05)
    else:
        raise ValueError("the block is missing")
    server.expect("4000" in server.ask("execute in minecraft:spare run worldborder get", "border is"), "another border")
    rule = trial.rule("spare")
    report("ok ", f"keep_inventory of the main world is true, of its copy {rule}")
    server.ask("worlds tp Anna spare", "Anna is in spare now")
    report("ok ", server.ask("data get entity Anna Pos", "has the following"))
    server.expect(rule == "true", "the copy lacks the rules")
    server.ask("worlds tp Anna overworld", "Anna is in world now")
    server.do("delete spare --now", "spare is deleted for good")
    anna.leave()
    server.stop()
    server.start()
    del now["spare"]
    server.expect(server.settled() == now, "not as before the restart")
    server.stop()


def beside(worlds, _program):
    """Other worlds can be unloaded meanwhile. Without a save that waits, and none stays closed for it."""
    trial = Running(worlds, "clone-beside")
    server = trial.server
    for world in ("arena", "other", "third", "fourth"):
        server.do(f"create {world} normal --generator void", f"{world} is ready")
    server.do("modify fourth set unload-empty-after 1", "unload-empty-after")
    trial.fill("arena", LARGE * 3)
    start = trial.begins("clone arena twin")
    for line in ("worlds unload arena", "worlds unload other --no-save", "worlds unload third"):
        server.say(line)
    report("ok ", server.wait_for("is being done with arena", 5, start))
    report("ok ", server.wait_for("This waits until the server has copied", 5, start))
    now = server.worlds()
    server.expect(trial.staged(), "copied too soon: LARGE=<megabytes>")
    server.expect({name for name, (state, _) in now.items() if state == "Open"} >= {"arena", "other", "fourth"}, f"{now}")
    server.wait_for("third is unloaded", 10, start)
    server.say("worlds delete third")
    server.expect(trial.staged(), "copied too soon: LARGE=<megabytes>")
    server.wait_for("twin is there", 120, start)
    server.wait_for("other is unloaded", 10, start)
    server.wait_for("third is deleted", 60, start)
    for _ in range(20):
        time.sleep(2.5)
        server.say("worldstrial skip 3600")
        if server.worlds()["fourth"][0] == "Unloaded":
            break
    else:
        raise ValueError("fourth never goes")
    wrong = [line for line in server.lines[start:] if "stays loaded" in line or "could not" in line]
    server.expect(not wrong, f"{wrong}")
    trial.clean()
    server.stop()


def slow(worlds, _program):
    """As fast as `files.copy-speed` says, and everybody is told how far it is. What stops the server or
    unloads a world does not wait for it."""
    trial = Running(worlds, "clone-slow", {"config.toml": "command.confirm-mode = 'disable_console'\n[files]\ncopy-speed = 20\n"})
    server = trial.server
    for world in ("arena", "other"):
        server.do(f"create {world} normal --generator void", f"{world} is ready")
    trial.fill("arena", 400)
    start = trial.begins("clone arena twin")
    began = time.monotonic()
    server.do("unload other", "other is unloaded")
    told = [int(re.search(r"(\d+) of (\d+) MB are copied", server.wait_for(f"{part}\\d\\d of \\d+ MB are copied", 15, start))[1]) for part in (1, 2)]
    server.expect(told[0] < told[1], f"{told}")
    server.wait_for("twin is there", 60, start)
    took = time.monotonic() - began
    lines = [line for line in server.lines[start:] if "MB are copied" in line]
    report("ok ", f"400 MiB at 20 MB/s in {took:.1f} s, told {len(lines)} times: {lines}")
    server.expect(took > 18, "faster than allowed")
    start = trial.begins("clone arena second")
    began = time.monotonic()
    server.stop()
    took = time.monotonic() - began
    report("ok ", f"stopped after {took:.1f} s")
    server.expect(took < 10, "the stop waits for the copy")
    server.start()
    server.wait_for("arena could not be copied: .*stopped before", 20)
    trial.clean()
    server.stop()


def cut(worlds, _program):
    """The server stops or dies in the middle: nothing of the copy is left, and that is told once."""
    trial = Running(worlds, "clone-cut")
    server = trial.server
    trial.make()
    trial.fill("arena")
    before = server.settled()
    for end in (server.stop, server.kill) * 2:
        trial.begins("clone arena twin")
        end()
        intents = server.intents()
        server.expect(len(intents) == 1, f"the intent has gone: {intents}")
        server.expect(not server.place("twin").exists(), "a part is in its place")
        server.start()
        report("ok ", server.wait_for("arena could not be copied: .*stopped before", 20))
        server.expect(server.settled() == before, "not as before")
        server.expect(not server.place("twin").exists() and not trial.staged(), "a part is left")
        told = [line for line in server.lines if "could not be copied" in line]
        server.expect(len(told) == 1, f"told {len(told)} times")
        trial.expect_marks({"mine": ["arena"]}, f"after a {end.__name__}")
    server.do("clone arena twin", "twin is there", 120)
    trial.clean()
    server.stop()
    server.start()
    server.expect(not any("could not be copied" in line for line in server.lines), "told again")
    server.stop()


TRIALS = {"clone-running": running, "clone-quiet": quiet, "clone-main": main_world, "clone-beside": beside, "clone-slow": slow, "clone-cut": cut}
