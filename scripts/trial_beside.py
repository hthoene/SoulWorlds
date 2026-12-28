"""Other plugins on the same server while worlds rest and while the server is killed: a plugin that
holds chunks, one with money, SoulGuard, SoulPlots and SoulEdit, and a proxy in front of it.

`beside-rest` and `beside-crash` need SOULGUARD, SOULPLOTS and SOULEDIT as `family` does, and
`beside-proxy` the program PROXY, which is soulshale-proxy.
"""

import os
import pathlib
import random
import re
import shutil
import subprocess
import time
from collections import Counter

import trial_outside
import trial_portals
import trial_rest
from server import CACHE, report
from side_by_side import free_port, launched
from trial_kept import QUIET
from trial_travel import Player


ROUNDS = int(os.environ.get("ROUNDS", 8))


class Beside(trial_rest.Rest):
    def neighbour(self, line, pattern="neighbour: "):
        answer = self.server.ask(f"neighbour {line}", pattern).split("neighbour: ")[-1].strip()
        report("ok ", f"neighbour {line}: {answer}")
        return answer


def chunks(worlds, program):
    """A chunk another plugin holds keeps a world loaded that would go, and only so long."""
    trial = Beside(worlds, "-beside-chunks", program)
    server = trial.server
    trial.create("arena")
    trial_outside.neighbour(server)
    trial.goes_after(1, "arena")
    trial.neighbour("hold minecraft:arena", "neighbour holds a chunk")
    start = len(server.lines)
    for _ in range(3):
        trial.stays_open("arena", "it stays while a plugin holds a chunk")
    told = [line for line in server.lines[start:] if "stays loaded although" in line]
    server.expect(len(told) == 1, f"the console was told {told}")
    server.expect("the plugin neighbour" in told[0], f"it does not say who: {told}")
    report("ok ", server.ask("worlds usage", "kept loaded by the plugin neighbour"))
    trial.neighbour("release")
    trial.rests("arena", "and goes once it does not")
    trial.do("load arena", "arena is loaded")
    trial.neighbour("hold minecraft:arena", "neighbour holds a chunk")
    server.do("unload arena", "arena is unloaded|arena stays loaded", 20)
    trial.neighbour("release")
    server.settled()
    server.stop()


def gone(worlds, program):
    """Another plugin unloads a world while its chunks are made for a journey, a spawn, a login and the
    platform of an End. What waits for them ends, and nothing is written."""
    trial = Beside(worlds, "-beside-gone", program)
    server = trial.server
    trial.create("arena")
    server.do("create isle the_end", "isle is ready", 30)
    trial_outside.neighbour(server)
    server.say("difficulty peaceful")
    anna = trial.joins("Anna")
    ends = "is in {0} now|{0} is not loaded|no safe place|could not"
    seen = {}
    for number in range(24):
        world = ("arena", "isle")[number % 2]
        far = 100_000 + 5_000 * number
        lines = [f"worlds tp Anna e:{world}:{far},300,{far} --unsafe", f"worlds setspawn {world}:{far},80,{far}"]
        if number % 4 == 1:
            lines = [f"worlds tp Anna {world}"]
        start = len(server.lines)
        server.say("\n".join(lines))
        time.sleep((number % 6) * 0.02)
        server.say(f"neighbour unload minecraft:{world}")
        line = server.wait_for(f"Anna.*({ends.format(world)})", 25, start)
        seen[line.split("Anna", 1)[1]] = seen.get(line.split("Anna", 1)[1], 0) + 1
        server.settled()
        if server.worlds()[world][0] == "Open":
            # They were there first.
            trial.goes("Anna", "overworld", "0 -60 0")
            server.do(f"unload {world}", f"{world} is unloaded")
        server.do(f"load {world}", f"{world} is loaded")
    report("ok ", f"24 worlds went from under a journey: {seen}")
    server.expect(trial.is_so("in minecraft:overworld if entity @a[name=Anna,distance=0..]"), "Anna is not where she was")
    wrong = [line for line in server.lines if re.search(r"panick|ERROR", line)]
    server.expect(not wrong, f"reported: {wrong[:3]}")
    anna.leave()
    server.stop()


