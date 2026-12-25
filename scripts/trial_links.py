"""Nether and End portals of linked worlds: there and back, and everything that may stand in the way."""

import re
import time

from server import report
from trial_rules import Trial
from trial_travel import Player

SECONDS = 15
# Portals in the arena, whose floor is at -60, and where one stands in them.
NETHER, END = "22 -59 8.5", "40.5 -60 8.5"


class Links(Trial):
    def at(self, world, name, place="0 0 0", within="", kind="player"):
        """Whether somebody is in a world, perhaps near a place."""
        return f"in minecraft:{world} positioned {place} if entity @e[type={kind},name={name},distance={within or '0..'}]"

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def comes(self, world, name, what, place="0 0 0", within="", kind="player"):
        end = time.monotonic() + SECONDS
        while not self.is_so(self.at(world, name, place, within, kind)):
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}")
            time.sleep(0.05)
        report("ok ", what)

    def stays(self, world, name, what, kind="player"):
        time.sleep(1.2)
        if not self.is_so(self.at(world, name, kind=kind)):
            raise ValueError(f"not so: {what}")
        report("ok ", what)

    def enter(self, name, place, world="arena"):
        """Puts somebody outside, and then into a portal, long enough after the last one."""
        self.server.say(f"execute in minecraft:{world} run tp {name} 8 -60 8")
        time.sleep(0.8)
        self.server.say(f"execute in minecraft:{world} run tp {name} {place}")

    def place(self, name):
        line = self.server.ask(f"data get entity {name} Pos", r"entity data: \[")
        return [float(axis) for axis in re.findall(r"(-?[\d.]+)d", line)]


def begin(worlds, name, program, *players):
    trial = Links(worlds, name)
    server, do = trial.server, trial.do
    do("create arena normal --generator flat -f 8,-60,8", "arena is ready")
    trial.inside("forceload add -32 -32 63 32", "force loaded")
    trial.ask("gamerule players_nether_portal_default_delay 0", "is now set to")
    for line in (
        "fill 20 -60 8 23 -56 8 obsidian",
        "fill 21 -59 8 22 -57 8 nether_portal[axis=x]",
        "fill 40 -60 8 40 -60 8 end_portal",
    ):
        trial.inside(line, "filled")
    server.say("defaultgamemode survival")
    return trial, *(Player(program, server, player) for player in players)


def others(trial):
    """The worlds that belong to the arena by their names."""
    trial.do("create arena_nether nether --generator flat -f 1,10,1", "arena_nether is ready")
    trial.do("create arena_the_end the_end --generator void", "arena_the_end is ready")


def ways(worlds, program):
    """There and back."""
    trial, anna = begin(worlds, "-links", program, "Anna")
    server, do, ask = trial.server, trial.do, trial.ask

    # Nothing belongs to it yet.
    do("debug", "awake: .*Links")
    start = len(anna.heard)
    trial.enter("Anna", NETHER)
    report("ok ", anna.reads("This portal leads to no world", start))
    # The scripted player does not follow, so only what the server has given it can be seen.
    motion = server.ask("data get entity Anna Motion", r"entity data: \[")
    if not re.search(r"0\.0d, 0\.\d+d, -0\.[1-9]", motion):
        raise ValueError(f"Anna was not pushed out: {motion}")
    trial.stays("arena", "Anna", "Anna stays")
    trial.enter("Anna", END)
    trial.stays("arena", "Anna", "nor does she go to the End")

    # By name, there and back.
    others(trial)
    do("np list", "arena <---> arena_nether .* by name")
    trial.enter("Anna", NETHER)
    trial.comes("arena_nether", "Anna", "through the Nether portal", "2.75 4 1", "..20")
    x, y, z = trial.place("Anna")
    time.sleep(0.8)
    server.say("execute in minecraft:arena_nether run tp Anna 200 100 200")
    time.sleep(0.8)
    server.say(f"execute in minecraft:arena_nether run tp Anna {x} {y} {z}")
    trial.comes("arena", "Anna", "and back to the same one", "22 -59 8.5", "..4")

    trial.enter("Anna", END)
    trial.comes("arena_the_end", "Anna", "through the End portal", "100.5 49 0.5", "..3")
    trial.stays("arena_the_end", "Anna", "and stands on a platform")
    ask("execute in minecraft:arena_the_end if block 98 48 -2 obsidian", "Test passed")
    ask("execute in minecraft:arena_the_end if block 102 48 2 obsidian", "Test passed")
    end_portal = "fill 100 49 3 100 49 3 end_portal"
    server.say(f"execute in minecraft:arena_the_end run {end_portal}")
    server.say("execute in minecraft:arena_the_end run fill 100 48 3 100 48 3 obsidian")
    server.say("execute in minecraft:arena_the_end run tp Anna 100.5 49 3.5")
    trial.comes("arena", "Anna", "and back to the spawn of its world", "8 -60 8", "..5")
    server.say("execute in minecraft:arena run spawnpoint Anna -20 -60 -20")
    trial.enter("Anna", END)
    trial.comes("arena_the_end", "Anna", "once more")
    time.sleep(0.8)
    server.say("execute in minecraft:arena_the_end run tp Anna 100.5 49 3.5")
    trial.comes("arena", "Anna", "and back to her bed", "-20 -60 -20", "..5")

    server.stop()


