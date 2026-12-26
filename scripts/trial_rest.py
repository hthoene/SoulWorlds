"""Worlds that come and go by themselves: when nobody is in one, for whoever wants to go there, and
under `world.most-loaded`. `/worldstrial skip` lets the minutes pass, but for one trial."""

import random
import re
import signal
import subprocess
import threading
import time

import trial_links
import trial_portals
from server import report
from trial_links import END, NETHER, SECONDS
from trial_players import FLOOR, Players

LOADED = {"config.toml": "world.most-loaded = %s\ncommand.confirm-mode = 'disable_console'\n"}


class Rest(Players):
    def __init__(self, worlds, name, program, most=0):
        self.server, self.program = worlds(trial=name, files={"config.toml": LOADED["config.toml"] % most}), program

    def is_so(self, condition):
        # The game knows no world that is not loaded.
        answer = self.server.ask(f"execute {condition}", r"Test (passed|failed)|Unknown dimension")
        return "Test passed" in answer

    def state(self, world):
        return self.server.worlds()[world][0]

    def turns(self, world, state, what, seconds=SECONDS):
        end = time.monotonic() + seconds
        while (now := self.state(world)) != state:
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: {world} is {now}")
            time.sleep(0.1)
        report("ok ", what)

    def skip(self, seconds):
        # The server lets go of the last chunks within seconds.
        time.sleep(2.5)
        self.server.say(f"worldstrial skip {seconds}")

    def rests(self, world, what):
        # After a way through a portal the game keeps the chunks around it for 15 seconds.
        for _ in range(10):
            self.skip(3600)
            if self.state(world) != "Open":
                break
        self.turns(world, "Unloaded", what)
        self.server.ask("worlds list", f"{world}.*because it was empty")

    def stays_open(self, world, what, seconds=3600):
        self.skip(seconds)
        time.sleep(1)
        if (now := self.state(world)) != "Open":
            raise ValueError(f"not so: {what}: {world} is {now}")
        report("ok ", what)

    def goes_after(self, minutes, *worlds):
        for world in worlds:
            self.do(f"modify {world} set unload-empty-after {minutes}", "unload-empty-after of")

    def tp(self, name, world):
        self.server.do(f"tp {name} {world}", f"{name} is in {world} now", SECONDS)


class Boxes(Rest, trial_portals.Portals):
    """With portals between places."""


def begin(worlds, name, program, *names, most=0):
    trial = Rest(worlds, name, program, most)
    for world in names:
        trial.create(world)
    trial.server.say("defaultgamemode survival")
    return trial


def goes(worlds, program):
    """A world goes when it is empty for long enough, and comes back for a visitor."""
    trial = begin(worlds, "-rest", program, "arena", "lobby")
    server, do = trial.server, trial.do
    trial.goes_after(1, "arena")
    trial.stays_open("arena", "it stays for its minute", 40)
    trial.rests("arena", "and goes after it")
    if trial.state("lobby") != "Open":
        raise ValueError("lobby has gone as well")
    anna = trial.joins("Anna")
    trial.tp("Anna", "arena")
    trial.comes("arena", "Anna", "a visitor gets it back")
    trial.stays_open("arena", "it stays while somebody is there")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.rests("arena", "and goes once they have left")

    # Held chunks, of which the console hears once.
    trial.tp("Anna", "arena")
    trial.inside("forceload add 64 64", "force loaded")
    trial.goes("Anna", "overworld", "0 -60 0")
    start = len(server.lines)
    for _ in range(3):
        trial.stays_open("arena", "it stays while an operator holds a chunk")
    told = [line for line in server.lines[start:] if "stays loaded although" in line]
    if len(told) != 1:
        raise ValueError(f"the console was told {told}")
    server.expect("It is kept by /forceload" in told[0], f"it does not say who: {told}")
    report("ok ", server.ask("worlds usage", "kept loaded by /forceload"))
    trial.inside("forceload remove 64 64", "force loaded|Unmarked|no longer")
    trial.rests("arena", "and goes once nobody does")

    # What an operator says, and the property.
    do("load arena", "arena is loaded")
    do("unload arena", "arena is unloaded")
    server.do("tp Anna arena", "arena is not loaded")
    do("modify arena set load-on-visit true", "is now true")
    trial.tp("Anna", "arena")
    trial.goes("Anna", "overworld", "0 -60 0")
    do("modify arena set load-on-visit false", "is now false")
    trial.rests("arena", "it goes also if no visitor loads it")
    server.do("tp Anna arena", "arena is not loaded")
    do("modify arena set load-on-visit auto", "is now auto")
    # Two at once, and one who leaves the game.
    ben = trial.joins("Ben")
    start = len(server.lines)
    server.say("worlds tp Anna,Ben arena")
    server.wait_for("2 of 2 players have arrived", SECONDS, start)
    loads = [line for line in server.lines[start:] if re.search("could not|cannot", line)]
    if loads:
        raise ValueError(f"not without a word: {loads}")
    trial.goes("Anna", "overworld", "0 -60 0")
    trial.stays_open("arena", "it stays for the second")
    ben.leave()
    trial.rests("arena", "and goes when they have left the game")
    start = len(server.lines)
    server.say("worlds usage")
    for pattern in (r"world: [\d.]+ ms a tick, 1 players, \d+ chunks, \d+ beings, .*[KM]B", r"lobby: [\d.]+ ms a tick, 0 players", "held up a tick since the start: .* ms, for"):
        report("ok ", server.wait_for(pattern, SECONDS, start))
    if any("arena:" in line for line in server.lines[start:]):
        raise ValueError("arena is not loaded, but listed")
    anna.leave()
    server.stop()