def money(worlds, program):
    """An entry fee and the price of a portal in money: paid once, given back, and not without."""
    trial, anna, ben = trial_portals.begin(worlds, "-beside-money", program, "Anna", "Ben")
    server, do = trial.server, trial.do
    for player in (anna, ben):
        player.leave()
    trial_outside.neighbour(server)
    trial.__class__, trial.program = type("Money", (trial_rest.Boxes, Beside), {}), program
    anna, ben = (Player(program, server, name) for name in ("Anna", "Ben"))
    trial.inside("forceload add -32 -32 63 32", "marked")
    trial.sets("portal-usage.enforce-portal-access false")

    def has(amount, what):
        end = time.monotonic() + 5
        while (now := float(trial.neighbour("money Ben").split()[-1])) != amount:
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}: Ben has {now}, not {amount}")
            time.sleep(0.2)
        report("ok ", f"{what}: Ben has {now}")

    for name, value in (("amount", "30"), ("currency", "@economy"), ("enabled", "true")):
        do(f"modify there set entryfee-{name} {value}", "is now")
    trial.outside(ben)
    server.do("tp Ben there", "Ben: |Ben is in")
    trial.stays("arena", "Ben", "without an economy nobody gets in")
    trial.neighbour("bank Ben 100")
    server.do("tp Ben there", "Ben is in there now")
    has(70, "the fee is taken once")
    trial.outside(ben)
    trial.neighbour("bank Ben 20")
    server.do("tp Ben there", "30 coins")
    trial.stays("arena", "Ben", "who has too little stays")
    has(20, "and keeps it")

    # The portal costs as well.
    trial.neighbour("bank Ben 100")
    trial.moves("gate", "currency @economy")
    trial.moves("gate", "price 5")
    trial.walk(ben)
    trial.comes("there", "Ben", "through a portal with a price")
    has(65, "both are taken, each once")
    # A journey that comes to nothing.
    trial.outside(ben)
    do("modify there set player-limit 0", "is now 0")
    trial.walk(ben)
    trial.stays("arena", "Ben", "nobody gets in")
    has(65, "who does not get in does not pay")
    do("modify there reset player-limit", "player-limit of")

    # Into a world that rests, and one that cannot be opened.
    do("modify there set unload-empty-after 1", "unload-empty-after of")
    server.say("execute in minecraft:there run forceload remove all")
    trial.rests("there", "it goes")
    trial.walk(ben)
    trial.comes("there", "Ben", "and opens for whoever pays")
    has(30, "once more both")
    trial.neighbour("bank Ben 100")
    trial.outside(ben)
    trial.rests("there", "it goes")
    region = server.place("there")
    aside = server.folder / "aside"
    region.rename(aside)
    trial.walk(ben)
    trial.stays("arena", "Ben", "a world that does not come")
    has(100, "costs nothing")
    aside.rename(region)
    for player in (anna, ben):
        player.leave()
    server.stop()


def paid(seed):
    def trial_of(worlds, program):
        """The server killed between a payment and the arrival, or a moment later. Whoever is there has paid
        once, and whoever is not has their money. The bank writes its file at once, or later than SoulWorlds."""
        trial = Beside(worlds, f"-beside-paid-{seed}", program)
        server = trial.server
        trial.create("arena")
        trial.create("there")
        trial_outside.neighbour(server)
        for name, value in (("amount", "30"), ("currency", "@economy"), ("enabled", "true")):
            trial.do(f"modify there set entryfee-{name} {value}", "is now")
        seen = Counter()
        draw = random.Random(seed)
        ben = trial.joins("Ben")
        for number in range(ROUNDS):
            trial.goes("Ben", "arena", "0 -60 0")
            trial.neighbour("books 0")
            trial.neighbour("bank Ben 100")
            delay = (0, 0, 60, 400)[number % 4]
            trial.neighbour(f"books {delay}")
            server.ask("save-all flush", "Saved the game")
            start = len(server.lines)
            server.say("worlds tp Ben there")
            time.sleep(draw.random() ** 2 * (0.3 if number % 3 else 1.5))
            server.kill()
            has_heard = any("Ben is in there now" in line for line in server.lines[start:])
            books = (server.folder / "plugins/neighbour/bank.txt").read_text()
            server.start()
            server.settled()
            time.sleep(0.5)
            ben = trial.joins("Ben")
            is_there = trial.is_so(trial.at("there", "Ben"))
            wanted = 70 if is_there else 100
            end = time.monotonic() + 20
            while (now := float(trial.neighbour("money Ben").split()[-1])) != wanted:
                if time.monotonic() > end:
                    raise ValueError(f"round {number}, books {delay} ms later: there {is_there}, but {now} coins; before the start {books}")
                time.sleep(0.5)
            before = "paid in the file" if " 70" in books else "not paid in the file"
            seen[f"{before}, {'there' if is_there else 'not there'}"] += 1
            open_ones = [line for line in server.lines if re.search("payment|panicked|/ERROR", line)]
            server.expect(not open_ones, f"reported: {open_ones[:3]}")
            report("ok ", f"round {number}: {before}, told of the arrival: {has_heard}, there: {is_there}, {now} coins")
        report("ok ", f"killed {ROUNDS} times: {dict(seen)}")
        ben.leave()
        server.stop()

    return trial_of


