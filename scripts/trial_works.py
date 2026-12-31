#!/usr/bin/env python3
"""Work on worlds on real servers: each operation, and each cut off by killing the server.

usage: trial_works.py [<trial>...]       build | afar | options | start | people | travel |
                                         spawn | rules | links |
                                         links-terms | links-things | links-off |
                                         links-lava | links-lava-waiting |
                                         links-lava-things | portals | portals-worlds |
                                         portals-things | portals-fill | kept | kept-people |
                                         kept-refused | clone-running | clone-quiet |
                                         clone-main | clone-beside | clone-slow |
                                         clone-cut |
                                         outside | outside-visitor | family |
                                         carried-menu | carried-play | carried-many |
                                         carried-regroup | players-join |
                                         players-gone | players-beds | players-kept |
                                         players-crash | players-respawn | rest | rest-clock |
                                         rest-ways | rest-join | rest-most | rest-crowd |
                                         import | import-cut | import-refused |
                                         import-files |
                                         beside | editor | cut-<operation> | crash-steps |
                                         crash-start-<operation> | crash-backup | crash-storm-<0 to 3> |
                                         crowd-logins | crowd-tick | crowd-bulk |
                                         crowd-foreign | crowd-anchor | crowd-riders |
                                         beside-chunks | beside-gone | beside-money |
                                         beside-paid-<0 to 3> | beside-rest |
                                         beside-crash | beside-proxy; without, all that
                                         need no other program

Servers run side by side. Builds the package with `/worldstrial` first, which tells what no
command does; SKIP_BUILD=1 takes the one in dist/, and SERVER names the program of the server.
`beside` has SoulGuard on the server as well, whose package SOULGUARD=<path> names, and
`editor` has SoulEdit, SOULEDIT=<path>. `family`, `beside-rest` and `beside-crash`
need both and SOULPLOTS, `beside-proxy` the program PROXY.
ROUNDS=<n> kills each operation so often, 8 times without. LARGE=<n> is how many megabytes the world
has that is copied while something else happens, 1200 without.
"""

import os
import pathlib
import re
import shutil
import subprocess
import sys
import threading
import time

import tester
import trial_beside
import trial_clone
import trial_crash
import trial_crowd
import trial_groups
import trial_import
import trial_inventories
import trial_kept
import trial_links
import trial_outside
import trial_players
import trial_portals
import trial_rest
import trial_rules
from project import ID, ROOT, TARGET
from server import CACHE, Server, report, server_program
from side_by_side import share_out
from trial_travel import Player

ROUNDS = int(os.environ.get("ROUNDS", 8))
# These need packages or programs that variables name.
NEED_MORE = ("beside", "editor", "family", "beside-rest", "beside-crash", "beside-proxy")
DIMENSIONS = "world/dimensions/minecraft"


class Worlds(Server):
    """A server that is asked for its worlds."""

    def do(self, line, pattern, seconds=8):
        report("ok ", self.ask(f"worlds {line}", f"(?i){pattern}", seconds))

    def worlds(self):
        """What the plugin knows: the state and the identity of each world."""
        start = len(self.lines)
        self.ask("worldstrial list", r"world end", 20)
        found = [re.search(r"world (\S+) ([A-Z]\w+) (\w{32})$", line) for line in self.lines[start:]]
        return {one[1]: (one[2], one[3]) for one in found if one}

    def settled(self):
        """The same as soon as nothing is under way any more."""
        for _ in range(300):
            worlds = self.worlds()
            if not self.intents() and all(state in ("Open", "Unloaded") for state, _ in worlds.values()):
                return worlds
            time.sleep(0.1)
        raise ValueError(f"never at rest: {worlds}, {self.intents()}")

    def intents(self):
        folder = self.folder / "plugins" / ID / "work"
        return [file.name for file in folder.glob("*.*") if file.is_file()] if folder.exists() else []

    def place(self, world):
        return self.folder / DIMENSIONS / world

    def expect(self, what, why):
        if not what:
            raise ValueError(f"{why}; worlds: {self.worlds()}")