def clock(worlds, program):
    """The same without a trick, after a minute of the server's own time."""
    trial = begin(worlds, "-rest-clock", program, "arena")
    trial.goes_after(1, "arena")
    began = time.monotonic()
    trial.turns("arena", "Unloaded", "it goes by itself", 75)
    if (took := time.monotonic() - began) < 50:
        raise ValueError(f"already after {took:.0f} s")
    trial.server.stop()


def ways(worlds, program):
    """Portals of the game open the worlds they lead to."""
    trial, anna = trial_links.begin(worlds, "-rest-ways", program, "Anna")
    trial.__class__ = Rest
    trial.program = program
    trial_links.others(trial)
    trial.ask("gamerule spawn_mobs false", "is now set to")
    # Slimes that were there before would kill her.
    trial.do("modify arena set difficulty peaceful", "is now peaceful")
    trial.goes_after(1, "arena_nether", "arena_the_end")
    for place, world in ((NETHER, "arena_nether"), (END, "arena_the_end")):
        trial.rests(world, f"{world} goes")
        # The way in and what lies there has no rights, and loads nothing.
        trial.inside(f'summon item {place} {{Item:{{id:"stone",count:1}},CustomName:"thing"}}', "Summoned")
        time.sleep(1.5)
        if trial.state(world) != "Unloaded":
            raise ValueError(f"a thing has opened {world}")
        trial.do(f"modify {world} set player-limit 0", "is now 0")
        start = len(anna.heard)
        trial.enter("Anna", place)
        report("ok ", anna.reads("Nobody may go to", start))
        if trial.state(world) != "Unloaded":
            raise ValueError(f"somebody who may not go has opened {world}")
        trial.do(f"modify {world} reset player-limit", "player-limit of")
        trial.enter("Anna", place)
        trial.comes(world, "Anna", f"the portal opens {world}")
        trial.stays_open(world, "and it stays for them")
        trial.goes("Anna", "arena", "8 -60 8")
        trial.server.say("execute in minecraft:arena run kill @e[type=item]")
        trial.rests(world, f"{world} goes again")
    anna.leave()
    trial.server.stop()


def boxes(worlds, program):
    """Portals between places open the worlds they lead to, but not for whoever may not go."""
    trial, anna, ben = trial_portals.begin(worlds, "-rest-boxes", program, "Anna", "Ben")
    trial.server.ask("execute in minecraft:there run forceload remove all", "force loaded|Unmarked|no longer")
    trial.__class__, trial.program = Boxes, program
    trial.goes_after(1, "there")
    trial.rests("there", "the world behind the portal goes")
    trial.do("modify there set player-limit 0", "is now 0")
    trial.sets("portal-usage.enforce-portal-access false")
    start = len(ben.heard)
    # Anna is an operator and may go anywhere.
    trial.walk(ben)
    report("ok ", ben.reads("Nobody may go to", start))
    if trial.state("there") != "Unloaded":
        raise ValueError("somebody who may not go has opened it")
    trial.do("modify there reset player-limit", "player-limit of")
    trial.walk(ben)
    trial.comes("there", "Ben", "the portal opens it")
    trial.stays_open("there", "and it stays for them")
    trial.goes("Ben", "arena", "8 -60 0")
    trial.rests("there", "and goes again")
    for player in (anna, ben):
        player.leave()
    trial.server.stop()