def arena_of_all(worlds, name, *more):
    """A server with SoulGuard, SoulPlots and SoulEdit, and a world all three know."""
    server = worlds(trial=name, files={"config.toml": QUIET["config.toml"] + "".join(more)})
    folder = server.folder / "plugins/soulplots"
    folder.mkdir()
    (folder / "config.toml").write_text("op-permissions = true\n[messages]\nrepeat-after-ms = 0\n")
    areas = [trial_outside.AREA.format(world) for world in ("arena", "hall")]
    (folder / "worlds.toml").write_text("".join(areas))
    packages = (os.environ[package] for package in ("SOULGUARD", "SOULPLOTS", "SOULEDIT"))
    trial_outside.beside(server, *packages)
    ours = trial_outside.Family(server)
    server.do("create arena normal --generator void", "arena is ready")
    ours.region("arena", "yard")
    ours.own("arena", 1)
    ours.has("arena", ["yard"], ["1"])
    return ours


def rest(worlds, program):
    """A world of plots goes when it is empty, and nothing of the three is lost or cut short."""
    ours = arena_of_all(worlds, "-beside-rest")
    server = ours.server
    trial = trial_rest.Rest.__new__(trial_rest.Rest)
    trial.server, trial.program = server, program
    # Nobody can stand in a void.
    trial.inside("forceload add 0 0", "force loaded")
    trial.ask("execute in minecraft:arena run fill -2 63 -2 2 63 2 stone", "filled")
    trial.do("setspawn arena:0.5,64,0.5", "spawn")
    trial.inside("forceload remove all", "force loaded|Unmarked|no longer")
    trial.goes_after(1, "arena")
    trial.rests("arena", "a world of plots goes")
    server.expect(ours.owners("arena") == ["1"], "the plots are gone while it is not loaded")
    trial.server.say("defaultgamemode creative")
    anna = trial.joins("Anna")
    server.ask("op Anna", "Made Anna")
    trial.tp("Anna", "arena")
    trial.comes("arena", "Anna", "a visitor gets it back")
    ours.has("arena", ["yard"], ["1"])

    # An edit that is under way when the last one leaves.
    trial.goes("Anna", "arena", "20 100 20")
    server.ask("//world arena", "Commands now work|minecraft:arena")
    for line in ("//pos1 0,100,0", "//pos2 255,140,255"):
        server.say(line)
    start = len(server.lines)
    server.say("//set stone")
    trial.goes("Anna", "overworld", "0 -60 0")
    server.say("worldstrial skip 3600")
    report("ok ", server.wait_for("changed", 60, start))
    trial.rests("arena", "it goes after the edit")
    trial.do("load arena", "arena is loaded")
    trial.inside("forceload add 0 0 255 255", "force loaded")
    time.sleep(3)
    for place in ("0 100 0", "255 140 255", "128 120 200"):
        trial.ask(f"execute in minecraft:arena if block {place} stone", "Test passed")
    server.ask("//world arena", "Commands now work|minecraft:arena")
    ours.edit("//undo")
    trial.ask("execute in minecraft:arena if block 128 120 200 air", "Test passed")
    trial.inside("forceload remove all", "force loaded|Unmarked|no longer")

    # SoulPlots works on a plot.
    start = len(server.lines)
    server.say("plot arena:yard;1;1 clear")
    server.say("worldstrial skip 3600")
    time.sleep(1)
    trial.rests("arena", "it goes after SoulPlots has done its work")
    trial.do("load arena", "arena is loaded")
    ours.has("arena", ["yard"], ["1"])
    trial.rests("arena", "and once more")
    wrong = [line for line in server.lines if re.search("panicked|/ERROR", line)]
    server.expect(not wrong, f"reported: {wrong[:3]}")
    # From the plot's own command into a world that rests.
    start = len(anna.heard)
    anna.process.stdin.write("/plot visit arena:yard;1;1\n")
    anna.process.stdin.flush()
    time.sleep(4)
    report("NOTE", "plot visit into a resting world:", [line for line in anna.heard[start:] if line.startswith("chat")][-3:])
    report("NOTE", "Anna is in arena:", trial.is_so(trial.at("arena", "Anna")))
    anna.leave()
    server.stop()


