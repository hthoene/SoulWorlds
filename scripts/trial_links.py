"""Nether and End portals of linked worlds: there and back, and everything that may stand in the way."""

import re
import time

from server import report
from trial_rules import Trial
from trial_travel import Player

SECONDS = 15
# Portals in the arena, whose floor is at -60, and where one stands in them.
NETHER, END = "22 -59 8.5", "40.5 -60 8.5"


# What these trials are about does not change with what players carry.
ONE_GROUP = {"groups.toml": '[groups.default]\nworlds = ["*"]\nshares = ["all"]\n'}


class Links(Trial):
    def __init__(self, worlds, name, files=None):
        super().__init__(worlds, name, files or ONE_GROUP)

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


# A portal of a stronghold in the arena, high up: lava below it, and frames around it to stand on.
LAVA = "40.5 -49.5 8.5"
STRONGHOLD = (
    "fill 38 -53 6 42 -51 10 stone",
    "fill 39 -52 7 41 -51 9 air",
    "fill 39 -52 7 41 -52 9 lava",
    "fill 38 -50 6 42 -50 10 end_portal_frame[eye=true]",
    "fill 39 -50 7 41 -50 9 end_portal",
)


def over_lava(worlds, name, program, *players):
    trial, *players = begin(worlds, name, program, *players)
    # Only the portal shall hurt anybody.
    trial.inside("gamerule spawn_mobs false", "is now set to")
    for line in STRONGHOLD:
        trial.inside(line, "filled")
    return trial, *players


def on_ground(trial, name, what, kind="player"):
    """Somebody stands on a frame, unhurt, and is still there a moment later."""
    x, y, z = trial.place(name if kind == "player" else f"@e[type={kind},name={name},limit=1]")
    is_beside = max(abs(x - 40.5), abs(z - 8.5)) > 1.5 and max(abs(x - 40.5), abs(z - 8.5)) < 3
    if not is_beside or not -49.5 < y < -48:
        raise ValueError(f"not so: {what}, but at {x} {y} {z}")
    if kind == "player":
        for data, good in (("Health", "20.0f"), ("Fire", "0s|-20s|-1s")):
            trial.server.ask(f"data get entity {name} {data}", f"entity data: ({good})")
    report("ok ", what)


def lava(worlds, program):
    """Players who wait at an End portal over lava, or are refused there."""
    trial, ben = over_lava(worlds, "-links-lava", program, "Ben")
    server, do = trial.server, trial.do
    others(trial)

    def enters(answer, what):
        start = len(ben.heard)
        trial.enter("Ben", LAVA)
        report("ok ", ben.reads(answer, start))
        on_ground(trial, "Ben", what)

    # Refused, and again at once: the portal asks each time.
    do("modify arena_the_end set player-limit 0", "is now 0")
    enters("Nobody may go to arena_the_end", "who is refused stands beside the portal")
    start = len(ben.heard)
    trial.inside(f"tp Ben {LAVA}")
    report("ok ", ben.reads("Nobody may go to arena_the_end", start))
    on_ground(trial, "Ben", "and does so when they go in again at once")
    do("modify arena_the_end reset player-limit", "player-limit of")
    server.say("worlds config world.enforce-access true")
    enters("You may not go to", "the same without the right to go there")
    server.say("worlds config world.enforce-access false")
    do("np link end arena arena", "switched off")
    enters("This portal is switched off", "and at one that is switched off")
    do("np unlink end arena", "By name they lead to arena_the_end")

    # With a fee: refused without, there with it.
    for name, value in (("amount", "2"), ("currency", "diamond"), ("enabled", "true")):
        do(f"modify arena_the_end set entryfee-{name} {value}", "is now")
    enters("diamond", "and without the fee")
    server.say("give Ben diamond 9")
    start, began = len(server.lines), time.monotonic()
    trial.enter("Ben", LAVA)
    server.wait_for("Ben changes the world", 8, start)
    report("ok ", f"who pays goes after {time.monotonic() - began - 0.8:.2f} s")
    trial.comes("arena_the_end", "Ben", "and is on the platform", "100.5 49 0.5", "..3")
    do("modify arena_the_end reset entryfee-enabled", "is now false")

    # A world that opens meanwhile.
    server.say(f"execute in minecraft:arena run tp Ben 8 -60 8")
    do("unload arena_the_end --remove-players", "arena_the_end is unloaded")
    enters("arena_the_end is not loaded", "and if the target is not loaded")
    trial.inside("tp Ben 8 -60 8")
    time.sleep(0.8)
    start = len(server.lines)
    server.say(f"worlds load arena_the_end\nexecute in minecraft:arena run tp Ben {LAVA}")
    report("ok ", server.wait_for("arena_the_end is loaded", 20, start))
    trial.comes("arena_the_end", "Ben", "into a world that is opening", "100.5 49 0.5", "..3")

    server.stop()


