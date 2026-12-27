"""Commands for inventories: menus of players who play, are away or come and go, gifts, changes of many
players and groups, and that every item is there once, wherever the server is killed."""

import json
import random
import re
import subprocess
import time
from collections import Counter

import trial_groups
from project import ID
from server import report
from trial_travel import Player
from trial_groups import ROUNDS, fill, held

COPY = "bulkedit playerprofile clone-world-group"
# Where the slots of whoever looks begin in a menu, and how many slots it has itself.
OWN = 45


class Inventories(trial_groups.Groups):
    def inv(self, line, answer):
        return self.server.ask(f"worlds inventories {line}", answer)

    def everything(self, here):
        """What all players have together, those in the game by name. What is on its way counts once."""
        start = len(self.server.lines)
        self.server.ask("worldstrial away", "that is everybody who is away")
        lines = [line for line in self.server.lines[start:] if " is away with " in line]
        all, owed, got = Counter(), {}, set()
        for name in here:
            all += self.count(name)
            lines.append(self.server.ask(f"worldstrial record {name}", f"record of {name}: "))
        for line in lines:
            if away := re.search(r" is away with (\{.*?\}) owes", line):
                all += Counter(json.loads(away[1]))
            way = re.search(r"owes (\{.*\}) got (\[.*?\])", line)
            owed |= json.loads(way[1])
            got |= {str(number) for number in json.loads(way[2])}
        for number, items in owed.items():
            if number not in got:
                all += Counter(items)
        return all, len(owed)

    def settles(self, here, before, what, seconds=30):
        """Until nothing is on its way any more; then everything is there once."""
        end = time.monotonic() + seconds
        while True:
            now, owed = self.everything(here)
            if not owed:
                break
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: {owed} are still on their way")
            # Else it takes up to 30 s until what somebody owes is on the disk.
            self.server.ask("save-all", "Saved the game")
            time.sleep(0.5)
        if now != before:
            raise ValueError(f"not so: {what}: more {now - before}, less {before - now}")
        report("ok ", what)

    def is_worn(self, name, group):
        """Whoever is in one of its worlds wears its set, so the trial is about both kinds of sets."""
        number = 0xCBF29CE484222325
        for byte in group.encode():
            number = (number ^ byte) * 0x100000001B3 % 2**64
        self.record(name, f"wears .*group-{number:016x}:inventory", f"{name} wears the set of {group}")

    def has(self, name, item, number, what):
        end = time.monotonic() + 8
        while (there := held(self.items(name, "Inventory"))[f"minecraft:{item}"]) != number:
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: {there} {item}")
            time.sleep(0.1)
        report("ok ", what)


def tell(player, *lines):
    player.process.stdin.write("".join(line + "\n" for line in lines))
    player.process.stdin.flush()


def opens(player, line):
    start = len(player.heard)
    tell(player, f"/worlds inventories {line}")
    player.reads("", start, "screen")
    time.sleep(0.2)


def begin(worlds, name, program):
    trial = Inventories(worlds, name, program, {"groups.toml": trial_groups.GROUPS})
    trial.create("arena")
    trial.create("mine")
    trial.server.say("defaultgamemode survival")
    for world in ("overworld", "arena", "mine"):
        trial.calm(world)
    trial.do("config command.confirm-mode disable", "is now")
    return trial


