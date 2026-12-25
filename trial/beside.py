#!/usr/bin/env python3
"""Does the server tick on while a world opens or closes? Every tick within the operations against the ticks
at rest, of all runs below a folder: from one tick's end to the next, and the whole tick without queue.
usage: beside.py <folder>"""
import pathlib
import statistics
import sys

from drive import numbers

groups = {}
for file in sorted(pathlib.Path(sys.argv[1]).glob("*.*/ticks-*/ticks.csv")):
    build = file.parent.parent.name.split(".")[0]
    _, disk, load = file.parent.name.split("-")[:3]
    ends, whole, now, spans = {}, {}, {}, []
    for line in open(file):
        kind, tick, rest = line.rstrip().split(",", 2)
        tick = int(tick)
        if kind == "tick":
            part = rest.split(",")
            if len(part) >= 36:
                ends[tick] = int(part[0])
                used = numbers(",".join(part[13:24]))
                whole[tick] = (used[0] - used[2]) / 1000
            continue
        words = rest.split(",", 1)[1].split(" ")
        if words[0] in ("create", "load", "unload") and "ok" in words:
            now[words[1]] = words[0], tick
        elif words == ["mark", "rest"]:
            now["rested"] = "rest", tick
        elif words[:2] in (["event", "load"], ["mark", "rested"]) or words[0] == "gone":
            name = words[-1].removeprefix("minecraft:") if words[0] == "event" else words[1]
            if name in now:
                spans.append((*now.pop(name), tick))
    for what, since, until in spans:
        for t in range(since + 1, until + 1):
            if t in ends and t - 1 in ends:
                groups.setdefault((what, disk, load, build), []).append(((ends[t] - ends[t - 1]) / 1000, whole[t]))
print("                               ticks | end to end: median 99 % most, above 75 ms | whole tick without queue: median 99 % most")
for key, all_ in sorted(groups.items()):
    a, b = sorted(x[0] for x in all_), sorted(x[1] for x in all_)
    at = lambda v: f"{statistics.median(v):7.1f} {v[int(len(v) * 0.99)]:7.1f} {v[-1]:7.1f}"
    print(f"{key[0]:7} {key[1]:5} {key[2]:5} {key[3]:4} {len(a):6} | {at(a)} {100 * sum(x > 75 for x in a) / len(a):5.1f} % | {at(b)}")
