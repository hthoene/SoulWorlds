"""What is set for a world holds there: for its players, its beings, its weather and its size."""

import hashlib
import shutil
import time
import uuid

from server import report
from trial_travel import Player

ARENA = "minecraft:arena"
SECONDS = 8


class Trial:
    """Worlds with a flat arena, and what is asked about it."""

    def __init__(self, worlds, name, files=None):
        self.server = worlds(trial=name, files=files or {})

    def ask(self, line, pattern):
        report("ok ", self.server.ask(line, pattern))

    def do(self, line, pattern):
        self.server.do(line, pattern)

    def inside(self, line, pattern=None):
        """A command of the game in the arena."""
        line = f"execute in {ARENA} run {line}"
        return self.server.ask(line, pattern) if pattern else self.server.say(line)

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute in {ARENA} {condition}", r"Test (passed|failed)")

    def becomes(self, condition, what):
        end = time.monotonic() + SECONDS
        while not self.is_so(condition):
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}")
            time.sleep(0.05)
        report("ok ", what)

    def stays(self, condition, what, seconds=0.7):
        time.sleep(seconds)
        if not self.is_so(condition):
            raise ValueError(f"not so: {what}")
        report("ok ", what)

    def has(self, name, data, what):
        self.becomes(f"if entity @a[name={name},nbt={{{data}}}]", what)

    def rules(self, world, **wanted):
        """What the server has for a world."""
        end = time.monotonic() + SECONDS
        while True:
            line = self.server.ask("worldstrial rules", f"rules of minecraft:{world}:")
            words = line.split(f"minecraft:{world}: ")[1].split()
            found = {key: float(value) for key, value in zip(words[::2], words[1::2])}
            if all(found[key] == value for key, value in wanted.items()):
                return report("ok ", f"{world}: {wanted}")
            if time.monotonic() > end:
                raise ValueError(f"{world} has {found}, not {wanted}")
            time.sleep(0.1)

    def modify(self, name, value):
        self.do(f"modify arena set {name} {value}", f"{name} of arena is now {value}")


def begin(worlds, name, files=None):
    trial = Trial(worlds, name, files)
    trial.do("create arena normal --generator flat -f 8,-60,8", "arena is ready")
    trial.inside("forceload add -32 -32 32 32", "force loaded")
    return trial


def come(trial, *names):
    for name in names:
        trial.do(f"tp {name} e:arena:8,-60,8", f"{name} is in arena")


