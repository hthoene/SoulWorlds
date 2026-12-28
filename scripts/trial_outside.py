"""What other plugins get from SoulWorlds: questions, news, placeholders and worlds of their own.

`outside` has crates/soulworlds/examples/neighbour.rs on the server. `family` has SoulGuard, SoulPlots
and SoulEdit there, whose packages SOULGUARD, SOULPLOTS and SOULEDIT name: their regions, plots and
histories follow the worlds.
"""

import json
import os
import re
import shutil
import subprocess
import time

import trial_groups
from project import ID, ROOT, TARGET
from server import report

MANIFEST = """id = "neighbour"
name = "neighbour"
version = "0.1.0"
api = "1.0"
library = "neighbour"
threading = "concurrent"
description = "Is there for tests."
"""
QUIET = "command.confirm-mode = 'disable_console'\n"


def beside(server, *packages):
    """Starts it once more with other plugins."""
    server.stop()
    plugins = server.folder / "plugins"
    for package in packages:
        shutil.copy(package, plugins)
    server.start()
    server.settled()


def neighbour(server):
    build = f". {ROOT}/scripts/env.sh && cargo build --locked -p {ID} --example neighbour"
    subprocess.run(["bash", "-c", build], check=True)
    folder = TARGET / "neighbour"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "plugin.toml").write_text(MANIFEST)
    library = TARGET / "debug/examples/libneighbour.so"
    server.stop()
    place = server.folder / "plugins/neighbour"
    place.mkdir(exist_ok=True)
    (place / "plugin.toml").write_text(MANIFEST)
    shutil.copy(library, place)
    server.start()
    server.settled()


class Heard:
    """What the neighbour hears of something that is typed."""

    def __init__(self, server):
        self.server = server

    def of(self, line, answer, *patterns):
        # A world that was unloaded for something comes back a moment after its end.
        self.server.settled()
        start = len(self.server.lines)
        self.server.do(line, answer)
        for pattern in patterns:
            report("ok ", self.server.wait_for(pattern, 5, start))

    def ask(self, line, pattern="neighbour: "):
        answer = self.server.ask(f"neighbour {line}", pattern).split("neighbour: ")[1].strip()
        report("ok ", f"neighbour {line}: {answer}")
        return answer


def outside(worlds, _player):
    server = worlds(trial="-outside", files={"config.toml": QUIET})
    neighbour(server)
    heard = Heard(server)
    expect = server.expect
    server.do("generators", "plugin:nearby · of the plugin neighbour")
    server.do("generators", "plugin:nearby:islands · of the plugin neighbour")
    heard.of("create arena normal --generator void", "arena is ready", "asked create arena from nothing", "heard created arena Some.* loaded true")
    heard.of("unload arena", "arena is unloaded", "asked unload arena", "heard unloaded arena Some.* loaded false")
    heard.of("load arena", "arena is loaded", "asked load arena", "heard loaded arena Some.* loaded true")
    heard.of("clone arena twin", "twin is there", "asked clone twin from arena", "heard cloned twin Some.* from arena Some")
    heard.of("regen arena", "arena is new", "asked regenerate arena", "heard regenerated arena Some.* kept Some")
    heard.of("delete arena", "arena is deleted", "asked delete arena", "heard deleted arena Some.* loaded false .*kept Some.* last false")
    # The first one kept is the state before it was made anew.
    heard.of("restore #2 as hall", "hall is back", "asked restore hall from arena", "heard restored hall Some.* from arena Some.* back Some.2.")
    heard.of("delete twin --now", "twin is deleted for good", "heard deleted twin .*kept None.* last true")
    heard.of("modify hall set pvp false", "pvp of hall is now", "asked property hall", 'heard pvp of hall: Some."true". Some."false"')

    # A refusal with its reason, and nothing has happened.
    heard.ask("refuse delete hall")
    heard.of("delete hall", "neighbour does not allow it: A match is on")
    expect(server.settled()["hall"][0] == "Open", "it is gone")
    heard.ask("refuse property hall")
    heard.of("modify hall set pvp true", "neighbour does not allow it: A match is on")
    heard.ask("refuse nothing")

    # Silence is consent, after five seconds.
    heard.ask("sleep 7000")
    began = time.monotonic()
    heard.of("unload hall", "Other plugins have not said within 5 seconds")
    server.wait_for("hall is unloaded", 3)
    took = time.monotonic() - began
    expect(4.5 < took < 7, f"it took {took:.1f} s")
    longest = float(server.ask("worldstrial ticks", r"longest tick").split("tick ")[1].split(" ")[0])
    report("ok ", f"meanwhile the longest tick had {longest} ms")
    expect(longest < 1000, "a listener has held up a tick")
    time.sleep(3)
    heard.ask("sleep 0")
    heard.of("load hall", "hall is loaded")

    # Placeholders, with the names of the original as well.
    for text, wanted in (
        ("%soulworlds_pvp_hall%", "false"),
        ("%multiverse-core_environment_hall%", "normal"),
        ("%soulworlds_isloaded_hall% %soulworlds_playercount_hall%", "true 0"),
        ("%soulworlds_nonsense%", "%soulworlds_nonsense%"),
    ):
        got = heard.ask(f"read nobody {text}")
        expect(got == wanted, f"{text} is {got}")
    server.do("config api.placeholders false", "is now false")
    expect(heard.ask("read nobody %soulworlds_pvp_hall%").startswith("%"), "they are still answered")

    # A world of the neighbour's own is not taken in, and stays alone.
    heard.ask("create round_1")
    server.wait_for("neighbour looks after these worlds itself: round_", 0.1)
    time.sleep(1)
    expect("round_1" not in server.settled(), "it was taken in")
    server.do("import round_1 normal", "round_1 belongs to neighbour")
    server.stop()


