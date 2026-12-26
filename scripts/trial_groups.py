"""Inventories per group of worlds: what goes, what stays, and that every item is there once."""

import json
import os
import random
import re
import time
from collections import Counter

from server import report
from trial_players import Players

GROUPS = """[groups.default]
worlds = ["overworld", "the_nether", "the_end"]
shares = ["all"]

[groups.arenas]
worlds = ["arena*"]
shares = ["inventory", "experience"]
"""
# Everything a player carries, as the game calls it.
CARRIED = ("Inventory", "equipment", "EnderItems", "XpLevel", "XpP", "XpTotal", "foodLevel", "foodSaturationLevel")
CARRIED += ("Health", "Air", "AbsorptionAmount")
ROUNDS = int(os.environ.get("ROUNDS", 8))
SWORD = 'diamond_sword[custom_name="Blade %d",lore=["Found below","the old mill"],enchantments={unbreaking:3},damage=%d]'


class Groups(Players):
    def items(self, name, field):
        line = self.server.ask(f"data get entity {name} {field}", "entity data: |Found no elements")
        return line.split("entity data: ", 1)[1] if "entity data: " in line else ""

    def carries(self, name):
        """What somebody carries, field by field."""
        return {field: self.items(name, field) for field in CARRIED}

    def is_same(self, before, name, what):
        now = self.carries(name)
        different = {field: (before[field], now[field]) for field in before if before[field] != now[field]}
        if different:
            raise ValueError(f"not so: {what}: {different}")
        report("ok ", what)

    def is_empty(self, name, what):
        for field in ("Inventory", "equipment", "EnderItems"):
            if re.search(r"id: ", self.items(name, field)):
                raise ValueError(f"not so: {what}: {self.items(name, field)}")
        report("ok ", what)

    def stored(self, name):
        line = self.server.ask(f"worldstrial record {name}", f"record of {name}: ")
        return Counter(json.loads(re.search(r"stored (\{.*?\})", line)[1]))

    def count(self, name):
        """Every item somebody has, worn or put away."""
        all = self.stored(name)
        for field in ("Inventory", "equipment", "EnderItems"):
            all += held(self.items(name, field))
        return all

    def counts(self, before, name, what):
        now = self.count(name)
        if now != before:
            raise ValueError(f"not so: {what}: more {now - before}, less {before - now}")
        report("ok ", what)

    def give(self, name, slot, item):
        self.server.ask(f"item replace entity {name} {slot} with {item}", "Replaced")

    def share(self, setting, value):
        self.do(f"config inventories.{setting} {value}", f"{setting} is now")

    def goes_at_once(self, name, world):
        self.server.ask(f"execute in minecraft:{world} run tp {name} 4.0 -60 4.0", "Teleported")

    def calm(self, world):
        """What a player has changes only if somebody does it."""
        for rule in ("natural_health_regeneration", "spawn_mobs"):
            self.server.say(f"execute in minecraft:{world} run gamerule {rule} false")

    def quiet(self):
        """Nothing the plugin has reported."""
        wrong = [line for line in self.server.lines if re.search(r"could not be changed|cannot be read|went wrong", line)]
        if wrong:
            raise ValueError(f"reported: {wrong[0]}")


def held(text):
    """Counts the items in a text of the game."""
    all = Counter()
    for item in re.finditer(r'count: (\d+), (?:Slot: \d+b, )?id: "([a-z_:]+)"|id: "([a-z_:]+)", count: (\d+)', text):
        all[item[2] or item[3]] += int(item[1] or item[4])
    # One alone may stand without its number.
    return all


def begin(worlds, name, program, groups=GROUPS):
    trial = Groups(worlds, name, program, {"groups.toml": groups})
    trial.create("arena")
    trial.server.say("defaultgamemode survival")
    for world in ("overworld", "arena"):
        trial.calm(world)
    return trial


def fill(trial, name, seed=0):
    """Fills every slot, some with items that are more than a kind and a number."""
    for slot in range(36):
        item = SWORD % (slot + seed, slot + 1) if slot % 3 == 0 else f"stone {slot + 1}"
        trial.give(name, f"container.{slot}", item)
    for slot, item in (("feet", "iron_boots"), ("legs", "iron_leggings"), ("chest", "iron_chestplate"), ("head", "iron_helmet")):
        trial.give(name, f"armor.{slot}", item)
    trial.give(name, "weapon.offhand", "torch 17")
    for slot in range(0, 27, 2):
        trial.give(name, f"enderchest.{slot}", SWORD % (900 + slot, 3) if slot % 4 == 0 else "oak_log 33")


