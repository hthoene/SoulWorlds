"""Moving over from Multiverse: everything once, twice, cut off and with damaged files, and players
from the files of another server."""

import hashlib
import random
import re
import shutil
import time
import tomllib

import foreign
from project import ID
from server import report
from trial_players import Players

WORLDS = ("arena", "build", "islands")
MIGRATE = "migrate multiverse"
OVER = r"Players taken over: (\d+), with (\d+) items"
BUSY = "Something is being taken over already"
# The fields of a record, see core::carried: a set, and an import that was there.
SET, IMPORT = 6, 10
MANY = 1500


class Import(Players):
    """A server whose worlds are there, but nobody knows them, beside the folders of the original."""

    def __init__(self, worlds, name, program, players=None):
        super().__init__(worlds, name, program, {"config.toml": "command.confirm-mode = 'disable_console'\n"})
        for world in WORLDS:
            self.create(world)
        self.server.say("execute in minecraft:arena run setblock 12 -57 12 stone")
        self.server.say("execute in minecraft:arena run forceload add 0 0 31 31")
        self.server.ask("execute in minecraft:arena run fill 20 -60 20 20 -58 22 water", "filled")
        # Purple blocks need a frame until a portal of ours keeps them.
        self.server.ask("execute in minecraft:arena run fill 12 -61 11 12 -57 15 obsidian", "filled")
        self.server.ask("execute in minecraft:arena run fill 12 -60 12 12 -58 14 nether_portal[axis=z]", "filled")
        self.server.stop()
        self.plugins = self.server.folder / "plugins"
        known = tomllib.loads((self.plugins / ID / "worlds.toml").read_text())["worlds"]
        seeds = {world: known[world]["seed"] for world in WORLDS}
        self.data = self.server.folder / "world/players/data"
        self.data.mkdir(parents=True, exist_ok=True)
        shutil.rmtree(self.plugins / ID)
        foreign.write(self.plugins, foreign.server(seeds) | {"Multiverse-Inventories/playernames.json": {}})
        self.names = {}

    def player(self, name, items=(), **more):
        """Somebody from the old server, with what they carry and what lies in its files."""
        (self.data / f"{foreign.id_of(name)}.dat").write_bytes(foreign.saved(name, items))
        self.files(name, **more)

    def files(self, name, **more):
        self.names[str(foreign.id_of(name))] = name
        foreign.write(self.plugins, foreign.player(name, **more))

    def start(self):
        foreign.write(self.plugins, {"Multiverse-Inventories/playernames.json": self.names})
        self.server.start()

    def do(self, line, pattern, seconds=8):
        self.server.do(line, pattern, seconds)

    def hash(self, *folders):
        """All files in it, so that nobody can change one unseen."""
        found = hashlib.sha256()
        for folder in folders:
            for file in sorted(path for path in folder.rglob("*") if path.is_file()):
                found.update(str(file).encode() + file.read_bytes())
        return found.hexdigest()

    def moves(self, line=MIGRATE, seconds=20):
        """Moves over and answers how many players and items have come."""
        end = time.monotonic() + seconds
        # One before tells how it has ended a moment before it is out of the way.
        while not (found := re.search(OVER, self.server.ask(f"worlds {line}", f"{OVER}|{BUSY}", seconds))):
            if time.monotonic() > end:
                raise ValueError("the last import is never out of the way")
            time.sleep(0.1)
        return int(found[1]), int(found[2])

    def report(self):
        return (self.plugins / ID / "import-report.txt").read_text()

    def says(self, *parts):
        text = self.report()
        for part in parts:
            if not re.search(part, text):
                raise ValueError(f"the report does not say {part!r}:\n{text}")
        report("ok ", "the report names", ", ".join(parts))

    def expect(self, is_so, what):
        if not is_so:
            raise ValueError(f"not so: {what}\n{self.report()}")
        report("ok ", what)

    def carries(self, name, items, what):
        """`items`: all that somebody has in their inventory, as a word and a number each."""
        end = time.monotonic() + 8
        while True:
            line = self.server.ask(f"data get entity {name} Inventory", "entity data: |no elements")
            found = re.findall(r'id: "minecraft:(\w+)"', line)
            counts = [int(count) for count in re.findall(r"count: (\d+)", line)]
            if dict(zip(found, counts)) == items and len(found) == len(items):
                return report("ok ", what)
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: {line}")
            time.sleep(0.1)

    def record_of(self, name):
        return foreign.record((self.data / f"{foreign.id_of(name)}.dat").read_bytes())


