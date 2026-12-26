#!/usr/bin/env python3
"""How long players take who move over, what the server needs for it, and the longest tick meanwhile.

usage: measure_import.py [<players>]       2,000 without; the target is 50,000 with four sets each

Uses the package of scripts/trial_works.py in dist/. A busy machine makes everything longer: its load
belongs to the result. 50,000 players take some minutes to make up first.
"""

import os
import re
import sys
import time

import tester
import trial_works
from project import ROOT
from server import CACHE
from trial_import import MIGRATE, OVER, Import, crowd


def main():
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 2000
    trial = Import(trial_works.Worlds, "-import-many", tester.build(ROOT, CACHE) / "player")
    crowd(trial, count)
    trial.start()
    server = trial.server
    trial.joins("Somebody")
    time.sleep(5)
    before = server.memory_mb("VmRSS")
    server.reset_peak()

    def longest():
        return re.search(r"longest tick ([\d.]+) ms", server.ask("worldstrial ticks", "longest tick"))[1]

    longest()
    began = time.monotonic()
    line = server.ask(f"worlds {MIGRATE}", OVER, 1800)
    took = time.monotonic() - began
    during = longest()
    peak = server.memory_mb("VmHWM")
    # As long as the import, since a longer time has longer ticks on a busy machine.
    time.sleep(took)
    after = longest()
    print(re.search(OVER, line)[0])
    print(
        f"{took:.1f} s, {took / count * 1000:.2f} ms a player; the longest tick {during} ms, and {after} ms in the same time "
        f"without; {before} MB before, at most {peak} MB; load {os.getloadavg()[0]:.0f}"
    )
    print(server.ask("worlds usage", "(?i)longest|held up", 10))
    server.stop()


if __name__ == "__main__":
    main()