def rules(worlds, program):
    trial = begin(worlds, "-rules")
    server = trial.server
    trial.do("debug", "All handlers rest")

    # The world itself, at once and only there.
    trial.rules("overworld", difficulty=1)
    for name, value in {"difficulty": "hard", "view-distance": "5", "simulation-distance": "4"}.items():
        trial.modify(name, value)
    trial.rules("arena", view=5, simulation=4, difficulty=3)
    trial.rules("overworld", difficulty=1)
    trial.inside("weather rain")
    trial.rules("arena", weather=1)
    trial.modify("allow-weather", "false")
    trial.rules("arena", weather=0)
    trial.inside("weather thunder")
    time.sleep(0.3)
    trial.rules("arena", weather=0)
    trial.do("gamerule set keepInventory true arena", "keep_inventory in arena is now true")
    trial.do("gamerule list arena --filter keep_inv", "keep_inventory: true")
    trial.do("gamerule list overworld --filter keep_inv", "keep_inventory: false")
    trial.do("gamerule set random_tick_speed -1 arena", "must be a whole number from 0")
    trial.do("gamerule reset doMobSpawning *", "spawn_mobs in .*arena.* is now true")
    trial.do("worldborder set 200 arena", "The border of arena is 200 blocks wide")
    trial.do("worldborder center 8 8 arena", "centre at 8, 8")
    trial.do("worldborder add 100 1000s arena", "300 blocks wide in 1000 seconds")
    trial.do("worldborder set 200 arena", "The border of arena is 200 blocks wide")
    trial.do("worldborder warning time 20s arena", "20 seconds before")
    trial.do("worldborder get arena", "Width: 200 blocks")
    trial.rules("arena", border=200)
    trial.do("meta modify arena set team red and blue", "team of arena is now")

    # Whoever comes, and whoever is there.
    server.say("defaultgamemode survival")
    anna, ben = Player(program, server, "Anna"), Player(program, server, "Ben")
    server.ask("op Ben", "Made Ben")
    server.say("gamemode survival @a")
    trial.modify("gamemode", "creative")
    come(trial, "Anna", "Ben")
    trial.has("Anna", "playerGameType:1", "Anna gets creative mode")
    trial.has("Ben", "playerGameType:0", "Ben may keep survival mode")
    trial.has("Ben", "abilities:{mayfly:0b}", "but Ben does not fly")
    trial.modify("gamemode", "adventure")
    trial.has("Anna", "playerGameType:2", "Anna gets adventure mode at once")
    trial.modify("allow-flight", "true")
    trial.has("Anna", "abilities:{mayfly:1b}", "Anna may fly in it")
    server.say("worlds tp Anna overworld")
    time.sleep(1.2)
    come(trial, "Anna")
    trial.has("Anna", "abilities:{mayfly:1b},playerGameType:2", "and again after coming back")
    trial.modify("gamemode", "survival")
    trial.has("Anna", "abilities:{mayfly:1b},playerGameType:0", "a new mode takes no flight away")
    trial.modify("allow-flight", "false")
    trial.has("Anna", "abilities:{mayfly:0b}", "Anna flies no more")

    # Fighting, hunger and healing.
    server.say("effect give @a saturation 1 5")
    trial.inside("tp Anna 8 -60 8")
    trial.inside("tp Ben 9 -60 8")
    ben_id = number(anna, "Ben")
    trial.modify("pvp", "false")
    send(anna, f"hit {ben_id}")
    trial.stays("if entity @a[name=Ben,nbt={Health:20.0f}]", "Ben is not hurt")
    trial.modify("pvp", "true")
    send(anna, f"hit {ben_id}")
    trial.becomes("unless entity @a[name=Ben,nbt={Health:20.0f}]", "Ben is hurt")
    trial.modify("hunger", "false")
    server.say("effect give Anna hunger 100 255")
    trial.stays("if entity @a[name=Anna,nbt={foodLevel:20}]", "Anna is not hungry", 2.5)
    trial.modify("hunger", "true")
    trial.becomes("unless entity @a[name=Anna,nbt={foodLevel:20}]", "Anna is hungry")
    server.say("effect clear Anna")
    trial.modify("difficulty", "peaceful")
    trial.modify("auto-heal", "false")
    trial.do("gamerule set natural_health_regeneration true arena", "is now true")
    server.say("damage Anna 10")
    trial.stays("unless entity @a[name=Anna,nbt={Health:20.0f}]", "Anna does not heal", 2.5)
    trial.modify("auto-heal", "true")
    trial.becomes("if entity @a[name=Anna,nbt={Health:20.0f}]", "Anna heals")
    trial.modify("difficulty", "hard")

    # Whoever loses their flight lands softly, but only this once.
    trial.modify("hunger", "false")
    trial.modify("allow-flight", "true")
    send(anna, "hover 8")
    time.sleep(0.2)
    server.say("worldstrial fly Anna")
    trial.has("Anna", "abilities:{flying:1b}", "Anna flies")
    trial.modify("allow-flight", "false")
    trial.has("Anna", "abilities:{flying:0b}", "and does not any more")
    send(anna, "fall 0")
    trial.stays("if entity @a[name=Anna,nbt={Health:20.0f}]", "Anna lands softly")
    send(anna, "fall 8")
    trial.becomes("unless entity @a[name=Anna,nbt={Health:20.0f}]", "but only once")

    # Advancements and portals.
    trial.modify("allow-advancement-grant", "false")
    server.say("give Anna diamond")
    trial.stays("unless entity @a[name=Anna,advancements={minecraft:story/mine_diamond=true}]", "nothing is earned")
    trial.modify("allow-advancement-grant", "true")
    server.say("clear Anna\ngive Anna diamond")
    trial.becomes("if entity @a[name=Anna,advancements={minecraft:story/mine_diamond=true}]", "it is earned")
    trial.inside("fill 10 -61 8 13 -57 8 obsidian")
    trial.inside("fill 11 -60 8 12 -58 8 air")
    trial.modify("portal-form", "end")
    server.say("clear Anna\ngive Anna flint_and_steel")
    time.sleep(0.3)
    trial.inside("tp Anna 9.5 -60 8.5")
    trial.inside("tp Anna 11.5 -60 9.8")
    time.sleep(0.3)
    start = len(anna.heard)
    send(anna, "click main 0 -1 -1")
    report("ok ", anna.reads("No Nether portal can be lit in arena", start))
    trial.stays("unless block 11 -60 8 nether_portal", "no portal", 0.2)
    trial.modify("portal-form", "none")
    trial.inside("setblock 11 -60 11 end_portal_frame")
    server.say("clear Anna\ngive Anna ender_eye")
    time.sleep(0.3)
    start = len(anna.heard)
    send(anna, "click main 0 0 2")
    report("ok ", anna.reads("No End portal can be completed in arena", start))
    trial.stays("if block 11 -60 11 end_portal_frame[eye=false]", "no eye", 0.2)
    trial.modify("portal-form", "all")
    send(anna, "click main 0 0 2")
    trial.becomes("if block 11 -60 11 end_portal_frame[eye=true]", "an eye")

    beings(trial)

    # After unloading and after a restart, for the first moment on.
    trial.modify("difficulty", "hard")
    trial.modify("gamemode", "creative")
    anna.leave()
    ben.leave()
    trial.do("unload arena", "arena is unloaded")
    trial.do("load arena", "arena is loaded")
    kept = {"view": 5, "simulation": 4, "difficulty": 3, "weather": 0, "border": 200}
    trial.rules("arena", **kept)
    server.settled()
    server.stop()
    server.start()
    server.settled()
    trial.rules("arena", **kept)
    trial.do("gamerule list arena --filter keep_inv", "keep_inventory: true")
    trial.do("meta info arena", "team: red and blue")
    anna = Player(program, server, "Anna")
    trial.has("Anna", "playerGameType:1", "whoever joins there gets the mode as well")
    # And back to what the server has.
    for name in ("view-distance", "simulation-distance", "difficulty", "allow-weather", "gamemode"):
        trial.do(f"modify arena reset {name}", f"{name} of arena is now")
    trial.rules("arena", view=10, simulation=10, difficulty=1)
    anna.leave()
    server.stop()