def terms(worlds, program):
    """Access, player limit and fee."""
    trial, ben = begin(worlds, "-links-terms", program, "Ben")
    server, do = trial.server, trial.do
    others(trial)
    # The rules of the world count.
    do("modify arena_nether set player-limit 0", "player-limit of arena_nether is now 0")
    do("modify arena_the_end set player-limit 0", "player-limit of arena_the_end is now 0")
    for place, world in ((NETHER, "arena_nether"), (END, "arena_the_end")):
        start = len(ben.heard)
        trial.enter("Ben", place)
        report("ok ", ben.reads(f"Nobody may go to {world}", start))
        trial.stays("arena", "Ben", f"Ben does not get into {world}")
        do(f"modify {world} reset player-limit", "player-limit of")
        do(f"modify {world} set entryfee-amount 2", "is now 2")
        do(f"modify {world} set entryfee-currency diamond", "is now")
        do(f"modify {world} set entryfee-enabled true", "is now true")
        start = len(ben.heard)
        trial.enter("Ben", place)
        report("ok ", ben.reads("diamond", start))
        trial.stays("arena", "Ben", "without the fee neither")
        server.say("give Ben diamond 3")
        start = len(ben.heard)
        trial.enter("Ben", place)
        trial.comes(world, "Ben", f"who pays gets into {world}")
        report("ok ", ben.reads("It has cost you", start))
        time.sleep(0.8)
        server.say("clear Ben")
    server.say('worlds config world.enforce-access true')
    server.say("give Ben diamond 9")
    start = len(ben.heard)
    trial.enter("Ben", NETHER)
    report("ok ", ben.reads("You may not go to", start))
    server.say('worlds config world.enforce-access false')
    for world in ("arena_nether", "arena_the_end"):
        do(f"modify {world} reset entryfee-enabled", "is now false")

    server.stop()


