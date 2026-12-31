"""Portals of worlds: who enters them, what they do, what goes through besides, and what they are filled with."""

import shutil
import time

from server import report
from trial_links import Links
from trial_travel import Player

# A portal in the arena, whose floor is at -60. It lies over the border between two chunks.
BOX = "14,-60,8:17,-58,8"
BEFORE = "15.5 -60 5.5"


class Portals(Links):
    def does(self, player, line):
        player.process.stdin.write(line + "\n")
        player.process.stdin.flush()

    def walk(self, player, place=BEFORE, world="arena", step="0 0.5", steps=6):
        """Puts somebody before a portal, and lets them walk through it."""
        # The last one may just have worked for them.
        time.sleep(1)
        start = len(player.heard)
        self.server.say(f"execute in minecraft:{world} run tp {player.name} {place}")
        # Whoever walks before the server has put them there does so elsewhere.
        player.reads("", start, kind="at")
        time.sleep(0.5)
        self.does(player, f"walk {step} {steps}")

    def rides(self, name, vehicle):
        """What is on no vehicle says nothing."""
        line = f"{name} rides {vehicle}"
        start = len(self.server.lines)
        for _ in range(20):
            self.server.say(f"execute as {name} on vehicle run say {line}")
            time.sleep(0.1)
            if any(f"[{vehicle}] {line}" in heard for heard in self.server.lines[start:]):
                return report("ok ", line)
        raise ValueError(f"not so: {line}")

    def are(self, block, places, what, after=0):
        """One by one: of several conditions the server answers only the last."""
        time.sleep(after)
        for at in places:
            condition = f"in minecraft:arena if block {at} {block}"
            if after and not self.is_so(condition):
                raise ValueError(f"not so: {what} ({at})")
            self.becomes(condition, f"{what} ({at})")

    def outside(self, player):
        self.inside(f"tp {player.name} 8 -60 0")
        self.comes("arena", player.name, f"{player.name} is outside", "8 -60 0", "..2")

    def moves(self, name, what):
        self.do(f"p modify {name} {what}", f"of {name} is now")

    def sets(self, what):
        self.do(f"p config {what}", "is now")

    def refused(self, player, answer, what, **walk):
        start = len(player.heard)
        self.walk(player, **walk)
        report("ok ", player.reads(answer, start))
        self.stays("arena", player.name, what)


def begin(worlds, name, program, *players):
    """An arena with a portal `gate` that leads to the world `there`."""
    trial = Portals(worlds, name)
    server, do = trial.server, trial.do
    do("create arena normal --generator flat -f 8,-60,0", "arena is ready")
    do("create there normal --generator flat -f 8,-60,8", "there is ready")
    trial.inside("forceload add -32 -32 63 32", "force loaded")
    server.say("execute in minecraft:there run forceload add -32 -32 63 32")
    server.say("defaultgamemode survival")
    server.say("execute in minecraft:arena run gamerule spawn_mobs false")
    server.ask("setworldspawn 0 -60 0", "spawn point")
    first, *others = players
    anna = Player(program, server, first)
    server.ask(f"op {first}", "Made")
    # The first corner with the left button, the second one with the right.
    server.say(f"gamemode survival {first}")
    trial.inside(f"tp {first} 14.5 -60 7.5")
    trial.comes("arena", first, f"{first} is there", "14.5 -60 7.5", "..2")
    trial.inside("setblock 14 -60 8 stone", "Changed")
    trial.inside("setblock 17 -58 8 stone", "Changed")
    report("ok ", anna.types("/worlds portals create gate", "Select a box first"))
    report("ok ", anna.types("/worlds portals wand", "Click one corner"))
    time.sleep(0.3)
    trial.does(anna, "break 0 0 1")
    report("ok ", anna.reads("Corner 1: 14, -60, 8"))
    trial.does(anna, "click main 3 2 1")
    report("ok ", anna.reads("Corner 2: 17, -58, 8"))
    report("ok ", anna.types("/worlds portals create gate there", "with 12 blocks"))
    trial.inside("setblock 14 -60 8 air", "Changed")
    trial.inside("setblock 17 -58 8 air", "Changed")
    server.say(f"clear {first}")
    trial.do("debug", "awake: .*Portals")
    return trial, anna, *(Player(program, server, player) for player in others)