def menu(worlds, program):
    """Looking, taking out and putting in, for a player who plays, one who is elsewhere and one who is away."""
    trial = begin(worlds, "-carried-menu", program)
    server = trial.server
    anna, ben, cleo = (trial.joins(name) for name in ("Anna", "Ben", "Cleo"))
    for name in ("Anna", "Ben", "Cleo"):
        trial.goes(name, "overworld", "0 -60 0")
    server.ask("op Anna", "Made Anna")
    server.ask("op Cleo", "Made Cleo")
    fill(trial, "Ben")
    trial.give("Ben", "player.cursor", "diamond 7")
    here = ["Anna", "Ben", "Cleo"]
    all, _ = trial.everything(here)

    opens(anna, "view Ben overworld")
    tell(anna, "take 1", "pick 2", "take 40")
    time.sleep(0.5)
    if held(trial.items("Anna", "Inventory")):
        raise ValueError("looking took something")
    trial.settles(here, all, "whoever only looks takes nothing")
    opens(anna, "modify Ben overworld")
    # The menu begins with the second row of the inventory: slot 1 of it is slot 10 of Ben.
    tell(anna, "take 1")
    trial.has("Anna", "stone", 11, "out of the inventory of somebody who plays")
    # What was on the pointer lies in the inventory now, where it is counted.
    all += Counter({"minecraft:diamond": 7})
    trial.settles(here, all, "and everything is there once")
    tell(anna, "pick 5")
    time.sleep(0.5)
    tell(anna, "pick 40")
    time.sleep(0.5)
    trial.settles(here, all, "the head, the off hand and a pointer that is full")
    # The stone goes back: the first own slot below the menu that holds something.
    for slot in range(OWN, OWN + 36):
        tell(anna, f"take {slot}")
        time.sleep(0.06)
    time.sleep(0.5)
    trial.settles(here, all, "and back in")
    tell(anna, "close")

    # Two at a time, at the same slot.
    for number in range(6):
        opens(anna, "modify Ben overworld")
        opens(cleo, "modify Ben overworld")
        tell(anna, f"take {number}")
        tell(cleo, f"take {number}")
        time.sleep(0.4)
        trial.settles(here, all, f"two click the same slot, {number + 1}")
    if not any("changed this in the meantime" in line for line in anna.heard + cleo.heard):
        report("    ", "nobody was too late")

    trial.goes("Ben", "arena", "4 -60 4")
    trial.give("Ben", "container.0", "emerald 9")
    all, _ = trial.everything(here)
    opens(anna, "modify Ben overworld")
    tell(anna, "take 8")
    time.sleep(0.5)
    trial.settles(here, all, "a set its owner does not wear")
    trial.has("Ben", "emerald", 9, "and what they wear stays")
    ben.leave()
    here.remove("Ben")
    time.sleep(0.5)
    all, _ = trial.everything(here)
    opens(anna, "modify Ben arena")
    # The belt is the last row: slot 27 of the menu is slot 0.
    tell(anna, "take 27")
    trial.has("Anna", "emerald", 9, "from somebody who is away")
    trial.settles(here, all, "and it is there once")
    opens(anna, "modify Ben overworld --ender-chest")
    tell(anna, "take 0")
    time.sleep(0.5)
    for slot in range(27, 63):
        tell(anna, f"take {slot}")
        time.sleep(0.06)
    time.sleep(0.5)
    trial.settles(here, all, "the ender chest of somebody who is away, out and in")
    for line, answer in (
        ("view Nobodyknown arena", "Nobodyknown"),
        ("view Ben arena creative", "Game modes have no"),
    ):
        report("ok ", anna.types(f"/worlds inventories {line}", answer))
    ben = trial.joins("Ben")
    trial.settles(here + ["Ben"], all, "and when they are back")
    trial.quiet()
    server.stop()


def play(worlds, program):
    """Two edit at random while the owner goes, joins, leaves and plays, and the server is killed."""
    trial = begin(worlds, "-carried-play", program)
    server, draw = trial.server, random.Random(7)
    players = {name: trial.joins(name) for name in ("Anna", "Ben", "Cleo")}
    server.ask("op Anna", "Made Anna")
    server.ask("op Cleo", "Made Cleo")
    for name in players:
        trial.goes(name, "overworld", "0 -60 0")
    fill(trial, "Ben")
    for name, item in (("Anna", "oak_planks 60"), ("Cleo", "bread 44")):
        for slot in range(0, 9, 2):
            trial.give(name, f"container.{slot}", item)
    trial.goes("Ben", "arena", "4 -60 4")
    trial.give("Ben", "container.4", "diamond 50")
    all, _ = trial.everything(list(players))
    server.ask("save-all flush", "Saved the game")
    for number in range(ROUNDS):
        ends = time.monotonic() + draw.uniform(1.5, 4)
        for editor in ("Anna", "Cleo"):
            tell(players[editor], f"/worlds inventories modify Ben {draw.choice(['overworld', 'arena'])}")
        time.sleep(0.4)
        while time.monotonic() < ends:
            editor = players[draw.choice(["Anna", "Cleo"])]
            slot = draw.randrange(OWN + 36)
            tell(editor, f"{draw.choice(['take', 'pick'])} {slot}")
            chance = draw.random()
            if chance < 0.15:
                world = draw.choice(["overworld", "arena"])
                server.say(f"execute in minecraft:{world} run tp Ben 4.0 -60 4.0")
            elif chance < 0.2 and "Ben" in players:
                players.pop("Ben").leave()
            elif chance < 0.3 and "Ben" not in players:
                players["Ben"] = Player(program, server, "Ben")
            elif chance < 0.4:
                line = f"/worlds inventories modify Ben {draw.choice(['overworld', 'arena'])}"
                tell(editor, line)
            elif chance < 0.45:
                server.say("save-all")
            time.sleep(draw.uniform(0.01, 0.12))
        if number % 2 == 0:
            for player in players.values():
                tell(player, "close")
            time.sleep(0.5)
            trial.settles(list(players), all, f"round {number + 1}, everything is there once")
        else:
            server.kill()
            server.start()
            server.settled()
            gone = "Ben" not in players
            players = {name: trial.joins(name) for name in ("Anna", "Cleo") + (() if gone else ("Ben",))}
            trial.settles(list(players), all, f"round {number + 1}, killed, everything is there once")
    trial.quiet()
    server.stop()


