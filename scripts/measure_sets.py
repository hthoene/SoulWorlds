#!/usr/bin/env python3
"""How long a change of inventories takes, for 41 slots both ways: 200 one after the other, and 200 with
one in each tick. Needs the package with /worldstrial, as `trial_works.py start` builds it.

usage: measure_sets.py [rounds]
"""

import os
import re
import sys
import time

import tester
import trial_groups
import trial_works
from project import ROOT
from server import CACHE

KINDS = ("ordinary items", "decorated items", "decorated, and 27 more in the ender chest")


def fill(trial, kind):
    """The same number of items each time, all of them somewhere else in the numbers of damage."""
    slots = [f"container.{slot}" for slot in range(36)] + ["weapon.offhand"]
    chest = [f"enderchest.{slot}" for slot in range(27)]
    for number, slot in enumerate(slots + chest):
        item = f"stone {number % 60 + 1}" if kind == KINDS[0] else trial_groups.SWORD % (number, number + 1)
        if slot in chest and kind != KINDS[2]:
            item = "air"
        trial.give("Anna", slot, item)
    for slot, piece in (("feet", "boots"), ("legs", "leggings"), ("chest", "chestplate"), ("head", "helmet")):
        more = "" if kind == KINDS[0] else f'[custom_name="Of the mill {slot}"]'
        trial.give("Anna", f"armor.{slot}", f"iron_{piece}{more}")


def main():
    rounds = int(sys.argv[1]) if sys.argv[1:] else 5
    trial = trial_groups.begin(trial_works.Worlds, "-measure-sets", tester.build(ROOT, CACHE) / "player")
    server = trial.server
    trial.joins("Anna")
    for kind in KINDS:
        fill(trial, kind)
        before = trial.count("Anna")
        server.ask("worldstrial took", "changes took")
        # The first ones make everything ready.
        took(server, "change")
        for how in ("change", "alone"):
            all = [took(server, how) for _ in range(rounds)]
            least, middle = min(one[0] for one in all), sorted(one[1] for one in all)[rounds // 2]
            print(f"{kind}, {how}: {middle} us in the middle, {least} at least; load {os.getloadavg()[0]:.0f}", flush=True)
        trial.counts(before, "Anna", f"nothing is lost: {kind}")
    server.stop()


def took(server, how):
    """What 200 changes have taken, once all are through."""
    server.say(f"worldstrial {how} Anna")
    time.sleep(12 if how == "alone" else 1)
    line = server.ask("worldstrial took", "changes took", 30)
    server.expect(" 200 changes took" in line, f"not all of them: {line}")
    return [int(re.search(rf"(\d+) {word}", line)[1]) for word in ("least", "middle")]


if __name__ == "__main__":
    main()
