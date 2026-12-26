"""The server killed again and again: after each change an operation makes on the disk, and at any moment
while several operations run and players move about with what they carry. Each folder is in exactly
one place, everything is there once, and other plugins have heard of all that has happened.

`crash-steps` and `crash-start-*` have crates/soulworlds/examples/neighbour.rs on the server. ROUNDS
says how often each of the `crash-storm` trials kills its server.
"""

import os
import random
import re
import time
import zipfile
from collections import Counter

import trial_groups
import trial_inventories
import trial_outside
from server import report
from trial_kept import QUIET, Kept
from trial_travel import Player

ROUNDS = int(os.environ.get("ROUNDS", 8))
# These worlds make the start of a server that waits for all worlds take its time.
SPARE = [f"spare{number}" for number in range(12)]
OWN = {"overworld", "the_nether", "the_end", *SPARE}


class Steps(Kept):
    """Worlds, and what a neighbour has heard of them."""

    def __init__(self, worlds, name, settings=""):
        super().__init__(worlds, name, {"config.toml": QUIET["config.toml"] + settings})
        trial_outside.neighbour(self.server)

    def heard(self):
        file = next((self.server.folder / "plugins/neighbour").glob("**/heard.txt"), None)
        return file.read_text().splitlines() if file else []

    def disk(self):
        """What an operation changes on the disk, one after the other."""
        folders = (self.own / "work", self.own / "deleted", self.server.place("."))
        names = []
        for folder in folders:
            try:
                names.append(sorted(entry.name for entry in os.scandir(folder)))
            except FileNotFoundError:
                names.append([])
        names.append([os.path.exists(folders[1] / name / "world") for name in names[1]])
        # A table is replaced as a whole.
        table = self.own / "worlds.toml"
        try:
            return names, os.stat(table).st_ino
        except FileNotFoundError:
            return names, 0

    def killed_after(self, changes, start, done):
        """Ends the server after so many changes, or answers False if everything was done before."""
        now, end = self.disk(), time.monotonic() + 30
        seen = 0
        while seen < changes:
            before, now = now, self.disk()
            seen += before != now
            if any(re.search(done, line) for line in self.server.lines[start:]):
                return False
            if time.monotonic() > end:
                raise ValueError(f"neither done nor changed: {now}")
        self.server.kill()
        return True

    def whole(self, unknown=()):
        """Each folder is known, but for those of removed worlds, each known world is open, and each kept one is listed."""
        server = self.server
        now, listed = server.settled(), self.deleted()
        for name, (state, _) in now.items():
            server.expect(state == "Open", f"{name} is not open")
        folders = {path.name for path in server.place(".").iterdir()} | (OWN - set(SPARE))
        server.expect(folders - set(unknown) == set(now) - set(unknown), f"there are the folders {folders}")
        kept = {"#" + path.parent.name for path in (self.own / "deleted").glob("*/world")}
        server.expect(kept == set(listed), f"{kept} are kept, {listed} are listed")
        identities = [identity for name, (_, identity) in now.items() if name not in OWN]
        server.expect(len(set(identities)) == len(identities), "two worlds are the same one")
        self.swept()
        return now


# What is typed, what is told at the end, what other plugins hear, and what has to be there before:
# the worlds, and whether an arena is kept. `mine` is in the region of the arena.
CHAIN = {
    "create": ("create arena normal --generator void", "arena is ready", "created arena", (), False),
    "clone": ("clone arena twin", "twin is there", "cloned twin", ("arena",), False),
    "regen": ("regen arena --seed 5", "arena is new", "regenerated arena", ("arena",), False),
    "delete": ("delete arena", "arena is deleted", "deleted arena", ("arena",), False),
    "delete-now": ("delete arena --now", "arena is deleted for good", "deleted arena", ("arena",), False),
    "restore": ("restore arena", "arena is back", "restored arena", (), True),
    "restore-as": ("restore arena as hall", "hall is back", "restored hall", (), True),
    "exchange": ("restore arena exchange", "arena is back", "(exchanged|restored) arena", ("arena",), True),
    "remove": ("remove arena", "arena is not known", "removed arena", ("arena",), False),
    "import": ("import arena normal", "arena is known now", "imported arena", (), False),
}

# Of these the folder stays in its place although nobody knows the world.
REMOVED = {"remove": ("arena",), "import": ("arena",)}


