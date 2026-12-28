#!/usr/bin/env python3
"""How long a big world takes to be copied, loaded and not, made anew, brought back and deleted, and the longest tick meanwhile.

usage: measure_files.py [<megabytes> [<rounds>]]       512 megabytes, 3 rounds

The world gets made-up region files far from its spawn. Copying needs as much space again; all of it
is removed at the end. Uses the package of scripts/trial_works.py in dist/.
"""

import os
import re
import statistics
import sys
import threading
import time

from trial_kept import Kept
from trial_works import Worlds

PIECE = 8 << 20


def main():
    megabytes, rounds = [int(word) for word in sys.argv[1:]] + [512, 3][len(sys.argv) - 1 :]
    trial = Kept(Worlds, "files")
    server, took = trial.server, {}

    def longest():
        """Since it was asked last."""
        line = server.ask("worldstrial ticks", "longest tick")
        return float(re.search(r"longest tick ([\d.]+) ms", line)[1])

    def one(what, work):
        """The longest tick of each second, for a longer time has a longer one by chance alone."""
        longest()
        began, over, each = time.monotonic(), threading.Event(), []

        def look():
            while not over.wait(1):
                each.append(longest())

        looks = threading.Thread(target=look)
        looks.start()
        work()
        seconds = time.monotonic() - began
        over.set()
        looks.join()
        each.append(longest())
        took.setdefault(what, []).append((seconds, each))
        return seconds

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
            trial.do("load big", "big is loaded")
            one("clone open", lambda: server.do(f"clone big open{number}", f"open{number} is there", 300))
            trial.do("unload big", "big is unloaded")
            trial.do(f"delete open{number} --now", "deleted for good")
            seconds = one("clone", lambda: server.do(f"clone big copy{number}", f"copy{number} is there", 300))
            one("nothing", lambda: time.sleep(seconds))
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
        each = [ms for run in ticks for ms in run]
        last = [run[-1] for run in ticks]
        print(
            f"{what:10} {statistics.median(seconds):6.2f} s, longest tick of a second: median {statistics.median(each):6.2f} ms, "
            f"longest {max(each):6.2f} ms, in the last second {last}"
        )


if __name__ == "__main__":
    main()
