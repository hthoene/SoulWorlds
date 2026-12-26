"""What is kept with players: where they appear who join, where they come back who have died, and
beds in worlds that go and come back."""

import gzip
import re
import time

from server import report
from trial_links import Links, SECONDS
from trial_travel import Player

FLOOR = -60


class Players(Links):
    def __init__(self, worlds, name, program, files=None):
        super().__init__(worlds, name, files)
        self.program = program

    def create(self, world, kind="normal"):
        self.do(f"create {world} {kind} --generator flat -f 8,{FLOOR},8", f"{world} is ready")
        self.server.say(f"execute in minecraft:{world} run gamerule spawn_mobs false")

    def set(self, name, value):
        self.do(f"config spawn.{name} {value}", f"spawn.{name} is now")

    def joins(self, name):
        """Somebody joins, and never is anywhere but where they appear first."""
        start = len(self.server.lines)
        player = Player(self.program, self.server, name)
        time.sleep(0.5)
        if any(f"{name} changes the world" in line for line in self.server.lines[start:]):
            raise ValueError(f"{name} appears somewhere else first")
        return player

    def goes(self, name, world, place):
        # A whole number is the middle of a block for the game.
        exact = " ".join(f"{float(axis)}" for axis in place.split())
        self.server.say(f"execute in minecraft:{world} run tp {name} {exact}")
        self.comes(world, name, f"{name} is in {world}", place, "..2")
        # Until the player has answered that they are there.
        time.sleep(0.5)

    def dies(self, player):
        """Somebody dies and comes back."""
        self.server.ask(f"kill {player.name}", "Killed")
        time.sleep(0.4)
        player.process.stdin.write("respawn\n")
        player.process.stdin.flush()
        time.sleep(0.6)

    def record(self, name, pattern, what):
        end = time.monotonic() + SECONDS
        while True:
            line = self.server.ask(f"worldstrial record {name}", f"record of {name}: ")
            if re.search(pattern, line):
                return report("ok ", what)
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: {line}, not {pattern}")
            time.sleep(0.1)

    def identity(self, world):
        return self.server.settled()[world][1]

    def point(self, name, place, what):
        """The respawn point the server has, or `None`."""
        pattern = re.escape(f"[I; {place}]") if place else "Found no elements"
        report("ok ", what, self.server.ask(f"data get entity {name} respawn.pos", pattern))

    def aside(self, world):
        """Takes a world out by hand and answers where its folder is."""
        self.do(f"remove {world} -r", "is not known any more")
        there = self.server.folder / f"aside-{time.monotonic_ns()}"
        self.server.place(world).rename(there)
        return there

    def back(self, folder, world):
        folder.rename(self.server.place(world))
        self.do(f"import {world} normal", f"{world} is known now")


def begin(worlds, name, program):
    trial = Players(worlds, name, program)
    trial.create("arena")
    trial.server.say("defaultgamemode survival")
    return trial