def walking(worlds, program):
    """On foot: access, price, actions, once each time, and after a restart."""
    trial, anna, ben = begin(worlds, "-portals", program, "Anna", "Ben")
    server, do = trial.server, trial.do

    trial.walk(anna)
    trial.comes("there", "Anna", "through the first chunk", "8 -60 8", "..5")
    trial.walk(anna, "16.5 -60 11.5", step="0 -0.5")
    trial.comes("there", "Anna", "and through the second one")
    trial.outside(anna)

    # Walking on inside is not entering again, nor is crossing the border.
    do("p modify gate action-type command", "action-type of gate is now command")
    trial.moves("gate", "action console: say %player% came from %world%")
    start = len(server.lines)
    trial.walk(anna, "13.4 -60 8.5", step="0.4 0", steps=8)
    server.wait_for("Anna came from arena", 8, start)
    time.sleep(1.5)
    trial.does(anna, "walk -0.1 0 4")
    time.sleep(0.7)
    count = sum("Anna came from arena" in line for line in server.lines[start:])
    server.expect(count == 1, f"it worked {count} times")
    trial.moves("gate", "action gamerule raids")
    start = len(ben.heard)
    trial.moves("gate", "no-permission-message &cNot you, {player}.")
    trial.refused(ben, "Not you, Ben.", "Ben may not go in")
    trial.sets("portal-usage.enforce-portal-access false")
    trial.moves("gate", "action me waves")
    trial.walk(ben)
    report("ok ", ben.reads("waves", start, "heard"))
    # Whoever may not do something may not do it with a portal either.
    trial.moves("gate", "action worlds unload there")
    trial.walk(ben)
    trial.stays("arena", "Ben", "a command runs with the rights of the player")
    do("list", "there")
    trial.moves("gate", "destination there")

    # Its own price, and the fee of the world besides.
    trial.moves("gate", "price 2")
    trial.moves("gate", "currency emerald")
    trial.moves("gate", "action-success-message Bye, {player}!")
    trial.refused(ben, "2 item.minecraft.emerald", "Ben cannot pay")
    server.ask("give Ben emerald 3", "Gave 3")
    for name, value in (("amount", "1"), ("currency", "diamond"), ("enabled", "true")):
        do(f"modify there set entryfee-{name} {value}", "is now")
    trial.refused(ben, "1 item.minecraft.diamond", "nor the fee of the world")
    server.ask("clear Ben emerald 0", "Found 3 matching")
    server.ask("give Ben diamond 1", "Gave 1")
    start = len(ben.heard)
    trial.walk(ben)
    trial.comes("there", "Ben", "who pays both goes")
    for text in ("Bye, Ben!", "It has cost you 2 item.minecraft.emerald", "It has cost you 1 item.minecraft.diamond"):
        report("ok ", ben.reads(text, start))
    server.ask("clear Ben emerald 0", "Found 1 matching")
    do("modify there reset entryfee-enabled", "is now false")
    server.say("clear Ben")

    # Portals that only tell what they are.
    report("ok ", anna.types("/worlds portals debug on", "only tell you"))
    trial.refused(anna, "You are in the portal gate", "and Anna stays")
    report("ok ", anna.types("/worlds portals debug", "work for you again"))

    # After a restart, and without the part.
    trial.moves("gate", "price 0")
    anna.leave()
    ben.leave()
    server.stop()
    server.start()
    do("p info gate", "location: 14,-60,8:17,-58,8")
    anna = Player(program, server, "Anna")
    trial.walk(anna)
    trial.comes("there", "Anna", "the same after a restart")
    server.say("worlds tp Anna p:gate:n")
    trial.comes("arena", "Anna", "and back to the portal itself", "16 -60 8.5", "..2")
    trial.stays("arena", "Anna", "where nobody goes in by arriving")
    do("p remove gate", "The portal gate is gone")
    if "Portals" in server.ask("worlds debug", "awake|rest"):
        raise ValueError("a handler is awake without a portal")
    anna.leave()
    server.stop()