def trial_build():
    """Each operation once, and again after a restart."""
    server = Worlds(trial="-build")
    server.do("create Arena normal", "Arena is ready")
    server.do("create arena normal", "There is a world")
    server.do("create deep nether", "deep is ready")
    server.do("create far the_end --generator void", "far is ready")
    worlds = server.settled()
    server.expect({"arena", "deep", "far", "overworld", "the_nether", "the_end"} == set(worlds), "other worlds")
    server.do("unload overworld", "cannot be unloaded")
    server.do("unload arena", "Arena is unloaded")
    server.do("unload arena", "is not loaded")
    server.do("load arena", "Arena is loaded")
    start = len(server.lines)
    server.do("unload deep --no-save", "deep is unloaded")
    report("ok ", server.wait_for("On the disk is its state of|has not been saved since it was loaded", 5, start))
    server.do("remove deep", "deep is not known any more")
    server.do("create deep nether", "holds something already")
    server.do("import deep normal", "holds one of the kind")
    server.do("import deep nether", "deep is known now")
    server.expect(server.settled() == worlds, f"not as before: {worlds}")
    # A folder copied by hand gets an identity of its own.
    server.do("unload arena", "Arena is unloaded")
    shutil.copytree(server.place("arena"), server.place("copy"))
    server.do("load arena", "Arena is loaded")
    server.do("import copy normal", "copy is known now")
    worlds = server.settled()
    server.expect(worlds["copy"][1] != worlds["arena"][1], "the copy is taken for its original")
    server.do("load nowhere", "no world nowhere")
    server.do("import nowhere normal", "is missing")
    server.do("create bad normal --generator nobody:nothing", "bad could not be made")
    server.expect("bad" not in server.settled(), "bad is known")
    server.do("create bad nether --generator void", "bad is ready")
    # Several at once.
    start = len(server.lines)
    for number in range(4):
        server.say(f"worlds create many{number} normal")
    for number in range(4):
        server.wait_for(f"many{number} is ready", 60, start)
    worlds = server.settled()
    server.stop()
    server.start()
    server.expect(server.settled() == worlds, f"not as before the restart: {worlds}")
    server.stop()
    # Without its folder a world is known, but not loaded, and the others are.
    shutil.rmtree(server.place("far"))
    server.start()
    report("ok ", server.wait_for("far could not be loaded", 20))
    server.expect(server.settled()["far"][0] == "Unloaded", "far is loaded")
    server.stop()


def trial_afar():
    """What an RCON client reads of commands that answer later: all of it, as long as it waits."""
    server = Worlds(trial="-afar", files={"config.toml": "command.confirm-mode = 'disable'\n"})

    def reads(line, *wanted, within=5):
        said, seconds = server.from_afar(f"worlds {line}")
        server.expect(all(text in said for text in wanted), f"{line}: {said!r} after {seconds:.1f} s, not {wanted}")
        server.expect(seconds < within, f"{line} took {seconds:.1f} s")
        report("ok ", f"worlds {line}: {len(said.splitlines())} lines after {seconds:.2f} s, the last:", said.splitlines()[-1])

    reads("list", "world")
    reads("create arena normal --generator void", "arena is ready")
    reads("usage", "arena", "ms a tick", "held up a tick")
    reads("border get arena", "arena")
    reads("purge all monster arena", "arena")
    reads("setspawn arena:0,70,0", "arena")
    reads("tp Nobody arena", "Nobody")
    reads("clone arena twin", "twin is there")
    reads("inv bulkedit undo", "nothing")
    reads("unload twin", "twin is unloaded")
    reads("delete twin", "twin is deleted")
    reads("deleted", "twin")
    reads("load nowhere", "no world nowhere")
    server.stop()