def anna(trial):
    sword = foreign.item("diamond_sword", 1, {"minecraft:custom_name": '"Säbel"', "minecraft:damage": "7"})
    games = foreign.profile({0: sword, 8: foreign.item("arrow", 40)}, stats={"el": "5"})
    islands = foreign.profile({0: foreign.item("bread", 3), 1: foreign.item("no_such_thing", 2)})
    old = foreign.profile({0: foreign.item("dirt", 64)})
    trial.player(
        "Anna",
        [(0, "minecraft:stone", 10)],
        groups=[("default", old), ("games", games)],
        # What the group has counts, not what the world had before.
        worlds=[("islands", islands), ("Arena", old), ("world", old)],
    )


def whole(worlds, program):
    """A move with everything, shown before, done twice, and with players who come meanwhile."""
    trial = Import(worlds, "-import", program)
    server = trial.server
    anna(trial)
    trial.player("Ben", [], groups=[("games", foreign.profile({0: foreign.item("apple", 5)}))])
    trial.files("Stranger", groups=[("games", foreign.profile({}))])
    # Damaged files and ones nobody knows.
    trial.player("Dora", [], groups=[("games", "{\"SURVIVAL\": {")], worlds=[("islands", foreign.profile({0: foreign.item("egg", 4)}))])
    foreign.write(trial.plugins, {
        "Multiverse-Inventories/worlds/islands/Nobody.json": "{}",
        "Multiverse-Inventories/worlds/gone/Anna.json": "{}",
    })
    original = [folder for folder in trial.plugins.iterdir() if folder.name.startswith("Multi")]
    trial.start()
    # Somebody who is there already carries what the server has saved.
    ben = trial.joins("Ben")
    server.ask("give Ben coal 7", "Gave 7")
    before = trial.hash(*original), trial.hash(trial.data)
    own = {file.name: file.read_bytes() for file in (trial.plugins / ID).glob("*.toml")}

    shown = trial.moves(f"{MIGRATE} --dry-run")
    trial.says("Worlds: 4", "Portals: 2", "Links: 1", "Groups: 2", "Anchors: 1", "lost", "generator", "Nobody", "worlds/gone", "Dora")
    now = {file.name: file.read_bytes() for file in (trial.plugins / ID).glob("*.toml")}
    trial.expect((now, trial.hash(trial.data)) == (own, before[1]), "a dry run changes nothing")
    told = trial.report()

    trial.expect((moved := trial.moves()) == shown, f"what comes is what was shown: {moved}")
    # Ben is in the game, and only the disk does not know yet what they have.
    lines = lambda text: sorted(line for line in text.splitlines() if "extra-worlds" not in line)
    trial.expect(lines(told) == lines(trial.report()), "and the report is the same")
    trial.expect(trial.hash(*original) == before[0], "the original's files are as before")
    found = server.settled()
    trial.expect(found["arena"][0] == found["build"][0] == "Open", "the worlds are loaded")
    trial.do("info arena", "Arena")
    server.ask("execute in minecraft:arena run gamerule spawn_mobs", "spawn_mobs")
    portals = (trial.plugins / ID / "portals.toml").read_text
    end = time.monotonic() + 8
    while time.monotonic() < end and portals().count("filling") < 2:
        time.sleep(0.2)
    trial.expect('"nether"' in portals().replace("'", '"') and '"water"' in portals().replace("'", '"'), "portals keep what they are filled with")
    server.ask("execute in minecraft:arena run setblock 12 -57 13 air", "Changed the block")
    time.sleep(0.5)
    purple = "execute in minecraft:arena if block 12 -58 13 nether_portal"
    trial.expect("passed" in server.ask(purple, r"Test (passed|failed)"), "also without a frame")

    trial.carries("Ben", {"coal": 7}, "who is there keeps what they carry")
    trial.goes("Ben", "arena", "8 -60 8")
    trial.carries("Ben", {"apple": 5}, "and gets what the group has")
    trial.goes("Ben", "overworld", "8 -60 8")
    trial.carries("Ben", {"coal": 7}, "and their own again")

    someone = trial.joins("Anna")
    trial.carries("Anna", {"stone": 10}, "who comes carries what the server has saved")
    trial.record("Anna", r"stored \{.*bread.: 3.*no_such_thing.: 2", "and has the others, also items nobody knows")
    trial.goes("Anna", "arena", "8 -60 8")
    trial.carries("Anna", {"diamond_sword": 1, "arrow": 40}, "with everything about each item")
    line = server.ask("data get entity Anna Inventory", "Säbel")
    trial.expect("damage" in line, "its name and its damage")
    line = server.ask("data get entity Anna XpLevel", "entity data: 5")
    server.ask("worlds spawn Anna", "")
    trial.goes("Anna", "islands", "8 -60 8")
    trial.carries("Anna", {"bread": 3}, "a world for itself has its own set")
    trial.goes("Anna", "overworld", "8 -60 8")
    files = [trial.data / f"{foreign.id_of(name)}.dat" for name in ("Anna", "Ben")]
    before = [file.stat().st_mtime_ns for file in files]
    someone.leave()
    ben.leave()
    # The import is over once their data are on the disk.
    end = time.monotonic() + 20
    while (trial.plugins / ID / "import/unfinished.toml").exists():
        if time.monotonic() > end:
            raise ValueError("the import of players is never over")
        time.sleep(0.2)
    # Whoever leaves is saved a moment later, on a busy disk some seconds.
    end = time.monotonic() + 60
    while any(file.stat().st_mtime_ns == old for file, old in zip(files, before)):
        if time.monotonic() > end:
            raise ValueError("who has left is not saved")
        time.sleep(0.1)
    records = {name: trial.record_of(name) for name in ("Anna", "Ben", "Dora")}
    trial.moves()
    trial.says("There is nothing new", "Anna has played here", "Ben has played here")
    changed = [name for name in ("Anna", "Ben") if trial.record_of(name) != records[name]]
    trial.expect(not changed, f"{changed or ''} once more changes nobody who has played")
    sets = lambda fields: [own for kind, own in fields if kind == SET]
    trial.expect(sets(trial.record_of("Dora")) == sets(records["Dora"]), "and gives nobody anything twice")
    server.stop()