def targets(worlds, program):
    """Worlds that may not be entered, are not there, or are only opening."""
    trial, anna, ben = begin(worlds, "-portals-worlds", program, "Anna", "Ben")
    server, do = trial.server, trial.do
    trial.sets("portal-usage.enforce-portal-access false")
    do("modify there set player-limit 0", "is now 0")
    trial.refused(ben, "Nobody may go to there", "the rules of the world count")
    do("modify there reset player-limit", "player-limit of")
    do("config world.enforce-access true", "is now")
    trial.refused(ben, "You may not go to there", "also who may go there at all")
    do("config world.enforce-access false", "is now")

    do("unload there", "there is unloaded")
    trial.refused(ben, "there is not loaded", "a world that is not loaded")
    # Over nothing: whoever has to stay is put beside the portal.
    trial.inside("fill 30 -50 8 33 -48 8 air", "filled|No blocks")
    trial.inside("fill 28 -51 4 35 -51 7 stone", "filled")
    trial.moves("gate", "location arena:30,-50,8:33,-48,8")
    start = len(ben.heard)
    trial.walk(ben, "31.5 -50 5.5")
    report("ok ", ben.reads("there is not loaded", start))
    trial.comes("arena", "Ben", "nobody falls out of a portal that does not take them", "31.5 -50 6.5", "..2.5")
    trial.stays("arena", "Ben", "and stays there")
    trial.moves("gate", f"location arena:{BOX}")
    trial.walk(ben, steps=4)
    start = len(server.lines)
    server.say("worlds load there")
    time.sleep(1.1)
    trial.does(ben, "walk 0 0.5 4")
    server.wait_for("there is loaded", 20, start)
    trial.outside(ben)
    trial.walk(ben)
    trial.comes("there", "Ben", "and there again once it is loaded")

    trial.outside(ben)
    do("remove there", "not known any more")
    trial.refused(ben, "There is no world there", "a world that is gone")
    trial.inside("setblock 60 -60 0 stone", "Changed")
    trial.moves("gate", "destination e:arena:60.5,-59,0.5")
    trial.walk(ben)
    trial.comes("arena", "Ben", "a place in the same world", "60.5 -59 0.5", "..1")
    anna.leave()
    ben.leave()
    server.stop()