def trial_options():
    """A bonus chest, layers and a single biome of a new world, also after a restart and regenerated."""
    server = Worlds(trial="-options", files={"config.toml": "command.confirm-mode = 'disable'\n"})
    layers = '{"layers":[{"block":"bedrock","height":1},{"block":"diamond_block","height":2}],"biome":"desert"}'
    server.do("create chest normal -c --seed 11", "chest is ready", 60)
    server.do("create plain normal --seed 11", "plain is ready", 60)
    server.say("difficulty peaceful")
    anna = Player(PLAYER, server, "Anna")
    for world, wanted in (("chest", "Success"), ("plain", "No blocks")):
        server.do(f"tp Anna {world}", f"Anna is in {world} now", 20)
        place = server.ask("data get entity Anna Pos", r"entity data: \[").split("[")[-1]
        x, y, z = (int(float(axis)) for axis in re.findall(r"-?[\d.]+(?=d)", place))
        server.ask(f"execute in minecraft:{world} run forceload add {x - 16} {z - 16} {x + 16} {z + 16}", "force loaded")
        time.sleep(3)
        box = f"{x - 14} {y - 14} {z - 14} {x + 14} {y + 14} {z + 14}"
        report("ok ", world, server.ask(f"execute in minecraft:{world} run fill {box} barrel replace chest", wanted, 20))
    anna.leave()
    server.do(f"create layered normal --world-type flat --generator-settings {layers}", "layered is ready")
    server.do("create meadow normal --world-type flat --biome @single:meadow", "meadow is ready")
    server.do("create sand normal --biome @single:desert --seed 4", "sand is ready", 60)
    server.do("create bad normal --world-type flat --biome @single:nowhere", "bad could not be made")
    server.do("create bad normal --biome @single:desert --generator void", "single biome is only for")
    server.do('create bad normal --generator-settings {"layers":[]}', "only for flat worlds")
    server.do("create bad normal -c -f 0,80,0", "needs a spawn that is searched")
    server.expect("bad" not in server.settled(), "bad is known")

    def looks():
        server.settled()
        inside = "execute in minecraft:"
        for world in ("layered", "meadow", "sand"):
            server.say(f"{inside}{world} run forceload add 0 0")
        time.sleep(2)
        for world, condition in {
            "layered": "block 3 -63 3 diamond_block",
            "layered ": "block 3 -61 3 air",
            "layered  ": "biome 3 -60 3 desert",
            "meadow": "block 3 -61 3 grass_block",
            "meadow ": "biome 3 -60 3 meadow",
            "sand": "biome 3 70 3 desert",
            "sand ": "biome 3 -40 3 desert",
        }.items():
            report("ok ", world, condition, server.ask(f"{inside}{world.strip()} if {condition}", "Test passed"))

    looks()
    server.do("info layered", "diamond_block")
    server.stop()
    server.start()
    looks()
    server.do("regen layered --seed 9", "layered is new")
    server.do("regen sand --seed 9", "sand is new", 60)
    server.do("clone layered twin", "twin is there", 30)
    looks()
    server.do("info twin", "diamond_block")
    server.stop()


def trial_start():
    """Worlds the server loads itself, and a server that waits for all worlds."""
    server = Worlds(trial="-start")
    server.do("create arena normal", "arena is ready")
    server.stop()
    settings = server.folder / "soulshale.toml"
    before = settings.read_text() if settings.exists() else ""
    settings.write_text(f'{before}\n[extra-worlds.spare]\ngenerator = "flat"\n')
    own = server.folder / "plugins" / ID / "config.toml"
    own.write_text(own.read_text().replace("wait-for-worlds = false", "wait-for-worlds = true"))
    server.start()
    # Asked in the first moment anybody can.
    worlds = server.worlds()
    server.expect(worlds["arena"][0] == worlds["spare"][0] == "Open", "not open at once")
    server.do("remove spare", "own settings name this world")
    server.do("unload spare", "spare is unloaded")
    server.do("load spare", "spare is loaded")
    server.stop()


class Somebody:
    """The scripted player, who only is there."""

    def __init__(self, server, name):
        self.process = subprocess.Popen(
            [PLAYER, str(server.port), name], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )
        threading.Thread(target=self.process.stdout.read, daemon=True).start()
        server.wait_for(rf"{name}\S* logged in with entity id", 8)