def sets(worlds, program):
    """What a group shares, and what each world has for itself."""
    trial = begin(worlds, "-groups-sets", program)
    server = trial.server
    trial.create("arena_two")
    trial.calm("arena_two")
    anna = trial.joins("Anna")
    server.ask("execute if entity @a[name=Anna]", "Test passed")
    fill(trial, "Anna")
    server.ask("experience set Anna 12 levels", "Set")
    # The stronger one hides the longer one.
    server.ask("effect give Anna speed 900 0", "Applied")
    server.ask("effect give Anna speed 600 1", "Applied")
    server.ask("effect give Anna absorption 600 1", "Applied")
    server.ask("damage Anna 9 generic", "Applied")
    time.sleep(0.5)
    before, all = trial.carries("Anna"), trial.count("Anna")
    effects = re.sub(r"duration: \d+", "", trial.items("Anna", "active_effects"))
    trial.goes("Anna", "arena", "4 -60 4")
    trial.is_empty("Anna", "a world without the group begins empty")
    trial.counts(all, "Anna", "and nothing is lost")
    if "speed" in trial.items("Anna", "active_effects") or trial.items("Anna", "XpLevel") != "0":
        raise ValueError("effects or experience came along")
    trial.give("Anna", "container.4", "diamond 5")
    server.ask("experience set Anna 3 levels", "Set")
    server.ask("damage Anna 5 generic", "Applied")
    health = trial.items("Anna", "Health")
    trial.goes("Anna", "arena_two", "4 -60 4")
    trial.counts(all + Counter({"minecraft:diamond": 5}), "Anna", "nor in the next one")
    now = trial.carries("Anna")
    if "diamond" not in now["Inventory"] or now["XpLevel"] != "3" or now["Health"] == health:
        raise ValueError(f"the group shares inventory and experience, and nothing else: {now}")
    report("ok ", "a group shares what it says")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.is_same(before, "Anna", "and at home everything is as it was")
    if re.sub(r"duration: \d+", "", trial.items("Anna", "active_effects")) != effects:
        raise ValueError(f"other effects: {trial.items('Anna', 'active_effects')}, not {effects}")
    trial.record("Anna", r'wears \["group-\w+:all\+-last_location"\]', "one set is worn")
    for _ in range(20):
        trial.goes_at_once("Anna", "arena")
        trial.goes_at_once("Anna", "overworld")
    trial.is_same(before, "Anna", "twenty times there and back")
    anna.leave()
    server.stop()
    server.start()
    anna = trial.joins("Anna")
    trial.is_same(before, "Anna", "and after a restart")
    trial.goes("Anna", "arena", "4 -60 4")
    if "diamond" not in trial.items("Anna", "Inventory"):
        raise ValueError("the other set is gone")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.is_same(before, "Anna", "with both sets")
    trial.quiet()
    server.stop()