def visitor(worlds, program):
    """What is told of a player: a journey, and other things to carry."""
    trial = trial_groups.begin(worlds, "-outside-visitor", program)
    neighbour(trial.server)
    heard = Heard(trial.server)
    trial.joins("Anna")
    trial.give("Anna", "container.0", "diamond 5")
    start = len(trial.server.lines)
    trial.goes("Anna", "arena", "4 -60 4")
    report("ok ", trial.server.wait_for(r'heard inventory of \["arenas"\] in arena', 5, start))
    heard.of("tp Anna overworld", r"heard travel from arena to \S+ through nothing", r'heard inventory of \["default"\]')
    # A journey that is refused, with the reason.
    heard.ask("refuse travel arena")
    trial.server.do("tp Anna arena", "neighbour does not allow it: A match is on")
    trial.server.stop()


OWNER = "00000000-0000-0000-0000-00000000000"
AREA = """[worlds."{}:yard"]
plot = {{ size = 40, height = 62 }}
road = {{ width = 4, height = 62 }}
wall.height = 62
generator = {{ type = "partial", min = "1;1", max = "2;2" }}
"""


class Family:
    """What our other plugins know of a world."""

    def __init__(self, server):
        self.server = server
        self.ask = server.ask
        self.plots = server.folder / "plugins/soulplots"

    def region(self, world, name):
        report("ok ", self.ask(f"rg define -w {world} -b 0,0,0,9,9,9 {name}", f"{name} is a region now"))

    def own(self, world, number):
        self.ask(f"plot {world}:yard;1;1 setowner {OWNER}{number}", "owner|belongs", 20)

    def owners(self, world):
        line = self.ask("plot database export", r"exports/\S+\.json", 20)
        file = self.plots / re.search(r"exports/\S+\.json", line)[0]
        plots = json.loads(file.read_text())["plots"]
        return sorted(plot["owner"][-1] for name, plot in plots.items() if name.startswith(f"{world}:yard;"))

    def has_region(self, world, name):
        return "no region" not in self.ask(f"rg info -w {world} {name}", rf"(?i)region.*{name}|{name}.*region").lower()

    def has(self, world, regions, owners):
        """They follow in the background, so not all of it is there at once."""
        self.server.settled()
        end = time.monotonic() + 8
        while True:
            found = [name for name in ("yard", "fresh") if self.has_region(world, name)], self.owners(world)
            if found == (regions, owners):
                break
            if time.monotonic() > end:
                raise ValueError(f"{world}: {found} in place of {(regions, owners)}")
            time.sleep(0.2)
        report("ok ", f"{world} has the regions {regions} and plots of {owners}")

    def edit(self, line, answer="blocks? (was|were)? ?changed|changed"):
        report("ok ", self.ask(line, answer, 30))