def prepare(trial, operation):
    """Everything as the operation needs it, and nothing else."""
    server = trial.server
    _, _, _, worlds, is_kept = CHAIN[operation]
    known = set(server.settled())
    if server.place("arena").exists() and "arena" not in known:
        trial.do("import arena normal", "arena is known now")
    for name in set(server.settled()) - OWN:
        trial.do(f"delete {name} --now", "deleted for good")
    if trial.deleted():
        trial.do("purge-deleted *", "Kept worlds that go")
        trial.gone()
    if is_kept:
        trial.make()
        trial.do("delete arena", "arena is deleted")
    if worlds or operation == "import":
        trial.make("other" if is_kept else "mine")
    if operation == "import":
        trial.do("remove arena", "arena is not known")
    trial.swept()


def is_done(operation, now, marks):
    """Whether the worlds are as they are after the operation."""
    mine = marks.get("mine", [])
    return {
        "create": "arena" in now,
        "clone": "twin" in now,
        "regen": mine != ["arena"],
        "delete": "arena" not in now,
        "delete-now": "arena" not in now,
        "restore": "arena" in now,
        "restore-as": "hall" in now,
        "exchange": mine == ["arena"],
        "remove": "arena" not in now,
        "import": "arena" in now,
    }[operation]


def places(operation, now, marks, trial):
    """Where the chunks of the arena may be."""
    mine, expect = marks.get("mine", []), trial.server.expect
    if operation == "clone":
        expect("arena" in mine and set(mine) <= {"arena", "twin"}, f"it is in {mine}")
        expect(("twin" in now) == ("twin" in mine), "the copy is not whole")
    elif operation == "delete-now":
        expect(len(mine) <= 1 and ("arena" in now) == ("arena" in mine), f"it is in {mine}")
    elif operation not in ("create", "remove"):
        expect(len(mine) == 1, f"it is in {mine}")
    if operation == "exchange":
        expect(len(marks["other"]) == 1 and marks["other"] != mine, f"the other one is in {marks}")


def steps(worlds, _player):
    """Each operation, killed after its first change on the disk, after its second one, and so on."""
    trial = Steps(worlds, "crash-steps")
    server, unheard = trial.server, 0
    for operation, (line, done, news, _, _) in CHAIN.items():
        for changes in range(1, 60):
            prepare(trial, operation)
            before, start = len(trial.heard()), len(server.lines)
            server.say(f"worlds {line}")
            if not trial.killed_after(changes, start, done):
                break
            told, left = len(trial.heard()) > before, server.intents()
            server.start()
            now, marks = trial.whole(REMOVED.get(operation, ())), trial.marks()
            places(operation, now, marks, trial)
            after = is_done(operation, now, marks)
            is_heard = any(re.match(f"heard {news} ", one) for one in trial.heard()[before:])
            what = f"{operation}, killed after {changes} changes, left {left}"
            server.expect(is_heard == after, f"{what}: done {after}, heard {is_heard}")
            unheard += after and not told
            report("ok ", f"{what}: done {after}, heard before {told}")
        else:
            raise ValueError(f"{operation} never ends")
        # To its end as well.
        trial.whole(REMOVED.get(operation, ()))
    report("ok ", f"{unheard} times nobody had heard of it before the server was killed")
    server.expect(unheard, "never killed between the end and its event")
    server.stop()


def again(operation):
    """The same with a server that waits for its worlds, and that is killed once more while it starts."""
    line, done, news, _, _ = CHAIN[operation]

    def trial_of(worlds, _player):
        trial = Steps(worlds, f"crash-start-{operation}", "world.wait-for-worlds = true\n")
        server, resumed = trial.server, 0
        for name in SPARE:
            trial.do(f"create {name} normal --generator void", f"{name} is ready")
        for number in range(ROUNDS):
            prepare(trial, operation)
            before, start = len(trial.heard()), len(server.lines)
            server.say(f"worlds {line}")
            # Until there is an intent, and a different number of changes further.
            while not any(name.endswith(".toml") for name in server.intents()):
                if any(re.search(done, one) for one in server.lines[start:]):
                    break
            trial.killed_after(number % 6, start, done)
            if server.process.poll() is None:
                server.kill()
            left, first = server.intents(), len(trial.heard()) > before
            server.start(waits=False)
            end = time.monotonic() + 60
            while server.intents() and time.monotonic() < end:
                pass
            server.kill()
            second = len(trial.heard()) > before
            resumed += bool(left)
            server.start()
            now, marks = trial.whole(REMOVED.get(operation, ())), trial.marks()
            places(operation, now, marks, trial)
            after = is_done(operation, now, marks)
            is_heard = any(re.match(f"heard {news} ", one) for one in trial.heard()[before:])
            what = f"{operation}, killed twice, left {left}, heard after the first {first}, the second {second}"
            server.expect(is_heard == after, f"{what}: done {after}, heard {is_heard}")
            report("ok ", f"{what}: done {after}")
        server.expect(resumed, "nothing was ever left to go on with")
        server.stop()

    return trial_of