def things(worlds, program):
    """Vehicles with and without players, and beings."""
    trial, anna, ben = begin(worlds, "-portals-things", program, "Anna", "Ben")
    server, do = trial.server, trial.do
    trial.sets("portal-usage.enforce-portal-access false")

    def summon(name, kind, place="15.5 -60 5.5", data=""):
        trial.inside(f'summon {kind} {place} {{CustomName:"{name}"{data}}}', "Summoned")

    def push(name, kind):
        trial.inside(f"execute as @e[type={kind},name={name}] run data merge entity @s {{Motion:[0.0d,0.1d,0.35d]}}")

    trial.inside("fill 15 -60 3 15 -60 14 rail", "filled")
    summon("cart", "minecart")
    trial.inside("tp Ben 15.5 -60 4.5")
    time.sleep(0.5)
    mount = "execute in minecraft:arena run ride Ben mount @e[type={},name={},limit=1]"
    server.ask(mount.format("minecart", "cart"), "started riding")
    push("cart", "minecart")
    trial.stays("arena", "Ben", "who rides is left alone as long as the setting is off")
    server.say("ride Ben dismount")
    trial.inside("kill @e[type=minecart]")
    trial.sets("portal-usage.teleport-vehicles true")
    do("debug", "awake: .*Riding")

    summon("carts", "minecart")
    trial.inside("tp Ben 15.5 -60 4.5")
    time.sleep(1)
    server.ask(mount.format("minecart", "carts"), "started riding")
    push("carts", "minecart")
    trial.comes("there", "Ben", "Ben rides through")
    trial.comes("there", "carts", "and the cart comes along", kind="minecart")
    trial.rides("Ben", "carts")
    server.say("ride Ben dismount")

    # Two in a boat that Anna steers. Both get what the world has for everybody who comes.
    do("modify there set gamemode adventure", "is now adventure")
    trial.inside("fill 15 -60 3 15 -60 14 air", "filled")
    summon("boat", "oak_boat")
    for name in ("Anna", "Ben"):
        trial.inside(f"tp {name} 15.5 -60 4.5")
    time.sleep(1.2)
    for name in ("Anna", "Ben"):
        server.ask(mount.replace("Ben", name).format("oak_boat", "boat"), "started riding")
    do("modify there set entryfee-amount 1", "is now 1")
    do("modify there set entryfee-currency diamond", "is now")
    do("modify there set entryfee-enabled true", "is now true")
    start = len(anna.heard)
    trial.does(anna, "drive 15.5 -60 6.9")
    time.sleep(0.2)
    trial.does(anna, "drive 15.5 -60 8.1")
    report("ok ", anna.reads("costs", start))
    trial.stays("arena", "Ben", "nobody pays for others")
    do("modify there reset entryfee-enabled", "is now false")
    trial.does(anna, "drive 15.5 -60 6.9")
    time.sleep(1.2)
    trial.does(anna, "drive 15.5 -60 8.1")
    for name in ("Anna", "Ben"):
        trial.comes("there", name, f"{name} goes with the boat")
        trial.rides(name, "boat")
    # Anna is an operator, who keeps their own.
    trial.becomes("if entity @a[name=Ben,gamemode=adventure]", "Ben has the mode of the world")

    # What is no player.
    do("debug", "awake")
    summon("pig", "pig", "15.5 -60 8.5", ",NoAI:1b")
    trial.stays("arena", "pig", "a being stays as long as the portal does not take it", kind="pig")
    trial.moves("gate", "teleport-non-players yes")
    trial.stays("arena", "pig", "and as long as the setting is off", kind="pig")
    summon("lone", "minecart", "16.5 -60 8.5")
    trial.comes("there", "lone", "a cart goes alone", kind="minecart")
    trial.sets("portal-usage.teleport-entities true")
    trial.inside("kill @e[type=pig]")
    summon("cow", "cow", "15.5 -60 8.5", ",NoAI:1b")
    trial.comes("there", "cow", "a being goes", "8 -60 8", "..6", kind="cow")
    trial.stays("there", "cow", "and stays there", kind="cow")
    trial.inside('summon item 15.5 -60 8.5 {Item:{id:"stone",count:1},CustomName:"stone"}', "Summoned")
    trial.stays("arena", "stone", "a thing does not", kind="item")
    do("unload there --remove-players", "there is unloaded")
    summon("two", "cow", "15.5 -60 8.5", ",NoAI:1b")
    trial.stays("arena", "two", "nor does anything into a world that is not loaded", kind="cow")
    anna.leave()
    ben.leave()
    server.stop()


