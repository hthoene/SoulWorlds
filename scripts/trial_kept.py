"""Worlds that are copied, made anew, deleted and brought back, and each of these cut off by killing
the server: whatever happens, each folder is in exactly one place and nothing kept is lost."""

import os
import re
import time

import trial_rules
from project import ID
from server import report

QUIET = {"config.toml": "command.confirm-mode = 'disable_console'\n"}


class Kept:
    """A server with an arena that can be told from every other."""

    def __init__(self, worlds, name, files=None):
        self.server = worlds(trial=f"-{name}", files=QUIET | (files or {}))
        self.own = self.server.folder / "plugins" / ID

    def do(self, line, pattern):
        """The seconds until it was done."""
        began = time.monotonic()
        self.server.do(line, pattern)
        return time.monotonic() - began

    def make(self, mark="mine", world="arena", kind="normal"):
        self.do(f"create {world} {kind}", f"{world} is ready")
        self.mark(world, mark)

    def mark(self, world, text):
        """Beside the chunks, so where it is the chunks are."""
        region = self.server.place(world) / "region"
        region.mkdir(exist_ok=True)
        (region / "mark.txt").write_text(text)

    def marks(self):
        """Where the marks are: by the text in them, the worlds and the numbers of the kept ones."""
        found = {}
        places = {path.parent.parent.name: path for path in self.server.place(".").glob("*/region/mark.txt")}
        kept = (self.own / "deleted").glob("*/world/region/mark.txt")
        places |= {"#" + path.parent.parent.parent.name: path for path in kept}
        for place, path in sorted(places.items()):
            found.setdefault(path.read_text(), []).append(place)
        return found

    def deleted(self):
        """The numbers `deleted` lists, with their names."""
        start = len(self.server.lines)
        self.server.say("worlds deleted")
        self.server.wait_for("Worlds that can be|No world is kept", 10, start)
        time.sleep(0.2)
        return dict(re.findall(r"(#\d+) (\S+) · ", "\n".join(self.server.lines[start:])))

    def expect_marks(self, wanted, why):
        self.server.expect(self.marks() == wanted, f"{why}: {self.marks()}, not {wanted}")
        report("ok ", f"{why}: {wanted}")

    def gone(self):
        """No world is kept any more, and nothing is left of those that were."""
        for _ in range(100):
            if not self.deleted():
                return self.swept()
            time.sleep(0.1)
        raise ValueError(f"never gone: {self.deleted()}")

    def swept(self):
        """Nothing is left of copies and of what is to go."""
        work = self.own / "work"
        for _ in range(100):
            left = [path.name for path in work.glob("*-*")] if work.exists() else []
            if not left:
                return
            time.sleep(0.1)
        raise ValueError(f"never deleted: {left}")

    def rule(self, world, value=None):
        line = f"execute in minecraft:{world} run gamerule keep_inventory" + (f" {value}" if value else "")
        return re.search("true|false", self.server.ask(line, "keep_inventory.*(true|false)"))[0]