def send(player, line):
    player.process.stdin.write(line + "\n")
    player.process.stdin.flush()


def number(player, name):
    """The number a player knows another one by."""
    id = hashlib.md5(f"OfflinePlayer:{name}".encode()).digest()
    id = uuid.UUID(bytes=id, version=3).hex
    end = time.monotonic() + SECONDS
    while time.monotonic() < end:
        for line in reversed(player.heard):
            if line.startswith("being ") and line.endswith(id):
                return line.split()[1]
        time.sleep(0.1)
    raise ValueError(f"{player.name} does not see {name}")


def beings(trial):
    """What may not appear does not, and what is there can be removed."""
    server = trial.server
    config = "entity-spawn-config modify arena"

    def at(kind, more=""):
        trial.inside(f"summon {kind} 0 -60 0 {more}".strip(), "Summoned new")

    trial.do(f"{config} monster set tick-rate 5", "tick-rate of monster in arena is now 5")
    trial.do(f"{config} monster set spawn false", "spawn of monster in arena is now false")
    trial.do(f"{config} monster set exceptions husk", "is now minecraft:husk")
    trial.inside("setblock 0 -60 5 dispenser[facing=up]{Items:[{Slot:0b,id:'zombie_spawn_egg',count:1}]}")
    trial.inside("setblock 1 -60 5 redstone_block")
    trial.stays("unless entity @e[type=zombie,distance=0..]", "no zombie out of an egg")
    trial.inside("setblock 1 -60 5 air")
    trial.inside("setblock 0 -60 5 air")
    trial.inside("setblock 0 -60 5 dispenser[facing=up]{Items:[{Slot:0b,id:'husk_spawn_egg',count:1}]}")
    trial.inside("setblock 1 -60 5 redstone_block")
    trial.becomes("if entity @e[type=husk,distance=0..]", "but a husk")
    trial.inside("setblock 1 -60 5 air")

    server.do("purge-entities arena", "Beings removed from arena")
    at("zombie")
    at("zombie", "{CustomName:'Bob'}")
    trial.becomes("if entity @e[type=zombie,distance=0..]", "who is summoned comes")
    trial.do("purge-entities arena", "Beings removed from arena: 1\\.")
    trial.becomes("if entity @e[type=zombie,name=Bob,distance=0..]", "Bob is still there")
    trial.do("purge-entities arena --also-named", "Beings removed from arena: 1\\.")
    trial.becomes("if entity @e[type=husk,distance=0..]", "the husk may stay")
    trial.do(f"{config} animal set spawn false", "spawn of animal in arena is now false")
    server.do("purge-all-entities arena --also-named", "Beings removed from arena")
    at("cow")
    at("wolf", "{Owner:[I;1,2,3,4]}")
    at("armor_stand")
    at("armor_stand", "{equipment:{head:{id:'iron_helmet',count:1}}}")
    at("chest_minecart", "{Items:[{Slot:0b,id:'diamond',count:1}]}")
    at("item", "{Item:{id:'diamond',count:1},PickupDelay:32767}")
    start = len(server.lines)
    trial.do("purge-all-entities arena", "Beings removed from arena")
    report("ok ", server.wait_for("carry something: 4", 5, start))
    trial.becomes("unless entity @e[type=cow,distance=0..]", "the cow is gone")
    for kind in ("wolf", "chest_minecart", "item", "armor_stand"):
        trial.becomes(f"if entity @e[type={kind},distance=0..]", f"{kind} is still there")
    trial.do("purge-all-entities arena misc,animal --also-named", "Beings removed from arena: 4\\.")
    trial.becomes("if entity @a[name=Anna,distance=0..]", "Anna is still there")