def filling(worlds, program):
    """Water, lava and purple blocks."""
    trial, anna, ben = begin(worlds, "-portals-fill", program, "Anna", "Ben")
    server, do = trial.server, trial.do
    corners = ("14 -60 8", "17 -60 8", "14 -58 8", "17 -58 8")

    def is_full(block, what):
        trial.are(block, corners, what)

    def uses(player, item, line):
        server.say(f"clear {player.name}")
        server.ask(f"give {player.name} {item}", "Gave 1")
        trial.inside(f"tp {player.name} 15.5 -60 6.5")
        time.sleep(0.8)
        trial.does(player, line)

    # On the floor below the portal.
    below = "click main 0 -1 2"
    # Buckets look for their block along the eyes.
    pour, take = "look 0 39\nuse main", "look 0 37\nclick main 0 0 2"
    uses(anna, "water_bucket", pour)
    report("ok ", anna.reads("The portal gate is filled now"))
    is_full("water", "filled with water")
    trial.are("air", ("15 -60 7", "13 -60 8"), "which does not run out", 2)
    uses(anna, "lava_bucket", pour)
    is_full("lava", "then with lava")
    trial.are("air", ("15 -60 9",), "which does not run out either", 2)
    uses(anna, "bucket", take)
    uses(anna, "flint_and_steel", below)
    is_full("nether_portal", "then with purple blocks")
    do("debug", "awake: .*Purple")
    trial.inside("setblock 15 -57 8 stone", "Changed")
    trial.inside("setblock 15 -57 8 air", "Changed")
    trial.inside("setblock 13 -60 8 stone", "Changed")
    trial.inside("setblock 13 -60 8 air", "Changed")
    trial.are("nether_portal", ("15 -58 8", "14 -60 8"), "which need no frame", 1)
    trial.walk(anna)
    trial.comes("there", "Anna", "through purple blocks", "8 -60 8", "..5")

    # Without a use they are no Nether portal, unless a setting says so.
    do("create arena_nether nether --generator flat -f 1,10,1", "arena_nether is ready")
    trial.inside("gamerule players_nether_portal_default_delay 0", "is now set to")
    do("p modify gate action-type command", "is now command")
    trial.inside("tp Ben 15.5 -60 8.5")
    trial.stays("arena", "Ben", "without a use they do nothing")
    trial.sets("portal-usage.portals-default-to-nether true")
    trial.inside("tp Ben 8 -60 0")
    time.sleep(1)
    trial.inside("tp Ben 15.5 -60 8.5")
    trial.comes("arena_nether", "Ben", "and lead to the Nether if they shall")

    uses(anna, "bucket", take)
    report("ok ", anna.reads("The portal gate is empty now"))
    is_full("air", "a bucket takes them out")

    # Rights, the frame, and what goes with the portal.
    trial.sets("portal-creation.frame-materials obsidian")
    start = len(anna.heard)
    uses(anna, "flint_and_steel", below)
    report("ok ", anna.reads("cannot be filled at this block", start))
    trial.are("air", ("15 -60 8",), "the frame has to be of something", 1)
    trial.sets('portal-creation.frame-materials []')
    uses(ben, "flint_and_steel", below)
    trial.becomes("in minecraft:arena if block 15 -60 8 fire", "without the right it is an ordinary fire")
    trial.inside("setblock 15 -60 8 air", "Changed")
    uses(anna, "flint_and_steel", below)
    is_full("nether_portal", "filled again")
    trial.sets("portal-creation.clear-on-remove true")
    do("p remove gate", "The portal gate is gone")
    is_full("air", "and gone with the portal")
    anna.leave()
    ben.leave()
    server.stop()


def editor(worlds, program, souledit):
    """With SoulEdit: its selection is the box, and a portal can be selected in it."""
    trial = Portals(worlds, "-portals-editor")
    server, do = trial.server, trial.do
    server.stop()
    shutil.copy(souledit, server.folder / "plugins")
    server.start()
    do("create arena normal --generator flat -f 8,-60,0", "arena is ready")
    anna = Player(program, server, "Anna")
    server.ask("op Anna", "Made")
    trial.inside("tp Anna 8 -60 0")
    trial.comes("arena", "Anna", "Anna is there")
    report("ok ", anna.types("/worlds portals create gate", "Select a box first"))
    report("ok ", anna.types("//pos1 14,-60,8", "14, -60, 8"))
    report("ok ", anna.types("//pos2 17,-58,8", "17, -58, 8"))
    report("ok ", anna.types("/worlds portals create gate", "with 12 blocks"))
    do("p info gate", "location: 14,-60,8:17,-58,8")
    report("ok ", anna.types("//pos1 1,-60,1", "1, -60, 1"))
    report("ok ", anna.types("/worlds portals select gate", "gate is selected"))
    time.sleep(0.5)
    report("ok ", anna.types("/worlds portals create same", "with 12 blocks"))
    do("p info same", "location: 14,-60,8:17,-58,8")
    report("ok ", anna.types("//sel sphere", ""))
    report("ok ", anna.types("//pos1 14,-60,8", ""))
    report("ok ", anna.types("/worlds portals create round", "Only a box can become a portal"))
    anna.leave()
    server.stop()


TRIALS = {
    "portals": walking,
    "portals-worlds": targets,
    "portals-things": things,
    "portals-fill": filling,
}
