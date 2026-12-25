"""Players who travel between the worlds of a server: by command, sent by others, for a fee."""

import re
import subprocess
import threading
import time

SECONDS = 15
ARENA = "minecraft:the_nether"
WORLDS = """[worlds.the_nether]
name = 'Arena'
environment = 'nether'
"""


class Player:
    """A player on a server. `heard` holds what the server sent, as words."""

    def __init__(self, program, server, name):
        self.name, self.heard = name, []
        command = [program, str(server.port), name]
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.news = threading.Condition()
        threading.Thread(target=self.read, daemon=True).start()
        self.reads("", kind="at")

    def read(self):
        for line in self.process.stdout:
            with self.news:
                self.heard.append(line.rstrip("\n").split(" ", 1)[1])
                self.news.notify_all()

    def reads(self, text, start=0, kind="chat"):
        """Until the server has sent a line with this text since `start`."""

        def find():
            return next((l for l in self.heard[start:] if l.startswith(kind) and text in l), None)

        with self.news:
            if self.news.wait_for(find, SECONDS):
                return find()
        raise ValueError(f"{self.name} did not read {text!r}; last: {self.heard[-10:]}")

    def types(self, line, answer):
        start = len(self.heard)
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()
        return self.reads(answer, start)

    def leave(self):
        self.process.stdin.close()
        self.process.wait(10)


