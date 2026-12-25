#!/usr/bin/env python3
"""The cut of `unload(true)` takes every world: does it grow with what has changed in the main world?
usage: SERVER=… PLAYER=… dirty.py <folder> <rounds>"""
import pathlib
import sys
import time

import drive

folder = pathlib.Path(sys.argv[1]).resolve()
server = drive.Server(folder)
visitor = server.player("Visitor")
server.say("forceload add -160 -160 79 79")
server.say("forceload add 80 -160 159 159")
server.say("forceload add -160 80 79 159")
time.sleep(6)
for turn in range(int(sys.argv[2])):
    for kind in ("still", "dirty"):
        name = f"{kind}{turn}"
        server.create(name)
        drive.visit(server, visitor, name, 1.5)
        time.sleep(0.5)
        if kind == "dirty":
            block = ("stone", "glass")[turn % 2]
            for x in (-160, 0):
                for z in (-160, 0):
                    server.ask(f"fill {x} -50 {z} {x + 159} -50 {z + 159} {block}", "filled|fill")
        server.gone(name)
server.ask(f"trial dump {folder}/ticks.csv", "trial: dumped")
server.process.kill()
for what, kind, piece, ms, ticks, apart in drive.pieces(folder / "ticks.csv"):
    if what.startswith("unload"):
        print(f"{kind:6} longest piece without queue {piece[0]:6.2f} processor {piece[1]:6.2f} waited {piece[2]:6.2f}, gone after {ms:5.0f} ms, longest from tick to tick {apart:5.0f}")