def crowd(trial, count):
    """Players who all have the same: three sets and what they carry."""
    slots = {slot: foreign.item(kind, 3) for slot, kind in enumerate(("stone", "bread", "apple", "arrow"))}
    slots[9] = foreign.item("iron_sword", 1, {"minecraft:damage": "3"})
    own = foreign.profile(slots)
    for number in range(count):
        files = {"groups": [("default", own), ("games", own)], "worlds": [("islands", own), ("arena", own)]}
        trial.player(f"P{number}", [(0, "minecraft:stone", 1)], **files)


def cut(worlds, program):
    """Killed again and again while players come over; in the end each has everything once."""
    trial = Import(worlds, "-import-cut", program)
    server = trial.server
    crowd(trial, MANY)
    trial.start()
    draw, begun = random.Random(7), 0
    for round in range(6):
        if round < 3:
            server.say(f"worlds {MIGRATE}")
        time.sleep(draw.uniform(0.02, 0.5))
        server.kill()
        begun += (trial.plugins / ID / "import/unfinished.toml").exists()
        start = time.monotonic()
        server.start()
        report("ok ", f"killed, and back after {time.monotonic() - start:.1f} s")
    unfinished = trial.plugins / ID / "import/unfinished.toml"
    if not unfinished.exists():
        trial.moves(seconds=30)
    # It says how it has ended before a busy disk has everything; the file is there until then.
    end = time.monotonic() + 120
    while unfinished.exists():
        if time.monotonic() > end:
            raise ValueError("the import does not come to its end")
        time.sleep(0.1)
    trial.expect(begun, "it was cut off while players came")
    kinds = set()
    for number in range(MANY):
        fields = trial.record_of(f"P{number}")
        imports = sum(kind == IMPORT for kind, _ in fields)
        kinds.add((imports, tuple(sorted(own for kind, own in fields if kind == SET))))
    trial.expect(len(kinds) == 1, "all have the same")
    ((imports, sets),) = kinds
    trial.expect((imports, len(sets)) == (1, 2), "each set once")
    trial.joins("P5")
    trial.goes("P5", "arena", "8 -60 8")
    items = {"stone": 3, "bread": 3, "apple": 3, "arrow": 3, "iron_sword": 1}
    trial.carries("P5", items, "and what is in it")
    server.stop()