def test(start, program, report):
    server = start({"worlds.toml": WORLDS})

    def passes(condition):
        return "passed" in server.ask(f"execute {condition}", r"Test (passed|failed)")

    def ask(command, answer):
        report("ok ", server.ask(command, re.escape(answer)))

    def becomes(condition, what):
        end = time.monotonic() + SECONDS
        while not passes(condition):
            if time.monotonic() > end:
                raise ValueError(f"not so: {what}")
            time.sleep(0.1)
        report("ok ", what)

    def stays(condition, what):
        time.sleep(0.5)
        if not passes(condition):
            raise ValueError(f"not so: {what}")
        report("ok ", what)

    def home(name):
        server.say(f"execute in overworld run tp {name} 0.5 -60 0.5")
        becomes(f"in overworld if entity @a[name={name},distance=..3000]", f"{name} is at home")

    def there(name, where="x=0,y=99,z=0,dx=6,dy=6,dz=6"):
        return f"in {ARENA} if entity @a[name={name},{where}]"

    # A floor to arrive on, in the Nether's rock.
    server.ask(f"execute in {ARENA} run forceload add 0 0", "force loaded")
    becomes(f"in {ARENA} if loaded 0 100 0", "the arena is loaded")
    server.ask(f"execute in {ARENA} run fill 0 100 0 6 106 6 air", "filled|No blocks")
    server.ask(f"execute in {ARENA} run fill 0 99 0 6 99 6 stone", "filled")
    anna, ben = Player(program, server, "Anna"), Player(program, server, "Ben")
    server.ask("op Anna", "Made Anna")
    server.say("gamemode survival @a")

    # Spawn, anchors and all kinds of destinations.
    ask("worlds setspawn arena:3.5,100,3.5,0,90", "The spawn of Arena is at 3.5, 100, 3.5 now")
    ask("worlds setspawn arena:3.5,103,3.5,0,90", "adjust-spawn")
    ask("worlds tp arena", "Name the players")
    report("ok ", anna.types("/wtp arena", "You are in Arena now"))
    becomes(there("Anna"), "Anna is in the arena")
    report("ok ", anna.types("/worlds anchor set hub", "The anchor hub is at"))
    home("Anna")
    ask("worlds tp Anna,Ben a:hub", "2 of 2 players have arrived")
    becomes(there("Ben"), "Ben is in the arena")
    report("ok ", ben.reads("The console has sent you to Arena"))
    report("ok ", ben.types("/worlds help", ""))
    home("Ben")
    ask("worlds tp Ben e:arena:1.5,103,1.5", "Ben is in Arena now")
    ask("worlds spawn Ben", "Ben is in Arena now")
    ask("worlds tp Ben e:arena:~,~,", "is no place")
    ask("worlds tp Ben arena:x", "is no direction")
    server.ask("execute in overworld run spawnpoint Ben 40 -60 40", "Set spawn point|spawn point")
    ask("worlds tp Ben r:@self", "Ben is in overworld now")
    becomes("in overworld if entity @a[name=Ben,x=38,y=-61,z=38,dx=5,dy=3,dz=5]", "Ben is at the respawn point")
    ask("worlds tp Anna pl:Ben", "Anna is in overworld now")
    ask("worlds tp Ben ca:overworld:0.5,-60,0.5:-90:0:1", "Ben is in overworld now")
    # The scripted player does not fly, but the server knows the motion it was sent.
    motions = [server.ask("data get entity Ben Motion", "following entity data") for _ in range(40)]
    if all(float(motion.split(", ")[1].rstrip("d")) <= 0 for motion in motions):
        raise ValueError(f"Ben is not thrown: {motions[-1]}")
    report("ok ", "Ben is thrown up")
    ask("worlds tp Ben e:overworld:0,-300,0", "Ben")
    ask("worlds setspawn arena:3.5,100,3.5", "The spawn of Arena is")

    # Fee and limit, which hold for everybody without all rights.
    home("Ben")
    server.say("gamemode survival Ben")
    for name, value in {"entryfee-enabled": "yes", "entryfee-amount": "2", "entryfee-currency": "diamond"}.items():
        ask(f"worlds modify arena set {name} {value}", f"{name} of Arena is now")
    ask("worlds tp Ben arena", "2 diamond")
    stays("in overworld if entity @a[name=Ben,distance=..3000]", "Ben stays without the fee")
    server.ask("give Ben diamond 5", "Gave 5")
    ask("worlds tp Ben arena", "Ben is in Arena now")
    report("ok ", ben.reads("It has cost you 2 diamond"))
    ask("clear Ben diamond 0", "Found 3 matching")
    home("Ben")
    ask("worlds modify arena set player-limit 1", "player-limit of Arena is now 1")
    report("ok ", anna.types("/worlds check arena", "You may go to Arena"))
    report("ok ", anna.types("/worlds spawn", "You are in overworld now"))
    report("ok ", anna.types("/wtp arena", "You are in Arena now"))
    ask("worlds tp Ben arena", "Arena is full, it has room for 1")
    ask("clear Ben diamond 0", "Found 3 matching")

    # Others who send somebody there. The rules of closed worlds wake the handler.
    ask("worlds modify arena set player-limit -1", "player-limit of Arena is now")
    ask("worlds config world.enforce-access true", "is now true")
    start = len(ben.heard)
    server.say(f"execute in {ARENA} run tp Ben 2.5 100 2.5")
    report("ok ", ben.reads("You may not go to Arena", start))
    stays("in overworld if entity @a[name=Ben,distance=..3000]", "Ben stays without the right")
    ask("worlds config world.enforce-access false", "is now false")
    # Without a rule for a loaded world the game does as it likes.
    server.say(f"execute in {ARENA} run tp Ben 2.5 100 2.5")
    becomes(there("Ben"), "Ben is sent by the game")
    home("Ben")

    # What is ridden comes along.
    ask("worlds config teleport.passenger-mode retain_vehicle", "is now")
    ask("worlds modify arena set entryfee-enabled no", "entryfee-enabled of Arena is now")
    server.ask("execute in overworld run summon pig 1.5 -60 1.5 {Tags:[mine],NoAI:1b}", "Summoned")
    server.ask("ride Ben mount @e[tag=mine,limit=1]", "started riding")
    ask("worlds tp Ben arena", "Ben is in Arena now")
    becomes(f"in {ARENA} if entity @e[tag=mine,x=0,y=99,z=0,dx=6,dy=6,dz=6]", "the pig came along")
    ben.leave()
    ask("worlds tp Anna r:Ben", "Anna is in overworld now")
    ask("worlds tp Anna r:Anna", "Anna has no respawn point")
    anna.leave()
    server.stop()