def things(worlds, program):
    """What is no player."""
    trial, ben = begin(worlds, "-links-things", program, "Ben")
    server, do = trial.server, trial.do
    others(trial)
    # Things, and somebody on one.
    def drop(name, place, kind="item"):
        data = '{Item:{id:"stone",count:1},CustomName:"%s"}' % name if kind == "item" else '{CustomName:"%s",NoAI:1b}' % name
        trial.inside(f"summon {kind} {place} {data}", "Summoned")

    server.say("execute in minecraft:arena_nether run forceload add -32 -32 32 32")
    server.say("execute in minecraft:arena_the_end run forceload add 96 -16 111 15")
    drop("one", "22 -59 8.5")
    trial.comes("arena_nether", "one", "a thing through the Nether portal", kind="item")
    server.say("execute in minecraft:arena_the_end run fill 98 48 -2 102 48 2 air")
    drop("two", "40.5 -59.8 8.5")
    trial.comes("arena_the_end", "two", "and one through the End portal", kind="item")
    trial.stays("arena_the_end", "two", "lies on the platform", kind="item")
    server.say("execute in minecraft:arena_the_end run fill 100 48 3 100 48 3 obsidian")
    server.say("execute in minecraft:arena_the_end run fill 100 49 3 100 49 3 end_portal")
    server.say("execute in minecraft:arena_the_end run summon pig 100.5 49 3.5 {CustomName:\"three\",NoAI:1b}")
    trial.comes("arena", "three", "a being out of the End", "8 -60 8", "..5", kind="pig")
    drop("cart", "10 -60 8", "minecart")
    trial.inside("tp Ben 10 -60 9")
    time.sleep(0.5)
    server.ask("execute in minecraft:arena run ride Ben mount @e[type=minecart,name=cart,limit=1]", "started riding|now riding")
    do("modify arena_nether set player-limit 0", "is now 0")
    start = len(ben.heard)
    server.say("execute in minecraft:arena as @e[type=minecart,name=cart] run tp @s 22 -59 8.5")
    report("ok ", ben.reads("Nobody may go to arena_nether", start))
    trial.stays("arena", "cart", "a vehicle stays with who may not go", kind="minecart")
    do("modify arena_nether reset player-limit", "player-limit of")
    server.say("execute in minecraft:arena as @e[type=minecart,name=cart] run tp @s 10 -60 8")
    server.say("execute in minecraft:arena as @e[type=minecart,name=cart] run data merge entity @s {PortalCooldown:0}")
    time.sleep(0.5)
    server.say("execute in minecraft:arena as @e[type=minecart,name=cart] run tp @s 22 -59 8.5")
    trial.comes("arena_nether", "cart", "and goes with who may", kind="minecart")
    trial.comes("arena_nether", "Ben", "who comes along")
    server.say("ride Ben dismount")

    server.stop()


def off(worlds, program):
    """Portals that lead nowhere, and worlds that are not there."""
    trial, anna, ben = begin(worlds, "-links-off", program, "Anna", "Ben")
    server, do = trial.server, trial.do
    others(trial)
    # Unlinked, switched off, unloaded, deleted.
    do("np link nether arena arena", "Nether portals in arena are switched off")
    start = len(anna.heard)
    trial.enter("Anna", NETHER)
    report("ok ", anna.reads("This portal is switched off", start))
    do("np link nether arena the_nether", "lead to")
    trial.enter("Anna", NETHER)
    trial.comes("the_nether", "Anna", "to a world linked by command")
    do("np unlink nether arena", "By name they lead to arena_nether")
    server.say("execute in minecraft:arena run tp Ben 8 -60 8")
    time.sleep(0.8)
    do("unload arena_nether --remove-players", "arena_nether is unloaded")
    start = len(anna.heard)
    trial.enter("Anna", NETHER)
    report("ok ", anna.reads("arena_nether is not loaded", start))
    trial.stays("arena", "Anna", "Anna stays")
    # Whoever stands inside while it opens goes as soon as it is there.
    server.say("execute in minecraft:arena run tp Anna 8 -60 8")
    time.sleep(0.8)
    start = len(server.lines)
    server.say(f"worlds load arena_nether\nexecute in minecraft:arena run tp Anna {NETHER}")
    report("ok ", server.wait_for("arena_nether is loaded", 20, start))
    trial.comes("arena_nether", "Anna", "through a portal to a world that is opening")
    do("np link end arena arena_nether", "End portals in arena lead to")
    do("remove arena_nether -r", "not known any more")
    start = len(anna.heard)
    trial.enter("Anna", END)
    report("ok ", anna.reads("This portal leads to no world", start))
    do("np list end", "there is no such world")

    # The same after a restart, and nothing without the part.
    anna.leave()
    ben.leave()
    server.stop()
    server.start()
    do("np list end", "there is no such world")
    do("np unlink end arena", "By name they lead to arena_the_end")
    server.stop()
    own = server.folder / "plugins/soulworlds/config.toml"
    own.write_text(own.read_text().replace("netherportals = true", "netherportals = false"))
    server.start()
    server.ask("worlds np list", "(?i)unknown|no command|incorrect")
    if "Links" in server.ask("worlds debug", "awake|rest"):
        raise ValueError("a handler is awake for a part that is off")
    server.stop()


TRIALS = {"links": ways, "links-terms": terms, "links-things": things, "links-off": off}