NAMES = ("a", "b", "c", "d")
GROUPS = """[groups.default]
worlds = ["overworld", "the_nether", "the_end", "a", "b"]
shares = ["all"]
"""


class Storm(trial_inventories.Inventories):
    """Worlds and players at once. Each new world gets a mark of its own."""

    def __init__(self, worlds, name, program):
        super().__init__(worlds, name, program, {"groups.toml": GROUPS} | QUIET)
        self.kept = Kept.__new__(Kept)
        self.kept.server, self.kept.own = self.server, self.server.folder / "plugins/soulworlds"
        self.number = 0

    def mark_new(self):
        """Marks those that have none."""
        marked = sum(self.kept.marks().values(), [])
        for world in set(self.server.settled()) - OWN - set(marked):
            self.number += 1
            self.kept.mark(world, f"m{self.number}")
            self.server.say(f"execute in minecraft:{world} run gamerule spawn_mobs false")
            self.calm(world)

    def some(self, draw):
        """Something that may be typed, and the marks that may go for good because of it."""
        name, other = draw.sample(NAMES, 2)
        marks = {place: mark for mark, places in self.kept.marks().items() for place in places}
        listed = self.listed
        of = [number for number, world in listed.items() if world == name]
        number = draw.choice(of) if of else "#999"
        line = draw.choices(
            [
                f"create {name} normal --generator flat -f 8,-60,8",
                f"clone {name} {other} -r",
                f"regen {name} --seed 7 -r",
                f"delete {name} -r",
                f"delete {name} --now -r",
                f"restore {number}",
                f"restore {number} as {other}",
                f"restore {number} exchange -r",
                f"unload {name} -r",
                f"load {name}",
                f"purge-deleted {name}",
            ],
            [5, 3, 3, 4, 1, 4, 2, 3, 2, 2, 1],
        )[0]
        gone = set()
        if "--now" in line:
            gone = {marks.get(name)}
        if line.startswith("purge"):
            gone = {"any"}
        return line, gone - {None}


def peaceful(server):
    """A slime that kills somebody between two questions looks like a loss."""
    server.say("difficulty peaceful")
    server.say("kill @e[type=slime]")


def storm(seed):
    def trial_of(worlds, program):
        trial = Storm(worlds, f"-crash-storm-{seed}", program)
        server, draw = trial.server, random.Random(seed)
        for name in NAMES[:3]:
            trial.create(name)
        peaceful(server)
        players = {name: trial.joins(name) for name in ("Anna", "Ben")}
        for name in players:
            trial.goes(name, "overworld", "0 -60 0")
            trial_groups.fill(trial, name)
        trial.goes("Anna", "a", "4 -60 4")
        trial.goes("Anna", "c", "4 -60 4")
        trial.give("Anna", "container.4", "diamond 50")
        everything, _ = trial.everything(list(players))
        server.ask("save-all flush", "Saved the game")
        did = Counter()
        for number in range(ROUNDS):
            trial.mark_new()
            trial.listed = trial.kept.deleted()
            before = trial.kept.marks()
            may_go, copies, lines = set(), 0, []
            for _ in range(draw.randint(1, 5)):
                line, gone = trial.some(draw)
                may_go |= gone
                copies += line.startswith("clone")
                lines.append(line)
            ends = time.monotonic() + draw.choice([0.05, 0.3, 0.8, 1.6]) * draw.random()
            start = len(server.lines)
            for line in lines:
                server.say(f"worlds {line}")
                did[line.split()[0]] += 1
                if draw.random() < 0.5:
                    world = draw.choice([*NAMES, "overworld"])
                    server.say(f"execute in minecraft:{world} run tp {draw.choice(list(players))} 4.0 -60 4.0")
                if draw.random() < 0.15:
                    server.say("save-all")
                time.sleep(draw.random() * 0.1)
            while time.monotonic() < ends:
                name, world = draw.choice(list(players)), draw.choice([*NAMES, "overworld"])
                server.say(f"execute in minecraft:{world} run tp {name} 4.0 -60 4.0")
                time.sleep(0.03)
            server.kill()
            left = server.intents()
            server.start()
            peaceful(server)
            now = server.settled()
            what = f"seed {seed}, {number + 1} times, after {lines}, left {left}"
            marks, listed = trial.kept.marks(), trial.kept.deleted()
            for mark, places in marks.items():
                if len(places) > 1 + copies and len(places) > len(before.get(mark, [])) + copies:
                    raise ValueError(f"{what}: {mark} is in {places}, before in {before.get(mark)}")
            lost = set(before) - set(marks)
            if lost - may_go and "any" not in may_go:
                raise ValueError(f"{what}: lost {lost}; before {before}, now {marks}")
            folders = {path.name for path in server.place(".").iterdir()} | (OWN - set(SPARE))
            server.expect(folders == set(now), f"{what}: folders {folders}")
            kept = {"#" + path.parent.name for path in (trial.kept.own / "deleted").glob("*/world")}
            server.expect(kept == set(listed), f"{what}: {kept} are kept, {listed} are listed")
            identities = [identity for name, (_, identity) in now.items() if name not in OWN]
            server.expect(len(set(identities)) == len(identities), f"{what}: two are the same")
            damaged = [name for name in server.intents() if "damaged" in name]
            server.expect(not damaged, f"{what}: {damaged}")
            wrong = [line for line in server.lines if re.search(r"panicked|cannot be read|went wrong", line)]
            server.expect(not wrong, f"{what}: {wrong[:3]}")
            trial.kept.swept()
            players = {name: Player(program, server, name) for name in players}
            now, owed = trial.everything(list(players))
            if now != everything or owed:
                raise ValueError(f"{what}: more {now - everything}, less {everything - now}")
            report("ok ", f"{what}: {marks}")
        report("ok ", f"seed {seed}: killed {ROUNDS} times, {dict(did)}")
        server.stop()

    return trial_of


