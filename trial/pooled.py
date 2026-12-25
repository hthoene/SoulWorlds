#!/usr/bin/env python3
"""The figures for the document: all rounds, kinds put together where they do not differ. usage: pooled.py <folder>"""
import pathlib, statistics, sys
from drive import pieces
groups = {}
for file in sorted(pathlib.Path(sys.argv[1]).glob("*.*/ticks-*/ticks.csv")):
    build = file.parent.parent.name.split(".")[0]
    _, disk, load = file.parent.name.split("-")[:3]
    for what, kind, *rest in pieces(file):
        if what == "rest": continue
        for key in ((what, kind, disk, load), (what, kind, disk, "both"), (what, "all", disk, load), (what, kind, "all", "all"), (what, "all", "all", "all")):
            groups.setdefault((*key, build), []).append(rest)
m = statistics.median
for key, all_ in sorted(groups.items()):
    if len(sys.argv) > 2 and sys.argv[2] not in " ".join(key): continue
    p = [r[0] for r in all_]
    print(f"{' '.join(key):38} n {len(p):3} | piece {m(x[0] for x in p):7.1f} most {max(x[0] for x in p):7.1f} | cpu {m(x[1] for x in p):6.1f} most {max(x[1] for x in p):6.1f} | waited {m(x[2] for x in p):7.1f} most {max(x[2] for x in p):7.1f} | above 5: {sum(x[0]>5 for x in p)}, cpu {sum(x[1]>5 for x in p)} | done {m(r[1] for r in all_):6.0f} most {max(r[1] for r in all_):6.0f} | apart {m(r[3] for r in all_):5.0f} most {max(r[3] for r in all_):5.0f}")
