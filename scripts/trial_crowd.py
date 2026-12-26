"""Many players at once, and what single ones seldom do: respawn anchors, items with data of other
plugins, and riding into a world that rests."""

import re
import subprocess
import threading
import time

import trial_groups
import trial_inventories
import trial_portals
import trial_rest
from server import report
from trial_inventories import Inventories, tell
from trial_players import Players

MANY = 100
AT_ONCE = 10


class Crowd(Inventories, trial_rest.Rest):
    """Players who come together, some of them in each program."""

    def __init__(self, worlds, name, program):
        Inventories.__init__(self, worlds, name, program, {"groups.toml": trial_groups.GROUPS})
        self.programs = []

    def all_join(self, count):
        """Everybody at the same time. The seconds until the last one is in the game."""
        self.names = [f"P{part}x{one}" for part in range(count // AT_ONCE) for one in range(AT_ONCE)]
        start, began = len(self.server.lines), time.monotonic()
        self.programs = [
            subprocess.Popen(
                [self.program, str(self.server.port), f"P{part}x", "127.0.0.1", str(AT_ONCE)],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
            )
            for part in range(count // AT_ONCE)
        ]
        for program in self.programs:
            next(line for line in program.stdout if "ready" in line)
            threading.Thread(target=program.stdout.read, daemon=True).start()
        for name in self.names:
            self.server.wait_for(rf"\b{name}\[.*logged in", 30, start)
        return time.monotonic() - began

    def all_leave(self):
        for program in self.programs:
            program.stdin.close()
            program.wait(20)
        self.programs = []

    def longest(self):
        line = self.server.ask("worldstrial ticks", "longest tick")
        return float(re.search(r"longest tick ([\d.]+) ms", line)[1])

    def all_in(self, world, what, seconds=30):
        end = time.monotonic() + seconds
        while (there := self.inside_of(world)) != len(self.names):
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: {there} of {len(self.names)} are in {world}")
            time.sleep(0.1)
        report("ok ", f"{what}: {there} are in {world}")

    def inside_of(self, world):
        line = f"execute in minecraft:{world} if entity @a[distance=0..]"
        answer = self.server.ask(line, r"Test (passed|failed)")
        return int((re.search(r"[Cc]ount: (\d+)", answer) or [0, 0])[1])

    def all_go(self, world):
        """All of them with one command, so in one tick."""
        self.server.ask(f"execute in minecraft:{world} run tp @a 4.0 -60 4.0", "Teleported")

    def fill_all(self):
        """Something else for each: a set here and one in the arena."""
        self.all_go("overworld")
        self.all_in("overworld", "at home")
        time.sleep(1)
        for number, name in enumerate(self.names):
            for slot in range(0, 36, 4):
                self.server.say(f"item replace entity {name} container.{slot} with stone {(slot + number) % 64 + 1}")
            self.server.say(f"item replace entity {name} container.1 with {trial_groups.SWORD % (number, 1)}")
        self.all_go("arena")
        self.all_in("arena", "and in the arena")
        time.sleep(1)
        for number, name in enumerate(self.names):
            self.server.say(f"item replace entity {name} container.0 with diamond {number % 64 + 1}")
        time.sleep(1)
        self.server.ask("save-all flush", "Saved the game", 30)
        return self.everything(self.names)[0]


def begin(worlds, name, program):
    trial = Crowd(worlds, name, program)
    trial.create("arena")
    trial.server.say("defaultgamemode survival")
    for world in ("overworld", "arena"):
        trial.calm(world)
    trial.do("config command.confirm-mode disable", "is now")
    return trial


def logins(worlds, program):
    """Everybody joins at the same moment, into a world that rests, and right after the start."""
    trial = begin(worlds, "-crowd-logins", program)
    server = trial.server
    trial.all_join(MANY)
    all = trial.fill_all()
    trial.goes_after(1, "arena")
    trial.all_leave()
    time.sleep(2)
    trial.rests("arena", "the arena goes")
    trial.longest()
    took = trial.all_join(MANY)
    trial.all_in("arena", "all join at once where they were, and it opens")
    report("ok ", f"after {took:.1f} s, longest tick {trial.longest()} ms")
    trial.settles(trial.names, all, "with everything once")
    trial.all_leave()
    server.stop()
    server.start()
    took = trial.all_join(MANY)
    trial.all_in("arena", "the same right after the start")
    trial.settles(trial.names, all, "with everything once")
    # Somebody is in the wrong set: the world has gone meanwhile.
    trial.all_leave()
    time.sleep(2)
    trial.do("delete arena", "arena is deleted")
    trial.all_join(MANY)
    trial.all_in("overworld", "all join at once, and their world is gone")
    trial.settles(trial.names, all, "with everything once")
    trial.quiet()
    server.stop()


def tick(worlds, program):
    """A hundred go to another group in one tick, there and back, and the server is killed on the way."""
    trial = begin(worlds, "-crowd-tick", program)
    server = trial.server
    trial.all_join(MANY)
    all = trial.fill_all()
    time.sleep(2)
    server.ask("worldstrial took", "changes took")
    for number in range(6):
        trial.longest()
        for world in ("overworld", "arena"):
            trial.all_go(world)
            trial.all_in(world, f"{number + 1} times")
            time.sleep(0.5)
        report("ok ", f"longest tick {trial.longest()} ms")
    report("ok ", server.ask("worldstrial took", "changes took"))
    trial.settles(trial.names, all, "and everything is there once")
    for wait in (0, 0.02, 0.05, 0.15):
        server.say("save-all")
        trial.all_go("overworld")
        time.sleep(wait)
        server.kill()
        server.start()
        server.settled()
        trial.all_join(MANY)
        time.sleep(1)
        trial.settles(trial.names, all, f"killed {wait} s after, and everything is there once")
        trial.all_go("arena")
        trial.all_in("arena", "again")
    trial.quiet()
    server.stop()


def bulk(worlds, program):
    """Everybody is emptied and gets everything back while all of them go back and forth."""
    trial = begin(worlds, "-crowd-bulk", program)
    server = trial.server
    trial.all_join(MANY)
    all = trial.fill_all()
    order = "bulkedit playerprofile clear @all world=arena;group=default,arenas"
    over = threading.Event()

    def wander():
        world = "overworld"
        while not over.wait(0.03):
            for name in trial.names[:: 7 if world == "arena" else 5]:
                server.say(f"execute in minecraft:{world} run tp {name} 4.0 -60 4.0")
            world = "arena" if world == "overworld" else "overworld"

    done = "in the game are done"
    for number in range(3):
        walk = threading.Thread(target=wander, daemon=True)
        walk.start()
        time.sleep(0.5)
        trial.longest()
        began = time.monotonic()
        server.ask(f"worlds inventories {order}", done, 60)
        took = time.monotonic() - began
        cleared = trial.longest()
        over.set()
        walk.join()
        over.clear()
        time.sleep(0.5)
        if left := trial.everything(trial.names)[0]:
            raise ValueError(f"not empty: {left}")
        report("ok ", f"{number + 1}: {MANY} are empty after {took:.2f} s, longest tick {cleared} ms")
        walk = threading.Thread(target=wander, daemon=True)
        walk.start()
        time.sleep(0.2)
        trial.longest()
        began = time.monotonic()
        server.ask("worlds inventories bulkedit undo", done, 60)
        took = time.monotonic() - began
        over.set()
        walk.join()
        over.clear()
        time.sleep(0.5)
        report("ok ", f"and have it back after {took:.2f} s, longest tick {trial.longest()} ms")
        trial.settles(trial.names, all, "everything once")
    server.ask("save-all flush", "Saved the game", 30)
    for wait in (0, 0.05, 0.2, 0.5):
        server.say(f"worlds inventories {order}")
        time.sleep(wait)
        server.kill()
        server.start()
        server.settled()
        trial.all_join(MANY)
        time.sleep(1)
        now = trial.everything(trial.names)[0]
        if now and now != all:
            raise ValueError(f"killed after {wait} s: neither empty nor as before: less {all - now}, more {now - all}")
        report("ok ", f"killed {wait} s after: {'as before' if now else 'empty'}")
        if not now:
            server.ask("worlds inventories bulkedit undo", done, 60)
            trial.settles(trial.names, all, "and back")
        server.ask("save-all flush", "Saved the game", 30)
    trial.quiet()
    server.stop()


DEEP = '{"other:mark":"sold","other:number":42L,"other:list":[1,2,3],"other:raw":[B;1b,-2b,3b]}'
FOREIGN = (
    f"diamond_sword[custom_data={{PublicBukkitValues:{DEEP}}}]",
    f"paper[custom_data={{shop:{{owner:[I;1,2,3,4],price:9.5d,note:'a \"b\" c'}}}},item_model=\"other:ticket\"]",
    f"shulker_box[container=[{{slot:3,item:{{id:\"stone\",count:5,components:{{custom_data:{{shop:1b}}}}}}}}]]",
    "bundle[bundle_contents=[{id:\"paper\",count:2,components:{custom_data:{shop:2b}}}]]",
    "stick[custom_data={big:\"" + "x" * 1500 + "\"}]",
    "blaze_rod[max_stack_size=16,custom_name={text:\"Wand\",color:\"#e6b04a\",font:\"other:icons\"}] 7",
)


def foreign(worlds, program):
    """Items with data of other plugins stay as they are, whatever carries them."""
    trial = trial_inventories.begin(worlds, "-crowd-foreign", program)
    server = trial.server
    anna = trial.joins("Anna")
    ben = trial.joins("Ben")
    server.ask("op Anna", "Made Anna")
    for name in ("Anna", "Ben"):
        trial.goes(name, "overworld", "0 -60 0")
    for slot, item in enumerate(FOREIGN):
        trial.give("Ben", f"container.{slot}", item)
        trial.give("Ben", f"enderchest.{slot}", item)
    trial.give("Ben", "armor.head", FOREIGN[0])
    before = trial.carries("Ben")
    if len(re.findall("PublicBukkitValues", str(before))) != 3 or "xxxx" not in str(before):
        raise ValueError(f"the items are not there: {before}")
    trial.goes("Ben", "arena", "4 -60 4")
    trial.is_empty("Ben", "away")
    trial.goes("Ben", "overworld", "0 -60 0")
    trial.is_same(before, "Ben", "there and back")
    trial.goes("Ben", "arena", "4 -60 4")
    ben.leave()
    server.stop()
    server.start()
    ben = trial.joins("Ben")
    trial.goes("Ben", "overworld", "0 -60 0")
    trial.is_same(before, "Ben", "after a restart")
    ben.leave()
    time.sleep(0.5)
    # Emptied and given back while away.
    trial.inv("bulkedit playerprofile clear Ben group=default", r"\d+ players? (is|are) done|done")
    trial.inv("bulkedit undo", "done")
    ben = trial.joins("Ben")
    trial.is_same(before, "Ben", "taken and given back while away")
    # Through the menu into somebody else's inventory and back.
    ben.leave()
    anna = trial.joins("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial_inventories.opens(anna, "modify Ben overworld")
    for slot in range(27, 27 + len(FOREIGN)):
        tell(anna, f"take {slot}")
        time.sleep(0.4)
    carries_all(trial, "Anna", before)
    report("ok ", "out of the menu of somebody who is away")
    for slot in range(trial_inventories.OWN, trial_inventories.OWN + 36):
        tell(anna, f"take {slot}")
        time.sleep(0.1)
    tell(anna, "close")
    time.sleep(0.5)
    ben = trial.joins("Ben")
    carries_all(trial, "Ben", before)
    report("ok ", "and in again")
    ben.leave()
    trial.quiet()
    server.stop()


def carries_all(trial, name, before):
    """They come a moment after a click, and after somebody has joined."""
    end = time.monotonic() + 8
    while apart(now := trial.items(name, "Inventory")) != apart(before["Inventory"]):
        if time.monotonic() > end:
            raise ValueError(f"{name} has others: {now}")
        time.sleep(0.2)


def apart(text):
    """The items in a text of the game, each with all its data and without its slot."""
    found, depth, begun = [], 0, 0
    for at, sign in enumerate(text):
        if sign == "{":
            begun = at if depth == 0 else begun
            depth += 1
        elif sign == "}":
            depth -= 1
            if depth == 0:
                found.append(re.sub(r"Slot: \d+b, ", "", text[begun : at + 1]))
    return sorted(found)


def anchor(worlds, program):
    """A respawn anchor in a Nether of one's own, in a world that goes and comes back."""
    trial = Players(worlds, "-crowd-anchor", program)
    server, do = trial.server, trial.do
    server.ask("worlds config command.confirm-mode disable", "is now")

    def make():
        do("create deep nether --generator flat -f 8,4,8", "deep is ready")
        server.say("execute in minecraft:deep run gamerule spawn_mobs false")

    make()
    server.say("defaultgamemode survival")
    server.say("execute in minecraft:deep run forceload add 0 0")
    anna = trial.joins("Anna")
    first = trial.identity("deep")

    def charges(number, what):
        line = f"execute in minecraft:deep if block 8 4 10 respawn_anchor[charges={number}]"
        trial.ask(line, "Test passed")
        report("ok ", what)

    server.ask("execute in minecraft:deep run setblock 8 4 10 respawn_anchor[charges=3]", "Changed")
    trial.goes("Anna", "deep", "8.5 4 8.5")
    server.say("clear Anna")
    tell(anna, "look 0 45", "click main 0 0 2")
    trial.record("Anna", rf"bed deep={first} ", "an anchor is noted with its world")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.dies(anna)
    trial.comes("deep", "Anna", "one comes back at it from another world", "8 4 10", "..3")
    charges(2, "which takes one charge")
    trial.dies(anna)
    trial.comes("deep", "Anna", "and from its own", "8 4 10", "..3")
    charges(1, "again one")

    # Made anew under the same name, and back.
    trial.goes("Anna", "overworld", "0 -60 0")
    server.say("execute in minecraft:deep run forceload remove all")
    do("delete deep", "deep is deleted")
    make()
    trial.record("Anna", rf"bed none beds \[\"deep={first}\"\]", "set aside in a new world of the name")
    trial.dies(anna)
    trial.comes("overworld", "Anna", "at the spawn without it")
    do("restore deep exchange", "deep is back")
    trial.record("Anna", rf"bed deep={first} beds \[\]", "back with its world")
    trial.dies(anna)
    trial.comes("deep", "Anna", "and it works again", "8 4 10", "..3")
    server.say("execute in minecraft:deep run forceload add 0 0")
    charges(0, "until it is empty")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.dies(anna)
    trial.comes("overworld", "Anna", "empty it brings nobody back")
    anna.leave()
    server.stop()


def riders(worlds, program):
    """On an animal and in a boat into a world that rests, by command and through a portal."""
    trial, anna, ben = trial_portals.begin(worlds, "-crowd-riders", program, "Anna", "Ben")
    server, do = trial.server, trial.do
    server.ask("execute in minecraft:there run forceload remove all", "force loaded|Unmarked|no longer")
    trial.__class__, trial.program = trial_rest.Boxes, program
    server.ask("worlds config teleport.passenger-mode retain_vehicle", "is now")
    trial.goes_after(1, "there")

    def one(kind, name):
        """There is one of it in all worlds."""
        found = []
        for world in ("arena", "there", "overworld"):
            if trial.is_so(trial.at(world, name, kind=kind)):
                found.append(world)
        if found != ["there"]:
            raise ValueError(f"{name} is in {found}")
        report("ok ", f"{name} is there once")

    trial.rests("there", "the world goes")
    trial.inside('summon pig 8 -60 2 {CustomName:"mount",NoAI:1b}', "Summoned")
    trial.outside(ben)
    server.ask("ride Ben mount @e[type=pig,name=mount,limit=1]", "started riding")
    server.do("tp Ben there", "Ben is in there now", 15)
    trial.comes("there", "Ben", "a rider opens it")
    one("pig", "mount")
    trial.rides("Ben", "mount")
    trial.stays_open("there", "it stays for them")
    server.say("ride Ben dismount")
    server.say("execute in minecraft:there run kill @e[type=pig]")
    trial.outside(ben)
    trial.rests("there", "and goes again")

    trial.sets("portal-usage.enforce-portal-access false")
    trial.sets("portal-usage.teleport-vehicles true")
    trial.inside('summon oak_boat 15.5 -60 5.5 {CustomName:"boat"}', "Summoned")
    for name in ("Anna", "Ben"):
        trial.inside(f"tp {name} 15.5 -60 4.5")
    time.sleep(1.2)
    for name in ("Anna", "Ben"):
        server.ask(f"execute in minecraft:arena run ride {name} mount @e[type=oak_boat,limit=1]", "started riding")
    trial.does(anna, "drive 15.5 -60 6.9")
    time.sleep(0.2)
    trial.does(anna, "drive 15.5 -60 8.1")
    for name in ("Anna", "Ben"):
        trial.comes("there", name, f"{name} goes through a portal with the boat, and the world opens")
        trial.rides(name, "boat")
    one("oak_boat", "boat")
    for player in (anna, ben):
        player.leave()
    server.stop()


TRIALS = {
    "crowd-logins": logins,
    "crowd-tick": tick,
    "crowd-bulk": bulk,
    "crowd-foreign": foreign,
    "crowd-anchor": anchor,
    "crowd-riders": riders,
}