def crash(worlds, _player):
    """The server killed around the end of an operation: regions and plots follow all the same."""
    ours = arena_of_all(worlds, "-beside-crash")
    server = ours.server

    def killed(line, done, wait):
        """Killed so long after the answer, or before it."""
        end = time.monotonic() + 20
        while "Plots there are being changed" in server.ask(f"worlds {line}", f"{done}|Plots there are being changed", 20):
            if time.monotonic() > end:
                raise ValueError("the plots never rest")
            time.sleep(0.3)
        time.sleep(wait)
        server.kill()
        server.start()
        server.settled()

    for number, wait in enumerate((0, 0, 0.005, 0.02, 0.05, 0.1, 0.3, 1)):
        killed("clone arena twin", "twin is there", wait)
        ours.has("twin", ["yard"], ["1"])
        killed("delete arena", "arena is deleted", wait)
        server.do("create arena normal --generator void", "arena is ready")
        ours.has("arena", [], [])
        ours.region("arena", "fresh")
        ours.own("arena", 2)
        start = len(server.lines)
        server.ask("worlds deleted", "Worlds that can be")
        time.sleep(0.2)
        kept = re.findall(r"#(\d+) arena · ", "\n".join(server.lines[start:]))[0]
        killed(f"restore #{kept} exchange", "arena is back", wait)
        ours.has("arena", ["yard"], ["1"])
        killed("delete twin --now", "twin is deleted for good", wait)
        server.do("create twin normal --generator void", "twin is ready")
        ours.has("twin", [], [])
        server.do("delete twin --now", "twin is deleted for good")
        server.do("purge-deleted *", "Kept worlds that go|No kept")
        report("ok ", f"{number + 1}: killed {wait} s after each of four operations")
    server.stop()


def proxy(worlds, program):
    """A portal that sends somebody to another server behind the same proxy."""
    trial, anna = trial_portals.begin(worlds, "-beside-proxy", program, "Anna")
    server = trial.server
    hub = worlds(trial="-beside-proxy-hub")
    trial.do("p modify gate action-type server", "action-type of gate is now server")
    trial.moves("gate", "action hub")
    trial.sets("portal-usage.enforce-portal-access false")
    port = free_port(CACHE)
    folder = server.folder.parent / "native-beside-proxy-front"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    (folder / "proxy.toml").write_text(
        f'bind = "127.0.0.1:{port}"\nonline-mode = false\nplayer-info-forwarding = "none"\n'
        f'try = ["lobby"]\n[servers]\nlobby = "127.0.0.1:{server.port}"\nhub = "127.0.0.1:{hub.port}"\n'
    )
    front = launched(folder, [pathlib.Path(os.environ["PROXY"]).resolve()], False)
    log = (folder / "console.log").open("w")
    subprocess.Popen(["cat"], stdin=front.stdout, stdout=log)
    time.sleep(2)
    behind = type("Front", (), {"port": port})()
    ben = Player(program, behind, "Ben")
    trial.outside(ben)
    start, before = len(server.lines), len(hub.lines)
    trial.walk(ben)
    report("ok ", hub.wait_for(r"\bBen\b", 10, before))
    report("ok ", server.wait_for("Ben left the game|Ben lost connection|Ben.*(left|dropped|disconnect)", 10, start))
    # Who is there without the proxy stays.
    trial.walk(anna)
    trial.stays("arena", "Anna", "without a proxy one stays")
    front.kill()
    hub.stop()
    server.stop()


TRIALS = {
    "beside-chunks": chunks,
    "beside-gone": gone,
    "beside-money": money,
    **{f"beside-paid-{seed}": paid(seed) for seed in range(4)},
    "beside-rest": rest,
    "beside-crash": crash,
    "beside-proxy": proxy,
}