def knocks(trial, name, world):
    """Somebody who logs in, for whom a world opens, and who then says nothing more: their program."""
    start = len(trial.server.lines)
    program = subprocess.Popen(
        [trial.program, str(trial.server.port), name], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL
    )
    trial.server.wait_for(f"Loaded world {world}", SECONDS, start)
    program.send_signal(signal.SIGSTOP)
    time.sleep(1)
    if any(f"{name}[" in line and "logged in with" in line for line in trial.server.lines[start:]):
        raise ValueError(f"{name} is in the game already")
    return program


def comes(worlds, program):
    """Joining and coming back after a death, in worlds that rest."""
    trial = begin(worlds, "-rest-join", program, "arena", "hub")
    server, do = trial.server, trial.do
    trial.goes_after(1, "arena", "hub")
    anna = trial.joins("Anna")
    trial.goes("Anna", "arena", "20 -60 20")
    anna.leave()
    trial.rests("arena", "it goes although somebody has left the game there")
    anna = trial.joins("Anna")
    trial.comes("arena", "Anna", "who joins gets it back and is where they were", "20 -60 20", "..2")
    trial.stays_open("arena", "and it stays")
    # A login that breaks off, alone and beside one that does not.
    anna.leave()
    trial.rests("arena", "it goes again")
    login = knocks(trial, "Anna", "arena")
    trial.stays_open("arena", "who logs in gets it, and it stays", 65)
    login.kill()
    # In less than the five minutes a login is waited for otherwise.
    for _ in range(3):
        trial.skip(65)
        time.sleep(1)
    trial.turns("arena", "Unloaded", "and goes once they have broken off", 1)
    login = knocks(trial, "Anna", "arena")
    anna = trial.joins("Anna")
    login.kill()
    trial.comes("arena", "Anna", "a second login gets in", "20 -60 20", "..2")
    # Not loaded for whoever may not be there.
    anna.leave()
    trial.rests("arena", "it goes again")
    server.ask("worlds config world.enforce-access true", "enforce-access is now true")
    anna = trial.joins("Anna")
    trial.comes("overworld", "Anna", "who may not be there appears at the main spawn")
    if trial.state("arena") != "Unloaded":
        raise ValueError("arena was opened for somebody who may not go there")
    server.ask("worlds config world.enforce-access false", "enforce-access is now false")

    # A respawn world that rests.
    do("modify arena set respawn-world hub", "respawn-world of")
    trial.tp("Anna", "arena")
    trial.rests("hub", "the world to come back in goes")
    server.ask("kill Anna", "Killed")
    trial.turns("hub", "Open", "and opens for somebody who has died")
    trial.stays_open("hub", "and stays for them")
    anna.process.stdin.write("respawn\n")
    anna.process.stdin.flush()
    trial.comes("hub", "Anna", "and there they come back")
    # A bed in one that rests.
    trial.goes("Anna", "arena", "5 -60 5")
    server.ask("execute in minecraft:hub run spawnpoint Anna 30 -60 30", "spawn point")
    do("modify arena reset respawn-world", "respawn-world of")
    trial.rests("hub", "the world of their respawn point goes")
    server.ask("kill Anna", "Killed")
    trial.turns("hub", "Open", "and opens as well")
    anna.process.stdin.write("respawn\n")
    anna.process.stdin.flush()
    trial.comes("hub", "Anna", "and they come back at their point", "30 -60 30", "..3")
    anna.leave()
    server.stop()


