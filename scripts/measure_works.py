#!/usr/bin/env python3
"""The longest tick while worlds are created, loaded, unloaded and removed, and what a tick costs
without it.

usage: measure_works.py [<rounds>]       10 without

Uses the package of scripts/trial_works.py in dist/. A busy machine makes ticks longer: only the
median of many rounds says something, and its load belongs to the result.
"""

import os
import re
import statistics
import sys
import time

from trial_works import Worlds


def main():
    rounds = int(sys.argv[1]) if sys.argv[1:] else 10
    server = Worlds(trial="-measure")
    took = {}

    def one(what, line, pattern):
        server.ask("worldstrial ticks", "longest tick")
        start = len(server.lines)
        if line:
            server.say(f"worldstrial {line}")
            server.wait_for(pattern, 10, start)
        # What the server does right after it counts as well.
        time.sleep(0.3)
        ms = re.search(r"longest tick ([\d.]+) ms(?:, ours (\d+))?", server.ask("worldstrial ticks", "longest tick"))
        took.setdefault(what, []).append((float(ms[1]), int(ms[2] or 0)))

    for number in range(rounds + 1):
        if number == 1:
            # The first of each is slower: nothing has been read or compiled yet.
            took.clear()
        name = f"w{number}"
        one("nothing", None, None)
        one("create", f"create {name}", f"{name} is ready")
        one("unload", f"unload {name}", f"{name} is unloaded")
        one("load", f"load {name}", f"{name} is loaded")
        one("remove", f"remove {name}", f"{name} is not known")
        one("import", f"import {name}", f"{name} is known now")
        one("drop", f"drop {name}", f"{name} is unloaded")
    server.stop()
    print(f"load {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors, {rounds} rounds")
    for what, ticks in took.items():
        ms, ours = zip(*ticks)
        print(f"{what:8} median {statistics.median(ms):6.2f} ms, longest {max(ms):6.2f} ms; ours at most {max(ours)} µs")


if __name__ == "__main__":
    main()