def kept(worlds, _player):
    trial = Kept(worlds, "kept")
    server = trial.server
    trial.make()
    trial.rule("arena", "true")
    trial.do("worldborder set 200 arena", "arena")
    identity = server.settled()["arena"][1]

    # The same name again and again, each time an empty world.
    for number, kind in enumerate(["nether", "normal", "the_end"] * 3, 1):
        trial.do("delete arena", "arena is deleted")
        trial.do(f"create Arena {kind}", "Arena is ready")
        server.expect("arena" not in sum(trial.marks().values(), []), "a new world has old chunks")
        server.expect(trial.rule("arena") == "false", "a new world has old rules")
        trial.mark("arena", str(number))
    trial.expect_marks({"mine": ["#1"]} | {str(n): [f"#{n + 1}"] for n in range(1, 9)} | {"9": ["arena"]}, "all are kept")
    server.expect(len(trial.deleted()) == 9, "not all are listed")

    # One comes back, under another name or in exchange, also after a restart.
    server.stop()
    server.start()
    server.settled()
    server.expect(len(trial.deleted()) == 9, "a restart loses some")
    trial.do("restore arena", "Several kept worlds")
    trial.do("restore #1", "There is a world Arena now|There is a world arena now")
    trial.do("restore #1 exchange", "arena is back")
    worlds_now = server.settled()
    server.expect(worlds_now["arena"] == ("Open", identity), "another world than before")
    server.expect(trial.rule("arena") == "true", "its rules are lost")
    server.expect(trial.marks()["mine"] == ["arena"] and trial.marks()["9"] == ["#10"], "not exchanged")
    trial.do("restore #3 as second", "second is back")
    server.expect(server.settled()["second"][0] == "Open", "second is not loaded")
    trial.do("purge-deleted arena", "Kept worlds that go for good: 8")
    trial.gone()
    server.expect(set(trial.marks()) == {"mine", "2"}, f"not gone: {trial.marks()}")
    trial.do("delete second --now", "second is deleted for good")
    trial.expect_marks({"mine": ["arena"]}, "one is left")

    # Made anew it stays the same one.
    spawn = server.ask("worldstrial rules", "rules of minecraft:arena").split("border")[1]
    trial.do("regen arena", "arena is new")
    worlds_now = server.settled()
    server.expect(worlds_now["arena"] == ("Open", identity), "made anew, it is another one")
    server.expect(trial.rule("arena") == "true", "rules are lost")
    again = server.ask("worldstrial rules", "rules of minecraft:arena").split("border")[1]
    server.expect(spawn == again, f"the border was {spawn} and is {again}")
    trial.expect_marks({"mine": ["#11"]}, "the old state is kept")
    trial.do("regen arena --seed 42 --reset-gamerules --reset-world-border", "arena is new")
    server.expect(server.settled()["arena"] == ("Open", identity), "with another seed it is another one")
    server.expect(trial.rule("arena") == "false", "rules are not reset")
    trial.do("restore #11 as old", "old is back")
    worlds_now = server.settled()
    server.expect(worlds_now["old"][1] not in (identity, "0" * 32), "two worlds are the same one")

    # A copy.
    trial.do("clone old twin", "twin is there")
    worlds_now = server.settled()
    server.expect(worlds_now["old"][0] == worlds_now["twin"][0] == "Open", "not both are open")
    server.expect(worlds_now["old"][1] != worlds_now["twin"][1], "the copy is taken for its original")
    server.expect(trial.rule("twin") == "true", "the copy lacks its rules")
    trial.do("unload old", "old is unloaded")
    trial.do("clone old third --reset-gamerules", "third is there")
    server.expect(trial.rule("third") == "false", "the copy has rules")
    server.expect(server.settled()["old"][0] == "Unloaded", "old was loaded")
    trial.expect_marks({"mine": ["old", "third", "twin"]}, "copied")
    before = server.settled()
    server.stop()
    server.start()
    server.settled()
    server.expect(server.settled() == before | {"old": ("Open", before["old"][1])}, f"not as before: {before}")

    # Nothing is kept if somebody wants it so, from this moment on.
    trial.do("config deleted-worlds.keep-for 0", "deleted-worlds.keep-for is now 0")
    server.wait_for(r"arena \(#12\) is gone for good", 10)
    trial.do("delete third", "third is deleted for good")
    trial.do("regen twin", "twin is new")
    trial.gone()
    trial.expect_marks({"mine": ["old"]}, "nothing is kept")
    server.stop()