def join(worlds, program):
    """First spawn, join destination, and who may not be where they were."""
    trial = begin(worlds, "-players-join", program)
    server = trial.server
    trial.set("first-spawn-location", "e:arena:3.5,-60,3.5")
    trial.set("first-spawn-override", "true")
    anna = trial.joins("Anna")
    trial.comes("arena", "Anna", "who is new begins at the first spawn", "3.5 -60 3.5", "..1")
    trial.record("Anna", rf"at arena={trial.identity('arena')} bed none", "and that is noted")
    trial.goes("Anna", "arena", "-20 -60 -20")
    anna.leave()
    anna = trial.joins("Anna")
    trial.comes("arena", "Anna", "and later where they were", "-20 -60 -20", "..1")

    trial.set("join-destination", "arena:s")
    trial.set("enable-join-destination", "true")
    anna.leave()
    anna = trial.joins("Anna")
    trial.comes("arena", "Anna", "everybody begins at the join destination", "8 -60 8", "..1")
    trial.goes("Anna", "arena", "-20 -60 -20")
    server.ask("op Anna", "Made Anna")
    anna.leave()
    anna = trial.joins("Anna")
    trial.comes("arena", "Anna", "but for those with the permission", "-20 -60 -20", "..1")
    server.ask("deop Anna", "Made Anna")
    # Their own bed, which nobody has in the game yet.
    trial.set("join-destination", "r:@self")
    server.ask("execute in minecraft:arena run spawnpoint Anna 30 -60 30", "spawn point")
    anna.leave()
    anna = trial.joins("Anna")
    trial.comes("arena", "Anna", "or at their own bed", "30 -60 30", "..2")
    trial.set("join-destination", "w:nowhere")
    trial.goes("Anna", "arena", "-20 -60 -20")
    anna.leave()
    start = len(server.lines)
    anna = trial.joins("Anna")
    report("ok ", server.wait_for("join-destination.*There is no world nowhere", 5, start))
    trial.comes("arena", "Anna", "without one they are where they were", "-20 -60 -20", "..1")
    trial.set("enable-join-destination", "false")

    # Without the right to be there.
    anna.leave()
    server.ask("worlds config world.enforce-access true", "enforce-access is now true")
    anna = trial.joins("Anna")
    trial.comes("overworld", "Anna", "who may not be there any more is at the main spawn")
    trial.record("Anna", r"places \[\"arena=\w+@-20.0,-60.0,-20.0", "and the place is kept")
    # The server keeps no world for somebody who joins in another one.
    time.sleep(2.5)
    trial.do("unload arena", "arena is unloaded")
    trial.do("load arena", "arena is loaded")
    server.ask("worlds config world.enforce-access false", "enforce-access is now false")
    anna.leave()
    server.stop()


def gone(worlds, program):
    """Worlds that are not loaded, made anew, or have another name."""
    trial = begin(worlds, "-players-gone", program)
    server, do = trial.server, trial.do
    first = trial.identity("arena")
    anna, ben = trial.joins("Anna"), trial.joins("Ben")
    trial.goes("Anna", "arena", "-20 -60 -20")
    trial.goes("Ben", "arena", "20 -60 20")
    trial.inside("summon pig 20 -60 20 {Tags:[mine],NoAI:1b}", "Summoned")
    server.ask("ride Ben mount @e[tag=mine,limit=1]", "started riding")
    time.sleep(0.5)
    anna.leave()
    ben.leave()

    do("unload arena", "arena is unloaded")
    anna = trial.joins("Anna")
    trial.comes("overworld", "Anna", "whose world is not loaded is at the main spawn")
    trial.record("Anna", rf"at overworld=\w+ .*places .*arena={first}@-20.0,-60.0,-20.0", "and the place is kept")
    do("load arena", "arena is loaded")
    trial.goes("Anna", "arena", "-20 -60 -20")
    anna.leave()

    # Another world of the same name.
    old = trial.aside("arena")
    trial.create("arena")
    if trial.identity("arena") == first:
        raise ValueError("the new world has the old identity")
    anna = trial.joins("Anna")
    trial.comes("overworld", "Anna", "nobody appears in a new world because of its name")
    trial.record("Anna", rf"places .*arena={first}@-20.0,-60.0,-20.0", "the place in the old one is kept")
    ben = trial.joins("Ben")
    where = server.ask("data get entity Ben Pos", r"entity data: \[")
    trial.comes("overworld", "Ben", f"neither on a vehicle: {where}")
    x, y, z = trial.place("Ben")
    if abs(x - 20) < 3 and abs(z - 20) < 3:
        raise ValueError(f"Ben, who left on a vehicle, is at its old coordinates: {x} {y} {z}")
    ben.leave()
    anna.leave()

    # The old one under another name.
    server.stop()
    data = server.folder / "world/players/data"
    if not data.exists():
        raise ValueError(f"no players in {data}")
    server.start()
    server.settled()
    anna = trial.joins("Anna")
    trial.goes("Anna", "arena", "-10 -60 -10")
    anna.leave()
    second = trial.identity("arena")
    new = trial.aside("arena")
    trial.back(new, "other")
    if trial.identity("other") != second:
        raise ValueError("the world has another identity under another name")
    trial.back(old, "arena")
    anna = trial.joins("Anna")
    trial.comes("other", "Anna", "a world that has another name now is found", "-10 -60 -10", "..1")
    anna.leave()

    # Right after the start, when worlds are still being loaded.
    server.stop()
    server.start()
    anna = trial.joins("Anna")
    trial.comes("other", "Anna", "the login waits for a world that is being loaded", "-10 -60 -10", "..1")
    trial.record("Anna", rf"at other={second}", "and it is noted under its name of now")
    anna.leave()
    server.stop()