def trial_people():
    """Worlds with somebody in them, and a backup."""
    server = Worlds(trial="-people")
    server.do("create arena normal", "arena is ready")
    player = Somebody(server, "Anna")
    server.ask("execute in minecraft:arena run tp Anna 0 100 0", "Teleported Anna")
    time.sleep(1)
    server.do("unload arena", "There are players in arena: Anna")
    server.expect(server.settled()["arena"][0] == "Open", "not open again")
    server.do("unload arena --remove-players", "arena is unloaded")
    report("ok ", server.ask("execute in minecraft:overworld if entity Anna", "Test passed"))
    server.do("load arena", "arena is loaded")
    server.ask("execute in minecraft:arena run tp Anna 0 100 0", "Teleported Anna")
    time.sleep(1)
    start = len(server.lines)
    server.say("soulshale backup")
    server.say("worlds remove arena -r")
    report("ok ", server.wait_for("arena is not known any more|arena could not be removed", 60, start))
    server.settled()
    player.process.kill()
    server.stop()


def trial_travel():
    """Players on their way to worlds that come, fail and go meanwhile."""
    # So the console tells when the state of a world changes.
    server = Worlds(trial="-travel", files={"config.toml": "misc.global-debug = 1\n"})
    anna, ben = Player(PLAYER, server, "Anna"), Player(PLAYER, server, "Ben")

    def meanwhile(first, state, *lines, says):
        """Types lines as soon as a world is in this state, and waits for all answers."""
        start = len(server.lines)
        server.say(f"worlds {first}")
        if state:
            server.wait_for(f"minecraft:.* has changed, {state}", 8, start)
        server.say("\n".join(f"worlds {line}" for line in lines))
        for pattern in says:
            report("ok ", server.wait_for(f"(?i){pattern}", 8, start))

    def goes(world, journey, line, done, name):
        """Takes a world away from somebody who is on the way, although chunks are made for them."""
        start = len(server.lines)
        server.say(f"worlds {journey}\nworlds {line}")
        report("ok ", server.wait_for(f"{name}: {world} is not loaded", 8, start))
        report("ok ", server.wait_for(done, 8, start))

    def inside(world, names, wanted=True):
        for name in names:
            result = "passed" if wanted else "failed"
            server.ask(f"execute in minecraft:{world} if entity @a[name={name},distance=0..]", f"Test {result}")

    def looks(name, yaw, pitch):
        # The scripted player looks where it likes, so this is what the server has told it.
        sent = [line for line in server.lines if f"{name} is sent to look at" in line][-1]
        server.expect(sent.endswith(f"at {yaw} {pitch}"), f"another direction: {sent}")

    # They wait for a world that is being made, and look as its spawn says.
    begin = "--generator flat -f 8,-60,8:30:90"
    meanwhile(f"create arena normal {begin}", "Opening", "tp Anna,Ben arena", says=["arena is ready", "2 of 2 players"])
    inside("arena", ["Anna", "Ben"])
    looks("Anna", 90, 30)
    meanwhile("tp Anna,Ben overworld", None, "list", says=["2 of 2 players"])
    server.do("unload arena", "arena is unloaded")
    server.do("tp Anna arena", "arena is not loaded")
    meanwhile("load arena", "Opening", "tp Anna arena", says=["arena is loaded", "Anna is in arena"])
    looks("Anna", 90, 30)

    # It goes with somebody in it and somebody on the way to a place that takes a while.
    far = "e:arena:90000,300,90000 --unsafe"
    goes("arena", f"tp Ben {far}", "unload arena --remove-players", "arena is unloaded", "Ben")
    inside("overworld", ["Anna", "Ben"])
    server.do("load arena", "arena is loaded")
    goes("arena", f"tp Ben {far}", "unload arena", "arena is unloaded", "Ben")
    meanwhile("load arena", "Opening", "tp Ben arena", "unload arena", says=["done with arena already", "Ben is in arena"])
    server.do("tp @a[name=Ben] overworld", "Ben is in world")
    server.do("tp Anna,@a[name=Nobody] overworld", "This stands for nobody here")
    server.do("tp @a[nope=1] overworld", "The server cannot read this: ")

    # The rules of a world hold from its opening until it goes.
    server.do("modify arena set player-limit 0", "player-limit of arena is now 0")
    server.do("debug", "awake: .*Teleports")
    start = len(ben.heard)
    server.say("deop Ben")
    server.say("execute in minecraft:arena run tp Ben 8 -60 8")
    report("ok ", ben.reads("Nobody may go to arena", start))
    server.do("unload arena", "arena is unloaded")
    server.do("modify arena reset player-limit", "player-limit of arena is")

    # One that does not open. That shows within a tick or two, so not each of them is waited for.
    for _ in range(20):
        start = len(server.lines)
        meanwhile("create bad normal --generator nobody:nothing", "Opening", "tp Anna bad", says=["bad could not be made"])
        if "is not loaded" in server.wait_for("Anna: bad is not loaded|no world bad", 8, start):
            break
    else:
        raise ValueError("nobody has waited for the world that does not open")
    server.do("load arena", "arena is loaded")

    # Removed for good, and there after a restart.
    server.do("create other normal", "other is ready")
    goes("other", "tp Anna e:other:90000,300,90000 --unsafe", "remove other", "other is not known any more", "Anna")
    anna.leave()
    ben.leave()
    before = server.settled()
    server.stop()
    server.start()
    server.expect(server.settled() == before, f"not as before the restart: {before}")
    anna = Player(PLAYER, server, "Anna")
    server.do("tp Anna arena", "Anna is in arena")
    looks("Anna", 90, 30)
    anna.leave()
    server.stop()