def people(worlds, player):
    """Who is in a world is asked for first, and those who are sent out come back."""
    trial = trial_rules.begin(worlds, "-kept-people", {"config.toml": ""})
    server = trial.server
    anna = trial_rules.Player(player, server, "Anna")
    trial_rules.come(trial, "Anna")
    trial.do("delete arena", "There are players in arena: Anna")
    trial.do("clone arena twin", "There are players in arena: Anna")
    server.say("execute in minecraft:arena run tp Anna 20.5 -60 20.5")
    trial.becomes("if entity @a[name=Anna,x=20,y=-60,z=20,distance=..2]", "Anna has gone a step")
    trial.do("clone arena twin -r", "twin is there")
    # It is loaded again right after that.
    while server.settled()["arena"][0] != "Open":
        time.sleep(0.1)
    trial.becomes("if entity @a[name=Anna,x=20,y=-60,z=20,distance=..2]", "Anna is where they were")

    def agree(line, pattern):
        asked = server.ask(f"worlds {line}", r"confirm (\d+) within")
        report("ok ", server.lines[-2])
        trial.do(f"confirm {re.search(r'confirm (\d+)', asked)[1]}", pattern)

    agree("regen arena -r", "arena is new")
    trial.becomes("if entity @a[name=Anna,x=8,y=-60,z=8,distance=..12]", "Anna is at the spawn of the new one")
    server.ask("worlds delete arena -r", r"confirm (\d+) within")
    counted = [line for line in server.lines[-4:] if "Delete arena" in line][0]
    server.expect(re.search(r"takes [\d.]+ .B. Players .* there: 1", counted), f"not counted: {counted}")
    trial.do("confirm 5", "confirm|number|agree")
    agree("delete arena -r", "arena is deleted")
    line = "execute in minecraft:overworld if entity @a[name=Anna,distance=0..]"
    server.expect("passed" in server.ask(line, r"Test (passed|failed)"), "Anna is not in the main world")
    agree("delete twin --now", "twin is deleted for good")
    anna.leave()
    server.stop()


def refused(worlds, _player):
    """What cannot be done leaves everything as it was."""
    trial = Kept(worlds, "kept-refused")
    server = trial.server
    trial.make()
    before = server.settled()
    trial.do("delete overworld", "can be neither deleted")
    trial.do("clone overworld spare", "cannot be copied")
    trial.do("clone arena the_nether", "There is a world")
    trial.do("restore #1", "No kept world")
    # A folder that cannot be renamed.
    deleted = trial.own / "deleted"
    trial.do("delete arena", "arena is deleted")
    trial.do("restore #1", "arena is back")
    dimensions = server.place(".")
    if os.geteuid():
        dimensions.chmod(0o555)
        trial.do("delete arena", "arena could not be deleted")
        dimensions.chmod(0o755)
        server.expect(server.settled() == before, "not as before a rename that failed")
        # One that cannot be written.
        deleted.chmod(0o555)
        trial.do("regen arena", "arena could not be made anew")
        deleted.chmod(0o755)
        server.expect(server.settled() == before, "not as before a file that could not be written")
    # A folder with another world inside goes nowhere.
    (server.place("arena") / "inner").mkdir()
    (server.place("arena") / "inner" / "level.dat").write_text("")
    trial.do("delete arena", "holds another world as well")
    (server.place("arena") / "inner" / "level.dat").unlink()
    trial.expect_marks({"mine": ["arena"]}, "nothing has changed")
    # A world that does not come up again: its generator is missing by now.
    server.stop()
    table = trial.own / "worlds.toml"
    text = table.read_text()
    table.write_text(text.replace("[worlds.arena]", "[worlds.arena]\ngenerator = 'nobody:nothing'"))
    server.start()
    server.settled()
    server.expect("generator" in table.read_text(), "no generator")
    state = server.settled()
    trial.do("regen arena --seed 3", "arena could not be made anew")
    server.expect(server.settled() == state, f"not as before: {state}")
    trial.expect_marks({"mine": ["arena"]}, "the old one is back")
    trial.swept()
    # What nobody can read any more stays and can be brought back.
    server.stop()
    table.write_text(text)
    server.start()
    server.settled()
    trial.do("delete arena", "arena is deleted")
    server.stop()
    record = next(deleted.glob("*/kept.toml"))
    record.write_text("what?")
    server.start()
    server.settled()
    report("ok ", server.wait_for("cannot be read. It stays until", 10))
    number = record.parent.name
    trial.do("deleted", f"#{number} kept-{number} .*nothing more is known")
    trial.do(f"restore #{number} as arena", "arena is back")
    trial.expect_marks({"mine": ["arena"]}, "it is back without its record")
    server.stop()