def many(worlds, program):
    """Many players are emptied and get everything back; the server is killed in the middle of both."""
    trial = begin(worlds, "-carried-many", program)
    server, draw = trial.server, random.Random(3)
    names = [f"P{number}" for number in range(24)]

    def all_come():
        start = len(server.lines)
        crowd = subprocess.Popen(
            [program, str(server.port), "P", "127.0.0.1", str(len(names))],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )
        server.wait_for(rf"{names[-1]}\[.*logged in", 20, start)
        time.sleep(1)
        return crowd

    def all_go(crowd):
        crowd.stdin.close()
        crowd.wait(10)
        time.sleep(1)

    crowd = all_come()
    for number, name in enumerate(names):
        server.say(f"execute in minecraft:overworld run tp {name} 0.0 -60 0.0")
        for slot in range(0, 36, 3):
            server.say(f"item replace entity {name} container.{slot} with stone {slot + number + 1}")
        server.say(f"item replace entity {name} container.1 with {trial_groups.SWORD % (number, 1)}")
    time.sleep(1)
    for number, name in enumerate(names):
        # From one to another only once they have answered that they are there.
        server.ask(f"execute in minecraft:arena run tp {name} 4.0 -60 4.0", "Teleported")
        server.say(f"item replace entity {name} container.0 with diamond {number + 1}")
    time.sleep(1)
    trial.is_worn("P5", "arenas")
    all_go(crowd)
    here = []
    anna = trial.joins("Anna")
    here.append("Anna")
    trial.goes("Anna", "overworld", "0 -60 0")
    fill(trial, "Anna")
    server.ask("save-all flush", "Saved the game")
    all, _ = trial.everything(here)
    trial_quantity = sum(all.values())
    report("ok ", f"{len(names)} players are away with {trial_quantity} items together with Anna")
    own = trial.count("Anna")
    who = ",".join(names + ["Anna"])
    done = r"\d+ players are done"

    def now():
        return trial.everything(here)[0]

    def killed(times):
        for _ in range(times):
            # The second one meets the start that goes on with it.
            time.sleep(draw.uniform(0, 0.12))
            server.kill()
            server.start()
        server.settled()
        return trial.joins("Anna")

    trial.inv(f"bulkedit playerprofile clear {who} @all", done)
    if left := now():
        raise ValueError(f"not empty: {left}")
    report("ok ", "all of them are empty")
    trial.inv("bulkedit undo", done)
    trial.settles(here, all, "and have everything back")
    for number in range(ROUNDS):
        server.say(f"worlds inventories bulkedit playerprofile clear {who} @all")
        server.wait_for("It is being done", 8, len(server.lines) - 1)
        anna = killed(1 + number % 2)
        # What was under way goes on by itself.
        end = time.monotonic() + 15
        while now() and time.monotonic() < end:
            time.sleep(0.2)
        if left := now():
            raise ValueError(f"not done after being killed: {left}")
        report("ok ", f"killed in the middle, {number + 1}, and it is done all the same")
        server.say("worlds inventories bulkedit undo")
        server.wait_for("being taken back", 8, len(server.lines) - 1)
        anna = killed(1 + number % 2)
        end = time.monotonic() + 15
        while now() != all and time.monotonic() < end:
            time.sleep(0.2)
        trial.settles(here, all, "killed while it is taken back, and everything is there once")

    # What was cut off goes on after each start, and gives whoever it reaches all that is noted by then.
    end = time.monotonic() + 60
    noted = server.folder / "plugins" / ID / "inventories" / "changes.toml"
    while noted.read_text().count("[[changes]]") > noted.read_text().count("\ndone = true\n"):
        if time.monotonic() > end:
            raise ValueError("changes that were cut off are never done")
        server.ask("save-all", "Saved the game")
        time.sleep(0.5)

    # Everybody: those who are away have it as soon as they come.
    trial.inv("bulkedit playerprofile clear @all world=arena;group=default,arenas", "players in the game are done")
    trial.is_empty("Anna", "everybody, at once for those who are here")
    if now() != all - own:
        raise ValueError("those who are away are changed already")
    ben = trial.joins("P3")
    trial.counts(Counter(), "P3", "and for others when they come")
    anna.leave()
    ben.leave()
    server.stop()
    server.start()
    trial.inv("bulkedit undo", "players in the game are done")
    # What was cut off above can have emptied some who are away. They have it back when they come.
    all_go(all_come())
    trial.joins("Anna")
    trial.joins("P3")
    here[:] = ["Anna", "P3"]
    trial.settles(here, all, "taken back after a restart, everybody has everything once")

    # From one to others.
    trial.inv("bulkedit playerprofile clone-player P5 Anna,P3,P7 group=arenas", done)
    trial.goes("Anna", "arena", "4 -60 4")
    trial.has("Anna", "diamond", 6, "somebody has what another one has")
    trial.inv("bulkedit undo", done)
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.settles(here, all, "and not any more")
    trial.quiet()
    server.stop()