def beside(worlds, program, soulguard):
    """With SoulGuard: a region wins inside, the world everywhere else."""
    trial = begin(worlds, "-beside")
    server = trial.server
    server.stop()
    plugins = server.folder / "plugins"
    shutil.copy(soulguard, plugins)
    regions = plugins / "soulguard" / "worlds" / "arena" / "regions.yml"
    regions.parent.mkdir(parents=True)
    regions.write_text(
        "regions:\n  hall: {type: cuboid, min: {x: 20, y: -64, z: 0}, max: {x: 29, y: 99, z: 20}, "
        "flags: {game-mode: adventure, pvp: allow}}\n"
    )
    server.start()
    server.settled()
    trial.inside("forceload add -32 -32 32 32")
    anna = Player(program, server, "Anna")
    trial.modify("gamemode", "creative")
    come(trial, "Anna")
    trial.has("Anna", "playerGameType:1", "Anna gets the mode of the world")
    trial.inside("tp Anna 25 -60 8")
    trial.has("Anna", "playerGameType:2", "and that of the region inside")
    trial.modify("gamemode", "survival")
    trial.stays("if entity @a[name=Anna,nbt={playerGameType:2}]", "the region wins")
    trial.modify("allow-flight", "true")
    trial.inside("tp Anna 8 -60 8")
    trial.has("Anna", "playerGameType:0,abilities:{mayfly:1b}", "and gives back what the world has now")
    server.say("worlds tp Anna overworld")
    time.sleep(1)
    trial.do("tp Anna e:arena:25,-60,8", "Anna is in arena")
    trial.stays("if entity @a[name=Anna,nbt={playerGameType:2}]", "straight into the region", 1.5)
    trial.inside("tp Anna 8 -60 8")
    trial.has("Anna", "playerGameType:0", "and out of it")
    anna.leave()
    server.stop()