TRIALS = {"kept": kept, "kept-people": people, "kept-refused": refused}


def ready(trial, operation):
    """Everything as the operation needs it. Whatever the last round has left is cleared away."""
    server = trial.server
    if trial.deleted() and "mine" in trial.marks():
        where = trial.marks()["mine"]
        if "arena" in server.settled() and "arena" not in where:
            trial.do("delete arena --now", "arena is deleted for good")
        if "arena" not in where:
            trial.do(f"restore {where[0]} as arena", "arena is back")
    if trial.deleted():
        trial.do("purge-deleted *", "Kept worlds that go")
        trial.gone()
    for world in ("twin", "arena"):
        if world in server.settled() and world not in trial.marks().get("mine", []) or world == "twin" and world in server.settled():
            trial.do(f"delete {world} --now", "deleted for good")
    if "arena" not in server.settled():
        trial.make()
    if operation in ("restore", "exchange", "purge-deleted"):
        trial.do("delete arena", "arena is deleted")
        if operation == "exchange":
            trial.make("other")
    trial.swept()


CUTS = {
    "clone": ("clone arena twin", "twin is there"),
    "regen": ("regen arena --seed 5", "arena is new"),
    "delete": ("delete arena", "arena is deleted"),
    "restore": ("restore arena", "arena is back"),
    "exchange": ("restore arena exchange", "arena is back"),
    "purge-deleted": ("purge-deleted *", "is gone for good"),
}


def cut(worlds, operation, rounds):
    """Kills the server a moment after an operation has begun, a little later each time."""
    trial = Kept(worlds, f"cut-{operation}")
    server = trial.server
    line, done = CUTS[operation]
    took, identity = 0, None
    for number in range(rounds + 2):
        ready(trial, operation)
        worlds_now = server.settled()
        identity = worlds_now.get("arena", (0, identity))[1] if operation in ("clone", "regen", "delete") else None
        if number < 2:
            took = trial.do(line, done)
            when = None
        else:
            began = time.monotonic()
            server.say(f"worlds {line}")
            if number % 2 and operation != "purge-deleted":
                when = "in the midst of its files"
                while not server.intents() and time.monotonic() < began + took + 1:
                    pass
            else:
                share = (number - 2) / max(rounds - 1, 1)
                when = f"after {share:.0%} of {took:.2f} s"
                time.sleep(took * share)
            server.kill()
            left = server.intents()
            server.start()
        worlds_now, marks, listed = server.settled(), trial.marks(), trial.deleted()
        where = marks.get("mine", [])
        for name, state in worlds_now.items():
            server.expect(state[0] == "Open", f"{name} is not open")
            server.expect(server.place(name).exists() or name in ("overworld", "the_nether", "the_end"), f"{name} has no folder")
        folders = {path.name for path in server.place(".").iterdir()} - {"overworld", "the_nether", "the_end"}
        server.expect(folders <= set(worlds_now), f"folders nobody knows: {folders}")
        kept_now = {"#" + path.parent.name for path in (trial.own / "deleted").glob("*/world")}
        server.expect(kept_now == set(listed), f"{kept_now} are kept, {listed} are listed")
        if operation == "clone":
            server.expect("arena" in where and set(where) <= {"arena", "twin"}, f"it is in {where}")
            server.expect(("twin" in worlds_now) == ("twin" in where), "the copy is not whole")
            server.expect(worlds_now["arena"][1] == identity, "the original has changed")
        elif operation == "purge-deleted":
            server.expect(len(where) <= 1 and "arena" not in where, f"it is in {where}")
        else:
            server.expect(len(where) == 1, f"it is in {where}")
        if operation in ("regen", "exchange"):
            server.expect("arena" in worlds_now, "there is no arena")
        if operation == "regen":
            server.expect(worlds_now["arena"][1] == identity, "another world than before")
        if operation == "exchange":
            server.expect(len(marks["other"]) == 1 and marks["other"] != where, f"the other one is in {marks}")
        trial.swept()
        if when:
            report("ok ", f"{operation} cut off {when}, left {left}: {marks}")
    server.stop()