def beds(worlds, program):
    """Respawn points in worlds that go and come back."""
    trial = begin(worlds, "-players-beds", program)
    server = trial.server
    first = trial.identity("arena")
    anna = trial.joins("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    server.ask("execute in minecraft:arena run spawnpoint Anna 30 -60 30", "spawn point")
    trial.record("Anna", rf"bed arena={first} beds \[\]", "a respawn point is noted with its world")

    # With Anna in the game.
    old = trial.aside("arena")
    trial.create("arena")
    second = trial.identity("arena")
    trial.record("Anna", rf"bed none beds \[\"arena={first}\"\]", "it is set aside once another world has the name")
    trial.point("Anna", None, "and the server has none")
    new = trial.aside("arena")
    trial.back(old, "arena")
    trial.record("Anna", rf"bed arena={first} beds \[\]", "it comes back with its world")
    trial.point("Anna", "30, -60, 30", "and the server has it")

    # While she is away, and with a newer one.
    anna.leave()
    old = trial.aside("arena")
    trial.back(new, "arena")
    anna = trial.joins("Anna")
    trial.record("Anna", rf"bed none beds \[\"arena={first}\"\]", "the same at the next login")
    trial.point("Anna", None, "and the server has none")
    server.ask("execute in minecraft:overworld run spawnpoint Anna 4 -60 4", "spawn point")
    trial.record("Anna", rf"bed overworld=\w+ beds \[\"arena={first}\"\]", "a newer one")
    new = trial.aside("arena")
    trial.back(old, "arena")
    trial.record("Anna", r"bed overworld=\w+ beds \[\]", "stays, and the older one is let go")
    trial.point("Anna", "4, -60, 4", "for the server as well")

    anna.leave()
    server.stop()
    server.start()
    anna = trial.joins("Anna")
    trial.record("Anna", r"bed overworld=\w+ beds \[\]", "the same after a restart")

    # A bed of the game, there and gone.
    trial.goes("Anna", "arena", "8.5 -60 8.5")
    trial.inside("setblock 8 -60 11 red_bed[facing=south,part=head]", "Changed")
    trial.inside("setblock 8 -60 10 red_bed[facing=south,part=foot]", "Changed")
    anna.process.stdin.write("look 0 45\nclick main 0 0 2\n")
    anna.process.stdin.flush()
    trial.record("Anna", rf"bed arena={first} ", "a bed is noted")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.dies(anna)
    trial.comes("arena", "Anna", "and they come back at it", "8 -60 10", "..3")
    trial.goes("Anna", "overworld", "0 -60 0")
    server.do("tp Anna r:@self", "Anna is in arena now")
    trial.goes("Anna", "overworld", "100 -60 100")
    server.say("execute in minecraft:arena run forceload add 0 0 15 15")
    time.sleep(1)
    trial.inside("fill 8 -60 10 8 -60 11 air", "filled")
    server.say("execute in minecraft:arena run forceload remove all")
    server.do("tp Anna r:@self", "bed or respawn anchor there is gone")
    server.do("tp Anna r:@self --unsafe", "Anna is in arena now")
    trial.goes("Anna", "overworld", "100 -60 100")
    trial.dies(anna)
    trial.comes("overworld", "Anna", "without it at the spawn", "0 -60 0", "..19")
    anna.leave()
    server.stop()

    # A record of a later version stays, and its player gets in.
    for file in (server.folder / "world/players/data").glob("*.dat"):
        data = bytearray(gzip.decompress(file.read_bytes()))
        version = data.index(b"soulworlds:record") + len(b"soulworlds:record") + 4
        data[version] = 9
        file.write_bytes(gzip.compress(data))
    server.start()
    start = len(server.lines)
    anna = trial.joins("Anna")
    report("ok ", server.wait_for("player Anna cannot be read.*record-damaged-1", 5, start))
    trial.record("Anna", r"at overworld=\w+ bed none", "they begin anew")
    anna.leave()
    server.stop()
    (file,) = (server.folder / "world/players/data").glob("*.dat")
    if not re.search(rb"record-damaged-1.{4}\x09", gzip.decompress(file.read_bytes()), re.DOTALL):
        raise ValueError("the record of a later version is gone")
    report("ok ", "and the other record is still there")


def crash(worlds, program):
    """Kills the server while worlds change places. There is one respawn point, and never none."""
    trial = begin(worlds, "-players-crash", program)
    server = trial.server
    first = trial.identity("arena")
    anna = trial.joins("Anna")
    server.ask("execute in minecraft:arena run spawnpoint Anna 30 -60 30", "spawn point")
    trial.record("Anna", rf"bed arena={first} beds \[\]", "a respawn point")
    server.ask("save-all flush", "Saved the game")
    other = trial.aside("arena")
    trial.create("arena")
    trial.record("Anna", rf"bed none beds \[\"arena={first}\"\]", "set aside")
    for number, wait in enumerate((0, 0.02, 0.05, 0.2, 0.6, 1.5)):
        # Every second time the state after the last change is saved.
        if number % 2:
            server.ask("save-all flush", "Saved the game")
        now = trial.aside("arena")
        other.rename(server.place("arena"))
        other = now
        server.say("worlds import arena normal")
        time.sleep(wait)
        server.kill()
        server.start()
        if "arena" not in server.settled():
            trial.do("import arena normal", "arena is known now")
        is_first = trial.identity("arena") == first
        anna = trial.joins("Anna")
        wanted = rf"bed arena={first} beds \[\]" if is_first else rf"bed none beds \[\"arena={first}\"\]"
        trial.record("Anna", wanted, f"killed after {wait} s, with the {'first' if is_first else 'second'} world")
        trial.point("Anna", "30, -60, 30" if is_first else None, "and so has the server")
    server.stop()


def kept(worlds, program):
    """Beds and places in worlds that are deleted, brought back and made anew."""
    trial = begin(worlds, "-players-kept", program)
    server, do = trial.server, trial.do
    server.ask("worlds config command.confirm-mode disable_console", "confirm-mode is now")
    first = trial.identity("arena")
    anna = trial.joins("Anna")
    server.ask("execute in minecraft:arena run spawnpoint Anna 30 -60 30", "spawn point")
    trial.goes("Anna", "arena", "-20 -60 -20")
    trial.record("Anna", rf"bed arena={first} beds \[\]", "a respawn point")
    anna.leave()
    do("delete arena", "arena is deleted")
    trial.create("arena")
    second = trial.identity("arena")
    anna = trial.joins("Anna")
    trial.comes("overworld", "Anna", "whose world is deleted is at the main spawn")
    trial.record("Anna", rf"bed none beds \[\"arena={first}\"\]", "the respawn point is set aside")
    trial.record("Anna", rf"places .*arena={first}@-20.0,-60.0,-20.0", "and so is the place")
    trial.point("Anna", None, "the server has none")
    # The server holds the world somebody has left as long as they are in the game, if they have
    # been put somewhere else while joining, and a second longer.
    anna.leave()
    time.sleep(2)
    do("restore arena exchange", "arena is back")
    anna = trial.joins("Anna")
    trial.record("Anna", rf"bed arena={first} beds \[\]", "both are back with the world")
    trial.point("Anna", "30, -60, 30", "and the server has the point")

    do("delete arena", "arena is deleted")
    trial.record("Anna", r"bed (none|arena=\w+) beds ", "deleted with the player in the game")
    do("restore #3 as cave", "cave is back")
    trial.record("Anna", rf"bed cave={first} beds \[\]", "under another name the point is back too")
    trial.goes("Anna", "cave", "-10 -60 -10")
    anna.leave()

    # Made anew it is the same one: beds and places stay its own.
    do("regen cave", "cave is new")
    if trial.identity("cave") != first or first == second:
        raise ValueError("made anew it is another world")
    anna = trial.joins("Anna")
    trial.comes("cave", "Anna", "in a world made anew one is where one was", "-10 -60 -10", "..1")
    trial.record("Anna", rf"at cave={first}.* bed cave={first} beds \[\]", "with the same respawn point")
    do("regen cave --seed 5 --remove-players", "cave is new")
    trial.comes("cave", "Anna", "who was sent out comes back")
    trial.record("Anna", rf"at cave={first}.* bed cave={first} beds \[\]", "and keeps it")
    anna.leave()
    server.stop()


def respawn(worlds, program):
    """Where they come back who have died."""
    trial = begin(worlds, "-players-respawn", program)
    server, do = trial.server, trial.do
    trial.create("hub")
    trial.create("arena_nether", "nether")
    for world in ("overworld", "arena", "hub"):
        server.say(f"execute in minecraft:{world} run gamerule immediate_respawn false")
    anna = trial.joins("Anna")
    places = set()
    for _ in range(4):
        trial.goes("Anna", "arena", "100 -60 100")
        trial.dies(anna)
        trial.comes("arena", "Anna", "who dies in a world comes back in it", "8 -60 8", "..19")
        places.add(tuple(trial.place("Anna")))
    if len(places) < 2:
        raise ValueError(f"always at the same place: {places}")
    report("ok ", f"scattered: {places}")
    trial.set("apply-respawn-radius", "false")
    trial.dies(anna)
    trial.comes("arena", "Anna", "or right at the spawn", "8 -60 8", "..1")
    trial.goes("Anna", "arena_nether", "8 -60 8")
    trial.dies(anna)
    trial.comes("arena", "Anna", "out of a Nether into its overworld", "8 -60 8", "..1")

    # Beds.
    server.ask("execute in minecraft:arena run spawnpoint Anna 30 -60 30", "spawn point")
    trial.goes("Anna", "hub", "8 -60 8")
    trial.dies(anna)
    trial.comes("arena", "Anna", "a respawn point goes first", "30 -60 30", "..2")
    do("modify hub set bed-respawn false", "is now false")
    trial.goes("Anna", "hub", "30 -60 30")
    trial.dies(anna)
    trial.comes("hub", "Anna", "unless the world says no", "8 -60 8", "..1")

    # Another world.
    do("modify hub set respawn-world arena", "is now arena")
    trial.goes("Anna", "hub", "30 -60 30")
    trial.dies(anna)
    trial.comes("arena", "Anna", "the world an operator has named", "8 -60 8", "..1")
    trial.set("enforce-respawn-at-world-spawn", "false")
    trial.goes("Anna", "hub", "30 -60 30")
    trial.dies(anna)
    trial.comes("arena", "Anna", "and there at the respawn point if so set", "30 -60 30", "..2")
    trial.goes("Anna", "hub", "30 -60 30")
    do("unload arena", "arena is unloaded")
    start = len(server.lines)
    trial.dies(anna)
    report("ok ", server.wait_for("come back in arena who die in hub, but that world is not loaded", 5, start))
    trial.comes("overworld", "Anna", "where the server puts them if it is not loaded")
    do("load arena", "arena is loaded")

    # Out of an End that belongs to nothing.
    do("create lone the_end --generator void", "lone is ready")
    server.say("execute in minecraft:lone run forceload add 0 0")
    server.say("spawnpoint Anna 4 -60 4")
    time.sleep(0.5)
    server.ask("execute in minecraft:lone run fill 0 60 0 6 60 6 obsidian", "filled")
    server.ask("execute in minecraft:lone run fill 5 61 5 5 61 5 end_portal", "filled")
    server.say("execute in minecraft:lone run tp Anna 1.5 61 1.5")
    trial.comes("lone", "Anna", "Anna is in an End")
    time.sleep(0.8)
    server.say("execute in minecraft:lone run tp Anna 5.5 61.2 5.5")
    trial.comes("overworld", "Anna", "nobody stays in an End they leave")
    anna.leave()
    server.stop()


TRIALS = {
    "players-join": join,
    "players-gone": gone,
    "players-beds": beds,
    "players-kept": kept,
    "players-crash": crash,
    "players-respawn": respawn,
}