def refused(worlds, program):
    """What stops an import before it begins, and what waits for a start."""
    trial = Import(worlds, "-import-refused", program)
    server = trial.server
    anna(trial)
    groups = trial.plugins / "Multiverse-Inventories/groups.yml"
    good = groups.read_text()
    groups.write_text("groups: {a: [")
    trial.start()
    trial.do(MIGRATE, "Nothing was taken over", 20)
    trial.expect(not (trial.plugins / ID / "portals.toml").exists(), "and nothing was")
    trial.do(f"{MIGRATE} nowhere", "There is no folder")
    groups.write_text(good)
    someone = trial.joins("Anna")
    trial.carries("Anna", {"stone": 10}, "Anna is there already")
    trial.do(MIGRATE, "The players follow", 20)
    server.wait_for(OVER, 20)
    # The worlds may still be opening when all players are done.
    trial.expect(server.settled()["arena"][0] == "Open", "the arena is loaded")
    trial.goes("Anna", "arena", "8 -60 8")
    trial.carries("Anna", {"diamond_sword": 1, "arrow": 40}, "and gets their sets while playing")
    someone.leave()
    server.stop()


def files(worlds, program):
    """Players out of the folder of a world from another server."""
    trial = Import(worlds, "-import-files", program)
    server = trial.server
    trial.player("Anna", [(0, "minecraft:stone", 10)])
    there = trial.server.folder / "other/playerdata"
    foreign.write(there, {f"{foreign.id_of('Anna')}.dat": foreign.saved("Anna", [(3, "minecraft:egg", 6), (103, "minecraft:iron_helmet", 1)])})
    foreign.write(there, {f"{foreign.id_of('Ben')}.dat": b"nothing"})
    trial.start()
    for world in ("arena", "islands"):
        trial.do(f"import {world} normal", f"{world} is known now", 20)
    line = "inventories playerdata import arena"
    trial.do(line, "There are no files of players")
    # Noted for whoever is away, and meant for what they had until now.
    trial.do("config command.confirm-mode disable", "is now")
    trial.do("inventories bulkedit playerprofile clear @all world=arena", "players in the game are done")
    trial.expect(trial.moves(f"{line} other") == (1, 7), "Anna has another set")
    trial.expect(trial.moves(f"{line} other --replace") == (1, 7), "and can have it anew")
    someone = trial.joins("Anna")
    trial.carries("Anna", {"stone": 10}, "Anna carries what they had")
    trial.goes("Anna", "arena", "8 -60 8")
    trial.carries("Anna", {"egg": 6}, "and gets what the file has")
    server.ask("data get entity Anna equipment", "iron_helmet")
    trial.goes("Anna", "overworld", "8 -60 8")
    trial.carries("Anna", {"stone": 10}, "and theirs again")
    someone.leave()
    server.stop()


TRIALS = {"import": whole, "import-cut": cut, "import-refused": refused, "import-files": files}