def trial_spawn():
    """The spawn of this seed lies in deep powder snow, and is moved to where one can stand."""
    server = Worlds(trial="-spawn", files={"config.toml": "command.confirm-mode = 'disable_console'\n"})
    anna = Player(PLAYER, server, "Anna")
    server.say("gamemode survival Anna")
    snow = "--seed -6764725194720697356"
    start = len(server.lines)
    # Whoever goes at once waits until the spawn is where one can stand.
    server.do(f"create snow normal {snow}", "snow is ready")
    server.do("tp Anna snow", "Anna is in snow", 20)
    report("ok ", server.wait_for("the spawn of minecraft:snow was not safe and is at", 20, start))
    server.do("tp Anna overworld", "Anna is in world")
    start = len(server.lines)
    server.do("regen snow", "snow is new", 20)
    server.do("tp Anna snow", "Anna is in snow", 20)
    report("ok ", server.wait_for("the spawn of minecraft:snow was not safe and is at", 20, start))
    server.do("tp Anna overworld", "Anna is in world")
    start = len(server.lines)
    server.do(f"create left normal {snow} --no-adjust-spawn", "left is ready")
    server.do("tp Anna left", "no safe place")
    server.do(f"create given normal {snow} -f 0,99,0", "given is ready")
    server.do("tp Anna given", "no safe place")
    server.expect("not safe" not in "".join(server.lines[start:]), "a spawn that is to stay was moved")
    # Its chunks do not come any more, which says nothing about the place.
    server.do(f"create brief normal {snow}", "brief is ready")
    server.do("unload brief", "brief is unloaded")
    server.expect("no safe place near" not in "".join(server.lines[start:]), "told of a world that was going")
    anna.leave()
    server.stop()