def family(worlds, _player):
    server = worlds(trial="-family", files={"config.toml": QUIET})
    folder = server.folder / "plugins/soulplots"
    folder.mkdir()
    (folder / "config.toml").write_text('op-permissions = true\n[messages]\nrepeat-after-ms = 0\n')
    (folder / "worlds.toml").write_text(AREA.format("arena") + AREA.format("hall"))
    beside(server, *(os.environ[name] for name in ("SOULGUARD", "SOULPLOTS", "SOULEDIT")))
    ours = Family(server)

    def do(line, answer):
        """SoulPlots refuses for a moment, while the wall of a plot gets the look of an owned one."""
        busy = "Plots there are being changed"
        end = time.monotonic() + 20
        while busy in (told := server.ask(f"worlds {line}", f"(?i){answer}|{busy}", 15)):
            if time.monotonic() > end:
                raise ValueError("the plots never rest")
            time.sleep(0.3)
        report("ok ", told)

    do("create arena normal --generator void", "arena is ready")
    ours.region("arena", "yard")
    ours.own("arena", 1)
    ours.has("arena", ["yard"], ["1"])
    do("generators", "plugin:soulplots · of the plugin soulplots")

    # What would harm plots is refused, with the reason.
    do("regen arena", "soulplots does not allow it: 1 plots? there ha(s an owner|ve owners)")
    server.expect(server.settled()["arena"][0] == "Open", "it is gone")

    # A copy has the same; SoulPlots knew no area there.
    do("clone arena twin", "twin is there")
    ours.has("twin", ["yard"], ["1"])
    ours.has("arena", ["yard"], ["1"])

    # Deleted on purpose, although both keep everything by the name of a world: a new one has nothing.
    do("delete arena", "arena is deleted")
    do("create arena normal --generator void", "arena is ready")
    ours.has("arena", [], [])
    ours.region("arena", "fresh")
    ours.own("arena", 2)
    # Under another name, over a restart.
    server.stop()
    server.start()
    ours.has("arena", ["fresh"], ["2"])
    do("restore #1 as hall", "hall is back")
    ours.has("hall", ["yard"], ["1"])
    ours.has("arena", ["fresh"], ["2"])

    # In exchange, and back.
    do("delete twin", "twin is deleted")
    do("create twin normal --generator void", "twin is ready")
    ours.region("twin", "fresh")
    ours.own("twin", 3)
    do("restore #2 exchange", "twin is back")
    ours.has("twin", ["yard"], ["1"])
    do("restore #3 exchange", "twin is back")
    ours.has("twin", ["fresh"], ["3"])

    # New ground: regions stay, and what was edited does not come into it.
    do("create bare normal --generator void", "bare is ready")
    ours.region("bare", "yard")

    def enter():
        server.settled()
        server.ask("execute in minecraft:bare run forceload add 0 0", "force|marked", 20)
        server.ask("//world bare", "Commands now work|minecraft:bare")

    enter()
    for line in ("//pos1 0,100,0", "//pos2 7,103,7", "//placement pos1"):
        server.say(line)
    ours.edit("//set stone")
    do("regen bare", "bare is new")
    enter()
    ours.edit("//undo", "made in another world")
    server.expect(ours.has_region("bare", "yard"), "the region is gone")
    start = len(server.lines)
    ours.ask("worlds deleted", "Worlds that can be")
    time.sleep(0.2)
    numbers = re.findall(r"#(\d+) bare · ", "\n".join(server.lines[start:]))
    do(f"restore #{numbers[0]} exchange", "bare is back")
    enter()
    ours.edit("//undo")
    server.ask("execute in minecraft:bare if block 3 100 3 air", "Test passed")
    # What was deleted is not made anew at the next start.
    server.stop()
    server.start()
    worlds_now = server.settled()
    server.expect({"arena", "hall", "twin", "bare"} <= set(worlds_now), "one is missing")
    server.stop()


def follow(worlds, _player):
    """SoulWorlds waits for a plugin that follows in the background, also over a crash, and not for ever."""
    server = worlds(trial="-outside-follow", files={"config.toml": QUIET})
    neighbour(server)
    heard = Heard(server)
    file = next((server.folder / "plugins/neighbour").glob("**/heard.txt"), None)

    def noted(what):
        nonlocal file
        file = file or next((server.folder / "plugins/neighbour").glob("**/heard.txt"), None)
        return [line for line in file.read_text().splitlines() if line.startswith(what)] if file else []

    heard.of("create arena normal --generator void", "arena is ready")
    heard.ask("follow 2000")
    began = time.monotonic()
    heard.of("clone arena twin", "twin is there")
    took = time.monotonic() - began
    server.expect(took > 1.9, f"it was there after {took:.1f} s")
    server.expect(len(noted("followed cloned twin")) == 1, "it was there before the plugin had followed")

    # Killed while the plugin follows: it hears the same again.
    server.settled()
    server.say("worlds clone arena other")
    server.wait_for("heard cloned other", 20)
    server.kill()
    server.expect(not noted("followed cloned other"), "killed too late")
    server.start()
    server.settled()
    server.expect(len(noted("heard cloned other")) == 2, "it was not told again")

    heard.ask("follow never")
    began = time.monotonic()
    server.say("worlds delete twin")
    server.wait_for("After 30 seconds these plugins have not followed .* twin: neighbour", 40)
    server.wait_for("twin is deleted", 5)
    took = time.monotonic() - began
    server.expect(29 < took < 40, f"it took {took:.1f} s")
    report("ok ", f"it goes on after {took:.1f} s")
    longest = heard.ask("ticks")
    server.expect(float(longest.split()[2]) < 1000, "a tick has waited")
    server.stop()


TRIALS = {"outside-follow": follow, "outside": outside, "outside-visitor": visitor, "family": family}