def most(worlds, program):
    """A limit for how many are loaded."""
    trial = begin(worlds, "-rest-most", program, "a", "b", most=2)
    server, do = trial.server, trial.do
    trial.create("c")
    trial.skip(40)
    trial.turns("a", "Unloaded", "one too many: the one that is empty the longest goes")
    anna, ben, cleo = (trial.joins(name) for name in ("Anna", "Ben", "Cleo"))
    trial.tp("Anna", "b")
    trial.skip(40)
    trial.tp("Ben", "a")
    if [trial.state(world) for world in "abc"] != ["Open", "Open", "Unloaded"]:
        raise ValueError(f"others are loaded: {server.worlds()}")
    report("ok ", "the one without players makes room")
    start = len(cleo.heard)
    server.do("tp Cleo c", "c cannot be opened now: 2 worlds are loaded")
    trial.goes("Ben", "overworld", "0 -60 0")
    server.do("tp Cleo c", "c cannot be opened now")
    report("ok ", "and none goes that was left a moment ago")
    trial.skip(40)
    trial.tp("Cleo", "c")
    trial.comes("b", "Anna", "nobody was sent out of a world")
    server.do("load a", "a is loaded")
    for player in (anna, ben, cleo):
        player.leave()
    server.stop()
    start = len(server.lines)
    server.start()
    report("ok ", server.wait_for("1 worlds are not loaded, because", 20))
    states = [state for world, (state, _) in server.settled().items() if world in "abc"]
    if sorted(states) != ["Open", "Open", "Unloaded"]:
        raise ValueError(f"the start loads {states}")
    server.stop()


def crowd(worlds, program):
    """Players who come and go all the time while worlds are loaded and unloaded for real, with a
    server that is killed in the middle."""
    names = ["w1", "w2", "w3", "w4", "w5"]
    trial = begin(worlds, "-rest-crowd", program, *names, most=3)
    server = trial.server
    server.settled()
    trial.goes_after(1, *names)
    for number, world in enumerate(names):
        trial.server.do(f"load {world}", "is loaded", 20)
        server.say(f"execute in minecraft:{world} run forceload add 0 0")
        time.sleep(0.5)
        server.ask(f"execute in minecraft:{world} run setblock {number} 0 0 gold_block", "Changed")
        server.ask(f"execute in minecraft:{world} run forceload remove 0 0", "force loaded|Unmarked|no longer")
    chance = random.Random(7)

    def walk(seconds):
        players = [trial.joins(f"P{number}") for number in range(4)]
        end, trips = time.monotonic() + seconds, 0
        over = threading.Event()

        def hurry():
            while not over.wait(1.5):
                server.say("worldstrial skip 45")

        clock = threading.Thread(target=hurry, daemon=True)
        clock.start()
        start = len(server.lines)
        while time.monotonic() < end:
            player = chance.choice(players)
            if chance.random() < 0.15:
                player.leave()
                players[players.index(player)] = trial.joins(player.name)
            else:
                server.say(f"worlds tp {player.name} {chance.choice([*names, *['overworld'] * 5])}")
                trips += 1
            time.sleep(chance.uniform(0.02, 0.3))
        over.set()
        arrived = sum(" now." in line and " is in " in line for line in server.lines[start:])
        gone = sum("Unloaded world w" in line for line in server.lines[start:])
        report("ok ", f"{trips} trips, {arrived} arrivals, {gone} times a world has gone")
        if arrived < trips / 3 or gone < seconds / 5:
            raise ValueError("hardly anybody arrives, or no world goes")
        bad = [line for line in server.lines[start:] if re.search("could not be|panicked|ERROR", line)]
        if bad:
            raise ValueError(f"not without a word: {bad[:5]}")
        return players

    def whole():
        for number, world in enumerate(names):
            if trial.state(world) != "Open":
                server.do(f"load {world}", "is loaded", 20)
            server.say(f"execute in minecraft:{world} run forceload add 0 0")
            time.sleep(0.5)
            server.ask(f"execute in minecraft:{world} if block {number} 0 0 gold_block", "Test passed")
            server.say(f"execute in minecraft:{world} run forceload remove 0 0")
        report("ok ", "every world is as it was")

    before = server.settled()
    walk(25)
    # In the middle of it: one world goes, and somebody waits for another.
    server.say("worldstrial skip 600")
    server.say("worlds tp P1 w5")
    server.kill()
    server.start()
    after = server.settled()
    if {world: identity for world, (_, identity) in before.items()} != {world: one for world, (_, one) in after.items()}:
        raise ValueError(f"other worlds than before: {after}")
    whole()
    for player in walk(15):
        player.leave()
    trial.skip(3600)
    trial.turns("w1", "Unloaded", "in the end nobody is anywhere")
    whole()
    server.stop()


TRIALS = {
    "rest": goes,
    "rest-clock": clock,
    "rest-ways": ways,
    "rest-boxes": boxes,
    "rest-join": comes,
    "rest-most": most,
    "rest-crowd": crowd,
}