def cut(operation):
    """Kills the server a moment after an operation has begun, a little later each time, and looks
    whether the next start leaves everything whole."""
    server = Worlds(trial=f"-cut-{operation}")
    mark = server.place("arena") / "mark.txt"
    before = None
    for number in range(ROUNDS + 2):
        worlds = server.settled()
        # The world is there and open, or not, as the operation needs it.
        wants = {"create": None, "import": "folder", "load": "Unloaded", "unload": "Open", "remove": "Open"}[operation]
        if wants == "folder" and "arena" not in worlds and not mark.exists() or wants in ("Open", "Unloaded"):
            if "arena" not in worlds:
                kind = "import" if mark.exists() else "create"
                server.ask(f"worlds {kind} arena normal", "arena is (ready|known now)", 8)
                if not mark.exists():
                    mark.write_text("mine")
                    before = server.settled()["arena"][1]
        worlds = server.settled()
        if wants in (None, "folder") and "arena" in worlds:
            server.ask("worlds remove arena -r", "not known any more", 8)
            if wants is None:
                shutil.rmtree(server.place("arena"))
        if wants == "Unloaded" and worlds["arena"][0] == "Open":
            server.ask("worlds unload arena", "arena is unloaded", 8)
        if wants == "Open" and worlds["arena"][0] == "Unloaded":
            server.ask("worlds load arena", "arena is loaded", 8)
        start, began = len(server.lines), time.monotonic()
        server.say(f"worlds {operation} arena" + (" normal" if operation in ("create", "import") else ""))
        if number < 2:
            # Twice to its end, to know how long it takes once everything has been read before.
            server.wait_for("arena is (ready|known now|loaded|unloaded|not known)", 8, start)
            took = time.monotonic() - began
            continue
        if number % 2 and operation in ("create", "import", "remove"):
            # Between the first and the last change of a file, which is over in milliseconds.
            when = "in the midst of its files"
            while not server.intents() and time.monotonic() < began + took + 1:
                pass
        else:
            share = (number - 2) / max(ROUNDS - 1, 1)
            when = f"after {share:.0%} of {took:.2f} s"
            time.sleep(took * share)
        server.kill()
        left = server.intents()
        server.start()
        worlds = server.settled()
        there, known = server.place("arena").exists(), worlds.get("arena")
        if operation == "create":
            server.expect(bool(known) == there, "table and folder do not fit")
            server.expect(not known or known[0] == "Open", "known, but not open")
        else:
            server.expect(there and mark.exists(), "the folder has gone")
            server.expect(not known or known == ("Open", before), f"another world than {before}")
            server.expect(known or operation in ("import", "remove"), "the world is not known any more")
        report("ok ", f"{operation} cut off {when}, left {left}: {known}")
    server.stop()


def main():
    trials = {"build": trial_build, "start": trial_start, "people": trial_people, "travel": trial_travel, "afar": trial_afar, "options": trial_options, "spawn": trial_spawn}
    trials["rules"] = lambda: trial_rules.rules(Worlds, PLAYER)
    others = trial_links.TRIALS | trial_portals.TRIALS | trial_kept.TRIALS | trial_players.TRIALS
    others |= trial_groups.TRIALS | trial_inventories.TRIALS | trial_rest.TRIALS | trial_outside.TRIALS
    others |= trial_crash.TRIALS | trial_crowd.TRIALS | trial_beside.TRIALS
    others |= trial_import.TRIALS | trial_clone.TRIALS
    for name, trial in others.items():
        trials[name] = lambda trial=trial: trial(Worlds, PLAYER)
    trials["beside"] = lambda: trial_rules.beside(Worlds, PLAYER, os.environ["SOULGUARD"])
    trials["editor"] = lambda: trial_portals.editor(Worlds, PLAYER, os.environ["SOULEDIT"])
    for operation in ("create", "import", "load", "unload", "remove"):
        trials[f"cut-{operation}"] = lambda operation=operation: cut(operation)
    for operation in trial_kept.CUTS:
        trials[f"cut-{operation}"] = lambda operation=operation: trial_kept.cut(Worlds, operation, ROUNDS)
    wanted = sys.argv[1:] or [name for name in trials if name not in NEED_MORE]
    if set(wanted) - set(trials):
        sys.exit(__doc__)
    server_program()
    global PLAYER
    PLAYER = tester.build(ROOT, CACHE) / "player"
    if not os.environ.get("SKIP_BUILD"):
        build = f". {ROOT}/scripts/env.sh && cargo build --profile trial --locked -p {ID} --features {ID}/trial"
        subprocess.run(["bash", "-c", f"{build} && python3 scripts/bundle.py soul"], env=os.environ | {"PROFILE": "trial"}, check=True)

    def one(_kind, _number, tasks):
        for _, trial in tasks:
            trial()

    failed = share_out({name: {name: trials[name]} for name in wanted}, one, TARGET / "server/took-works.json")
    for kind, _, error in failed:
        report("FAILED", f"{kind}:", error)
    if failed:
        sys.exit(1)


if __name__ == "__main__":
    main()