def lava_waiting(worlds, program):
    """Players who wait there for a spawn where nothing has been made yet."""
    trial, ben = over_lava(worlds, "-links-lava-waiting", program, "Ben")
    server, do = trial.server, trial.do
    server.say("give Ben emerald 5")
    do("create slow normal", "slow is ready")
    do("np link end arena slow", "lead to")
    do("setspawn slow:9000,90,9000", "The spawn of slow is")
    trial.enter("Ben", LAVA)
    # The portal is asked in the next tick.
    time.sleep(0.2)
    on_ground(trial, "Ben", "who waits stands beside the portal")
    start = len(server.lines)
    ben.leave()
    server.wait_for("Ben lost connection", 8, start)
    if any("Ben changes the world" in line for line in server.lines[start:]):
        raise ValueError("Ben has left too late")
    ben = Player(program, server, "Ben")
    on_ground(trial, "Ben", "who leaves meanwhile is still there when they come back")
    do("setspawn slow:-9000,90,9000", "The spawn of slow is")
    start = len(ben.heard)
    trial.enter("Ben", LAVA)
    server.say("worlds unload slow --remove-players")
    report("ok ", ben.reads("slow is not loaded", start))
    on_ground(trial, "Ben", "and if the target closes meanwhile")
    server.ask("clear Ben emerald 0", "Found 5 matching")

    server.stop()


def lava_things(worlds, program):
    """What is no player at the same portal, and the main world's own portal."""
    trial, ben = over_lava(worlds, "-links-lava-things", program, "Ben")
    server, do = trial.server, trial.do
    others(trial)
    ask = server.ask
    do("create slow normal", "slow is ready")
    do("np link end arena slow", "lead to")
    # So that the console finds what arrives at its spawn.
    ask("execute in minecraft:slow run forceload add -48 -48 48 48", "force loaded")
    do("setspawn slow:8,120,8", "The spawn of slow is")
    do("unload slow", "slow is unloaded")

    def drop(name, kind):
        data = 'Item:{id:"stone",count:1},' if kind == "item" else ""
        trial.inside(f'summon {kind} 40.5 -49 8.5 {{{data}CustomName:"{name}"}}', "Summoned")

    for name, kind in (("one", "item"), ("two", "pig")):
        drop(name, kind)
        trial.stays("arena", name, f"{kind}: not burnt if the target is not loaded", kind=kind)
    trial.inside("kill @e[type=pig]")
    trial.inside("kill @e[type=item]")
    time.sleep(0.2)
    start = len(server.lines)
    server.say("worlds load slow")
    for name, kind in (("three", "item"), ("four", "pig")):
        drop(name, kind)
    report("ok ", server.wait_for("slow is loaded", 20, start))
    for name, kind in (("three", "item"), ("four", "pig")):
        trial.comes("slow", name, f"{kind}: there once the target is open", kind=kind)

    # Somebody in a cart who may not go.
    do("modify slow set player-limit 0", "is now 0")
    trial.inside('summon minecart 10 -60 8 {CustomName:"cart"}', "Summoned")
    trial.inside("tp Ben 10 -60 9")
    time.sleep(0.5)
    ask("execute in minecraft:arena run ride Ben mount @e[type=minecart,name=cart,limit=1]", "started riding|now riding")
    start = len(ben.heard)
    server.say(f"execute in minecraft:arena as @e[type=minecart,name=cart] run tp @s {LAVA}")
    report("ok ", ben.reads("Nobody may go to slow", start))
    time.sleep(1)
    on_ground(trial, "cart", "a cart is put beside the portal", kind="minecart")
    ask("execute as Ben on vehicle if entity @s[name=cart]", "Test passed")

    # The portal of the main world, which the server itself leads to the End.
    ask("ride Ben dismount", "")
    ask("execute in overworld run forceload add 32 0 47 15", "force loaded")
    for line in STRONGHOLD:
        ask(f"execute in overworld run {line}", "filled")
    for name, value in (("amount", "2"), ("currency", "diamond"), ("enabled", "true")):
        do(f"modify the_end set entryfee-{name} {value}", "is now")
    start = len(ben.heard)
    trial.enter("Ben", LAVA, "overworld")
    report("ok ", ben.reads("diamond", start))
    on_ground(trial, "Ben", "refused at the main world's own portal")
    time.sleep(3)
    server.say("give Ben diamond 9")
    start = len(ben.heard)
    trial.enter("Ben", LAVA, "overworld")
    trial.comes("the_end", "Ben", "and there with the fee")
    report("ok ", ben.reads("It has cost you", start))
    server.stop()


TRIALS = {
    "links": ways,
    "links-terms": terms,
    "links-things": things,
    "links-off": off,
    "links-lava": lava,
    "links-lava-waiting": lava_waiting,
    "links-lava-things": lava_things,
}