def backup(worlds, _player):
    """A backup that begins at any moment of an operation, or the other way round."""
    trial = Kept(worlds, "crash-backup")
    server = trial.server
    server.stop()
    settings = server.folder / "soulshale.toml"
    settings.write_text(settings.read_text().replace('#format = "incremental"', 'format = "zip"'))
    server.start()
    orders = {
        "unload": ("unload arena", "arena is unloaded|arena stays loaded"),
        "delete": ("delete arena", "arena is deleted|arena could not be deleted"),
        "clone": ("clone arena twin", "twin is there|arena could not be copied"),
        "regen": ("regen arena", "arena is new|arena could not be made anew"),
    }
    waits = (-0.1, -0.02, 0, 0.01, 0.03, 0.06, 0.1, 0.2, 0.4)
    for what, (line, done) in orders.items():
        for wait in waits:
            for name in set(server.settled()) - OWN:
                trial.do(f"delete {name} --now", "deleted for good")
            if trial.deleted():
                trial.do("purge-deleted *", "Kept worlds that go")
                trial.gone()
            trial.make()
            start = len(server.lines)
            both = [f"worlds {line}", "soulshale backup"]
            for order in both if wait >= 0 else both[::-1]:
                server.say(order)
                time.sleep(abs(wait))
            answer = server.wait_for(done, 30, start)
            ended = server.wait_for(r"Backup saved to \S+|Skipping a backup|No backup now|[Bb]ackup.*failed", 60, start)
            now, marks = server.settled(), trial.marks()
            trial.swept()
            mine = marks.get("mine", [])
            wanted = 2 if what == "clone" and "twin" in now else 1
            server.expect(len(mine) == wanted, f"{what} {wait}: it is in {marks}")
            if "Skipping" in ended or "No backup now" in ended:
                # The server makes none while a world opens.
                report("ok ", f"{what}, backup {wait} s after: {answer.split(': ')[-1]} / skipped")
                continue
            with zipfile.ZipFile(server.folder / re.search(r"saved to (\S+)", ended)[1]) as file:
                # The world is in it as a whole, or not at all because it had gone already.
                parts = {name for name in file.namelist() if "/arena/" in name}
                server.expect(file.testzip() is None, "the backup is damaged")
            chunks = any("/region/" in name and name.endswith((".mca", ".swr")) for name in parts)
            server.expect(chunks or not parts or what != "unload", f"half a world: {parts}")
            report("ok ", f"{what}, {len(parts)} files, backup {wait} s after: {answer.split(': ')[-1]} / {ended.split(': ')[-1]}")
    server.stop()


TRIALS = {"crash-steps": steps, "crash-backup": backup}
TRIALS |= {f"crash-start-{operation}": again(operation) for operation in CHAIN}
TRIALS |= {f"crash-storm-{seed}": storm(seed) for seed in range(4)}