def regroup(worlds, program):
    """Groups that are made, changed and deleted while people play and are away."""
    trial = begin(worlds, "-carried-regroup", program)
    server = trial.server
    trial.joins("Anna")
    ben = trial.joins("Ben")
    for name in ("Anna", "Ben"):
        trial.goes(name, "overworld", "0 -60 0")
        fill(trial, name)
        trial.goes(name, "mine", "4 -60 4")
        trial.give(name, "container.0", "coal 9")
    ben.leave()
    before = trial.count("Anna")
    report("ok ", trial.inv("create-group digs mine all", "digs: the worlds mine share all"))
    time.sleep(0.5)
    trial.is_empty("Anna", "a new group is empty, also for whoever is in its world")
    trial.counts(before, "Anna", "and nothing is lost")
    report("ok ", trial.inv(f"{COPY} @all world=mine group=digs", "in the game are done"))
    trial.has("Anna", "coal", 9, "until what one of its worlds has is taken over")
    trial.inv("add-worlds digs arena", "would both share this in arena")
    trial.inv("remove-worlds arenas arena*", "arenas: the worlds nothing share")
    trial.inv("add-worlds digs arena", "digs: the worlds mine, arena share all")
    trial.goes("Anna", "arena", "4 -60 4")
    trial.has("Anna", "coal", 9, "a world that is added shares it")
    trial.give("Anna", "container.0", "coal 20")
    trial.inv("remove-worlds digs arena", "digs: the worlds mine share all")
    time.sleep(0.5)
    trial.has("Anna", "coal", 20, "a world that leaves begins with a copy")
    trial.give("Anna", "container.0", "coal 1")
    trial.goes("Anna", "mine", "4 -60 4")
    trial.has("Anna", "coal", 20, "and is on its own from then on")
    trial.inv("delete-group digs", "The group digs is gone")
    server.stop()
    server.start()
    trial.joins("Anna")
    trial.has("Anna", "coal", 20, "without the group, after a restart")
    trial.joins("Ben")
    trial.has("Ben", "coal", 9, "and so has somebody who was away through all of it")
    trial.goes("Ben", "arena", "4 -60 4")
    trial.has("Ben", "coal", 9, "in each world that was in the group")

    trial.inv("give Ben mine diamond 70", "70 × diamond are in the inventory Ben has in mine")
    trial.inv('give Anna overworld {id:"minecraft:emerald"} 5', "There was no room for 5")
    trial.inv("give Ben mine nonsense", "There is no item")
    trial.goes("Ben", "mine", "4 -60 4")
    trial.has("Ben", "diamond", 70, "what was given to a set that was not worn")
    trial.inv("info mine", "for itself")
    trial.inv("check-group-conflicts", "No two groups")
    trial.quiet()
    server.stop()


TRIALS = {
    "carried-menu": menu,
    "carried-play": play,
    "carried-many": many,
    "carried-regroup": regroup,
}