def hands(worlds, program):
    """What lies on the pointer, in a grid and in an open menu; a full inventory; a chest filled right before."""
    trial = begin(worlds, "-groups-hands", program)
    server = trial.server
    anna = trial.joins("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    fill(trial, "Anna")
    trial.give("Anna", "player.cursor", "diamond 7")
    trial.give("Anna", "player.crafting.1", SWORD % (77, 7))
    trial.give("Anna", "player.crafting.3", "stone 60")
    hands = Counter({"minecraft:diamond": 7, "minecraft:diamond_sword": 1, "minecraft:stone": 60})
    before = trial.count("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.is_empty("Anna", "with full hands to another world, where they are empty")
    trial.counts(before + hands, "Anna", "nothing is lost")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.counts(before + hands, "Anna", "nor on the way back without room")
    # What had no room comes back as soon as there is some.
    for slot in (0, 1, 2):
        trial.give("Anna", f"container.{slot}", "air")
    all = trial.count("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.counts(all, "Anna", "nor with room again")
    if trial.stored("Anna"):
        raise ValueError(f"still put away: {trial.stored('Anna')}")
    if "diamond" not in trial.items("Anna", "Inventory"):
        raise ValueError("the item from the pointer is not back")
    report("ok ", "what had no room is back")

    # A chest: whatever was put in stays in, the rest comes along.
    server.ask("clear Anna", "Removed")
    server.ask("setblock 1 -60 1 chest", "Changed the block")
    trial.give("Anna", "container.0", "emerald 9")
    trial.give("Anna", "container.1", SWORD % (5, 5))
    all = trial.count("Anna")
    start = len(anna.heard)
    anna.process.stdin.write("click main 1 0 1\n")
    anna.process.stdin.flush()
    anna.reads("", start, "screen")
    # The emeralds into the chest, the sword onto the pointer.
    anna.process.stdin.write("take 54\npick 55\n")
    anna.process.stdin.flush()
    time.sleep(0.3)
    trial.goes_at_once("Anna", "arena")
    trial.is_empty("Anna", "out of an open chest")
    trial.goes("Anna", "overworld", "0 -60 0")
    chest = held(server.ask("data get block 1 -60 1 Items", "block data: |Found no elements"))
    now = trial.count("Anna") + chest
    if now != all or not chest:
        raise ValueError(f"player and chest have {now}, the chest {chest}; before {all}")
    report("ok ", "chest and player have everything once")

    # A workbench gives back what lies in it.
    server.ask("setblock 1 -60 1 crafting_table", "Changed the block")
    server.ask("clear Anna", "Removed")
    for slot in range(36):
        trial.give("Anna", f"container.{slot}", f"stone {slot + 20}")
    all = trial.count("Anna")
    start = len(anna.heard)
    anna.process.stdin.write("click main 1 0 1\npick 10\npick 2\npick 11\n")
    anna.process.stdin.flush()
    time.sleep(1)
    trial.goes("Anna", "arena", "4 -60 4")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.counts(all, "Anna", "a workbench and the pointer")
    trial.quiet()
    server.stop()


def death(worlds, program):
    """Dying in a world and coming back in another one."""
    trial = begin(worlds, "-groups-death", program)
    server = trial.server
    anna = trial.joins("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    fill(trial, "Anna")
    server.ask("experience set Anna 9 levels", "Set")
    before = trial.carries("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.give("Anna", "container.4", "diamond 5")
    trial.give("Anna", "enderchest.0", "emerald 2")
    server.ask("worlds modify arena set respawn-world overworld", "respawn-world")
    server.ask("execute in minecraft:arena run forceload add 0 0 1 1", "force loaded")
    trial.dies(anna)
    trial.comes("overworld", "Anna", "who has died comes back in the main world")
    trial.is_same(before, "Anna", "with what they have there")
    if trial.stored("Anna") != Counter({"minecraft:emerald": 2}):
        raise ValueError(f"put away: {trial.stored('Anna')}")
    dropped = server.ask("execute in minecraft:arena run data get entity @e[type=item,limit=1,sort=nearest] Item", "entity data")
    if held(dropped) != Counter({"minecraft:diamond": 5}):
        raise ValueError(f"on the ground: {dropped}")
    report("ok ", "what was dropped lies in the other world, once")
    # The other way, and with what the game leaves them.
    server.ask("worlds modify overworld set respawn-world arena", "respawn-world")
    server.ask("gamerule keep_inventory true", "is now set to")
    trial.dies(anna)
    trial.comes("arena", "Anna", "and in the other one")
    if held(trial.items("Anna", "EnderItems")) != Counter({"minecraft:emerald": 2}) or trial.items("Anna", "XpLevel") != "0":
        raise ValueError("other things than those of the arena")
    trial.goes("Anna", "overworld", "0 -60 0")
    now = trial.carries("Anna")
    for field in ("Inventory", "equipment", "EnderItems", "XpLevel"):
        if now[field] != before[field]:
            raise ValueError(f"{field}: {now[field]}, not {before[field]}")
    report("ok ", "what one keeps on dying is there")
    trial.quiet()
    server.stop()


def modes(worlds, program):
    """A set for each game mode, switched on, off and on again."""
    trial = begin(worlds, "-groups-modes", program)
    server = trial.server

    def turns(mode):
        server.ask(f"gamemode {mode} Anna", "(?i)set Anna's game mode")
        time.sleep(0.2)

    def has(item, what):
        there = held(trial.items("Anna", "Inventory"))
        if there != (Counter({f"minecraft:{item}": 1}) if item else Counter()):
            raise ValueError(f"not so: {what}: {there}")
        report("ok ", what)

    trial.joins("Anna")
    server.ask("worlds config world.enforce-gamemode false", "enforce-gamemode is now")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.give("Anna", "container.0", SWORD % (1, 1))
    turns("creative")
    has("diamond_sword", "without a set of their own game modes share")
    turns("survival")
    trial.share("share-handling.enable-gamemode-share-handling", "true")
    turns("creative")
    has(None, "creative begins with nothing")
    trial.give("Anna", "container.0", "emerald")
    turns("survival")
    has("diamond_sword", "survival has its own")
    for _ in range(10):
        turns("creative")
        turns("survival")
    has("diamond_sword", "ten times there and back")
    turns("creative")
    trial.goes("Anna", "arena", "4 -60 4")
    has(None, "another world")
    trial.goes("Anna", "overworld", "0 -60 0")
    has("emerald", "and back in creative")
    trial.share("share-handling.enable-gamemode-share-handling", "false")
    turns("survival")
    has("emerald", "switched off, they keep what they carry")
    trial.share("share-handling.enable-gamemode-share-handling", "true")
    all = trial.count("Anna")
    turns("adventure")
    turns("survival")
    trial.counts(all, "Anna", "and nothing is lost by switching")
    trial.quiet()
    server.stop()


def join(worlds, program):
    """Groups that change while somebody is away, and a file that cannot be read."""
    trial = begin(worlds, "-groups-join", program)
    server = trial.server
    path = server.folder / "plugins/soulworlds/groups.toml"
    anna = trial.joins("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.give("Anna", "container.0", "diamond 5")
    before = trial.carries("Anna")
    anna.leave()
    # Somewhere else, without having gone there.
    trial.set("join-destination", "e:overworld:0,-60,0")
    trial.set("enable-join-destination", "true")
    anna = trial.joins("Anna")
    trial.is_empty("Anna", "whoever begins in another world has what is there")
    trial.give("Anna", "container.0", "emerald 3")
    anna.leave()
    trial.set("enable-join-destination", "false")
    # The arena shares with the main world now.
    path.write_text(GROUPS.replace('"the_end"]', '"the_end", "arena"]').replace('"arena*"', '"other"'))
    server.ask("worlds reload", "up to date|again|changed|read")
    anna = trial.joins("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    if held(trial.items("Anna", "Inventory")) != Counter({"minecraft:emerald": 3}):
        raise ValueError("the group does not count")
    report("ok ", "another group counts for the next way")
    trial.counts(Counter({"minecraft:emerald": 3, "minecraft:diamond": 5}), "Anna", "and the earlier set is kept")
    # A mistake: nothing changes.
    path.write_text(GROUPS.replace("shares", "share", 1))
    start = len(server.lines)
    server.say("worlds reload")
    report("ok ", server.wait_for("groups.toml.*no `?share", 8, start))
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.counts(Counter({"minecraft:emerald": 3, "minecraft:diamond": 5}), "Anna", "with a mistake the groups of before hold")
    anna.leave()
    server.stop()
    server.start()
    anna = trial.joins("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    if held(trial.items("Anna", "Inventory")) != Counter({"minecraft:emerald": 3}):
        raise ValueError("something has changed without groups")
    report("ok ", "and after a start with it nobody's inventory changes")
    path.write_text(GROUPS)
    server.say("worlds reload")
    time.sleep(0.5)
    trial.goes("Anna", "arena", "4 -60 4")
    trial.is_same(before, "Anna", "with the first groups the first set is back")
    anna.leave()
    # The world is gone while somebody is away.
    trial.do("config command.confirm-mode disable", "is now")
    trial.do("delete arena", "arena is deleted")
    anna = trial.joins("Anna")
    trial.comes("overworld", "Anna", "the world is gone")
    trial.counts(Counter({"minecraft:emerald": 3, "minecraft:diamond": 5}), "Anna", "what they had there is not")
    if held(trial.items("Anna", "Inventory")) != Counter({"minecraft:emerald": 3}):
        raise ValueError("other things than those of the main world")
    report("ok ", "and they carry what belongs where they are")
    trial.quiet()
    server.stop()


def last(worlds, program):
    """The last location in a world or group."""
    trial = begin(worlds, "-groups-last", program, GROUPS.replace('"experience"', '"experience", "last_location"'))
    server = trial.server
    trial.create("arena_two")
    trial.create("other")
    anna = trial.joins("Anna")
    server.ask("op Anna", "Made Anna")
    server.ask("worlds modify arena set respawn-world overworld", "respawn-world")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.share("share-handling.active-optional-shares", "last_location")
    trial.goes("Anna", "arena_two", "20 -60 20")
    trial.goes("Anna", "overworld", "0 -60 0")
    server.ask("worlds tp Anna arena", ".")
    trial.comes("arena_two", "Anna", "a group leads to its last place, whatever its world", "20 -60 20", "..2")
    time.sleep(0.5)
    server.ask("worlds tp Anna arena", ".")
    trial.comes("arena", "Anna", "but not from within", "8 -60 8", "..2")
    time.sleep(0.5)
    server.say("execute in minecraft:overworld run tp Anna 5.0 -60 5.0")
    trial.comes("overworld", "Anna", "home, where they were first", "0 -60 0", "..2")
    time.sleep(0.5)
    server.say("execute in minecraft:arena run tp Anna 30.0 -60 30.0")
    trial.comes("arena", "Anna", "teleports of others as well", "8 -60 8", "..2")
    # Their death is their last place.
    time.sleep(0.5)
    server.say("execute in minecraft:arena run tp Anna 12.0 -60 12.0")
    time.sleep(0.5)
    trial.dies(anna)
    trial.comes("overworld", "Anna", "after dying")
    time.sleep(0.5)
    server.ask("worlds tp Anna arena", ".")
    trial.comes("arena", "Anna", "one comes back to where one has died", "12 -60 12", "..2")
    trial.share("sharables.reset-last-location-on-death", "true")
    time.sleep(0.5)
    trial.dies(anna)
    trial.comes("overworld", "Anna", "after dying once more")
    time.sleep(0.5)
    server.ask("worlds tp Anna arena", ".")
    trial.comes("arena", "Anna", "or not, as it is set", "8 -60 8", "..2")
    time.sleep(0.5)
    server.say("execute in minecraft:arena run tp Anna 25.0 -60 25.0")
    time.sleep(0.5)
    trial.share("sharables.apply-last-location-for-all-teleports", "false")
    server.say("execute in minecraft:overworld run tp Anna 1.0 -60 1.0")
    trial.comes("overworld", "Anna", "only where it is asked for", "1 -60 1", "..2")
    time.sleep(0.5)
    server.ask("worlds tp Anna arena", ".")
    trial.comes("arena", "Anna", "so this leads to the spawn", "8 -60 8", "..2")
    trial.goes("Anna", "overworld", "0 -60 0")
    anna.leave()
    anna = trial.joins("Anna")
    server.ask("worlds tp Anna ll:arena", ".")
    trial.comes("arena", "Anna", "and ll: to the last place, also after joining", "8 -60 8", "..2")
    trial.quiet()
    server.stop()


def beds(worlds, program):
    """Respawn points that belong to a set."""
    trial = begin(worlds, "-groups-beds", program)
    server = trial.server
    anna = trial.joins("Anna")
    server.ask("execute in minecraft:overworld run spawnpoint Anna 30 -60 30", "spawn point")
    time.sleep(0.3)
    trial.goes("Anna", "arena", "4 -60 4")
    trial.point("Anna", None, "a world of its own has a respawn point of its own")
    server.ask("execute in minecraft:arena run spawnpoint Anna 11 -60 11", "spawn point")
    time.sleep(0.3)
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.point("Anna", "30, -60, 30", "and the main world its")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.point("Anna", "11, -60, 11", "there and back")
    trial.dies(anna)
    trial.comes("arena", "Anna", "one comes back at the bed of the world one has died in", "11 -60 11", "..3")
    trial.quiet()
    server.stop()


def crash(worlds, program):
    """The server is killed at any time while somebody goes back and forth and fills a chest."""
    trial = begin(worlds, "-groups-crash", program)
    server, draw = trial.server, random.Random(5)
    trial.joins("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    server.ask("forceload add 0 0 1 1", "force loaded")
    server.ask("setblock 1 -60 1 chest", "Changed the block")
    fill(trial, "Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.give("Anna", "container.4", "diamond 50")
    everything = trial.count("Anna")
    server.ask("save-all flush", "Saved the game")

    def chest():
        return held(server.ask("data get block 1 -60 1 Items", "block data: |Found no elements"))

    for number in range(ROUNDS):
        ends = time.monotonic() + draw.uniform(0.2, 2.5)
        took = draw.randrange(1, 30)
        while time.monotonic() < ends:
            server.say("execute in minecraft:overworld run tp Anna 0.0 -60 0.0")
            slot = draw.randrange(27)
            # From the player into the chest and back, both within one tick.
            server.say(f"item replace block 1 -60 1 container.{slot} from entity Anna container.{took}")
            server.say(f"item replace entity Anna container.{took} with air")
            server.say(f"item replace entity Anna container.{took} from block 1 -60 1 container.{slot}")
            server.say(f"item replace block 1 -60 1 container.{slot} with air")
            server.say("execute in minecraft:arena run tp Anna 4.0 -60 4.0")
            if draw.random() < 0.3:
                server.say("save-all")
        server.kill()
        server.start()
        server.settled()
        trial.joins("Anna")
        now = trial.count("Anna") + chest()
        if now != everything:
            raise ValueError(f"after {number + 1} times: more {now - everything}, less {everything - now}")
        report("ok ", f"killed {number + 1} times, everything is there once")
    trial.quiet()
    server.stop()


def rules(worlds, program):
    """Shares a group leaves alone, the permission to keep everything, and what the console is told."""
    named = GROUPS.replace('"arena*"', '"arena"')
    trial = begin(worlds, "-groups-rules", program, named + 'disabled-shares = ["ender_chest"]\n')
    server = trial.server
    path = server.folder / "plugins/soulworlds/groups.toml"
    anna = trial.joins("Anna")
    fill(trial, "Anna")
    all = trial.count("Anna")
    before = trial.carries("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    if trial.items("Anna", "EnderItems") != before["EnderItems"] or "id: " in trial.items("Anna", "Inventory"):
        raise ValueError("the ender chest has to come along, and nothing else")
    trial.counts(all, "Anna", "a disabled share comes along")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.is_same(before, "Anna", "and back")

    server.ask("op Anna", "Made Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    if "id: " in trial.items("Anna", "Inventory"):
        raise ValueError("operators keep everything without being asked for")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.share("share-handling.enable-bypass-permissions", "true")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.is_same(before, "Anna", "whoever may keeps everything")
    server.ask("deop Anna", "Made Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.is_same(before, "Anna", "and is as before afterwards")

    start = len(server.lines)
    path.write_text(named + '\n[groups.more]\nworlds = ["arena"]\nshares = ["inventory", "health"]\n')
    server.say("worlds reload")
    report("ok ", server.wait_for("In arena the groups arenas and more share the same: inventory", 8, start))
    path.write_text(named)
    server.say("worlds reload")
    # Its place in the group goes with a world and comes back with it.
    trial.do("config command.confirm-mode disable", "is now")
    for order, answer, is_in in (("delete arena", "arena is deleted", False), ("restore #1", "arena is back", True)):
        trial.do(order, answer)
        time.sleep(1.5)
        if ('"arena"' in path.read_text()) != is_in:
            raise ValueError(f"after {order}: {path.read_text()}")
        report("ok ", f"the group after: {order}")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.is_empty("Anna", "and it counts again")
    trial.goes("Anna", "overworld", "0 -60 0")

    trial.do("config parts.inventories false", "is now")
    anna.leave()
    server.stop()
    server.start()
    anna = trial.joins("Anna")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.is_same(before, "Anna", "without the part nothing changes")
    trial.do("config parts.inventories true", "is now")
    anna.leave()
    server.stop()
    server.start()
    anna = trial.joins("Anna")
    trial.is_empty("Anna", "with it again everybody has what belongs where they are")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.is_same(before, "Anna", "and at home what was there")
    anna.leave()
    server.stop()
    path.unlink()
    for is_first in (True, False):
        server.start()
        time.sleep(1.5)
        if any("has its own inventory" in line for line in server.lines) != is_first:
            raise ValueError("the first start says so, and no other")
        report("ok ", "told at the first start" if is_first else "and only then")
        server.stop()
    trial.quiet()


TRIALS = {
    "groups-sets": sets,
    "groups-hands": hands,
    "groups-death": death,
    "groups-modes": modes,
    "groups-join": join,
    "groups-last": last,
    "groups-beds": beds,
    "groups-crash": crash,
    "groups-rules": rules,
}
