#!/usr/bin/env python3
"""How long a big world takes to be copied, made anew, brought back and deleted, and the longest tick meanwhile.

usage: measure_files.py [<megabytes> [<rounds>]]       512 megabytes, 3 rounds

The world gets made-up region files far from its spawn. Copying needs as much space again; all of it
is removed at the end. Uses the package of scripts/trial_works.py in dist/.
"""

import os
import re
import statistics
import sys
import time

from trial_kept import Kept
from trial_works import Worlds

PIECE = 8 << 20


def main():
    megabytes, rounds = [int(word) for word in sys.argv[1:]] + [512, 3][len(sys.argv) - 1 :]
    trial = Kept(Worlds, "files")
    server, took = trial.server, {}

    def one(what, work):
        server.ask("worldstrial ticks", "longest tick")
        began = time.monotonic()
        work()
        seconds = time.monotonic() - began
        ms = re.search(r"longest tick ([\d.]+) ms", server.ask("worldstrial ticks", "longest tick"))
        took.setdefault(what, []).append((seconds, float(ms[1])))

    def purge(line, pattern):
        server.do(line, pattern, 60)
        # Until the last file is gone.
        trial.swept()

    try:
        trial.make(world="big")
        trial.do("unload big", "big is unloaded")
        region = server.place("big") / "region"
        for number in range(megabytes * (1 << 20) // PIECE):
            (region / f"r.{1000 + number}.1000.mca").write_bytes(os.urandom(PIECE))
        for number in range(rounds):
            one("nothing", lambda: time.sleep(3))
            one("clone", lambda: server.do(f"clone big copy{number}", f"copy{number} is there", 300))
            one("regenerate", lambda: server.do(f"regen copy{number}", f"copy{number} is new", 60))
            one("exchange", lambda: server.do(f"restore copy{number} exchange", f"copy{number} is back", 60))
            trial.do(f"purge-deleted copy{number}", "is gone for good")
            trial.swept()
            one("delete", lambda: server.do(f"delete copy{number}", f"copy{number} is deleted", 60))
            one("restore", lambda: server.do(f"restore copy{number}", f"copy{number} is back", 60))
            one("delete", lambda: server.do(f"delete copy{number}", f"copy{number} is deleted", 60))
            one("purge", lambda: purge(f"purge-deleted copy{number}", "is gone for good"))
    finally:
        server.stop()
        for path in (*server.place(".").glob("*/region/r.*.1000.mca"), *trial.own.glob("**/r.*.1000.mca")):
            path.unlink(missing_ok=True)
    print(f"{megabytes} MB, load {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors, {rounds} rounds")
    for what, both in took.items():
        seconds, ticks = zip(*both, strict=True)
        print(f"{what:10} {statistics.median(seconds):6.2f} s, tick: median {statistics.median(ticks):6.2f} ms, longest {max(ticks):6.2f} ms")


if __name__ == "__main__":
    main()
