# Trial of package SW2

A throwaway plugin and what drives it, for the open assumptions of `docs/architecture.md`, section 16.
It stays on this branch and never lands. The outcome is in that section on `main`.

- `src/lib.rs`: the plugin. `/trial …` does one thing each, and every tick is recorded with what the
  server's thread used: time, processor, waiting for a processor, syncs and files.
- `disk.c`: loaded with `LD_PRELOAD`. Counts file calls per thread and sets how long a sync takes.
- `drive.py`: starts the servers, plays the cases and works out the figures; its head says how.
- `results/`: what it said on 2026-12-25 with Soulshale `55dbc7e9d`, on a machine with 32 threads and
  much other work (the load is in the head of each file). "Without queue" leaves out the time the
  server's thread waited for a processor; "processor" is what it computed itself.

```sh
cargo build --release && gcc -shared -fPIC -O2 -o disk.so disk.c
SERVER=<soulshale> PLAYER=<test player of SoulGuard> ./drive.py <folder> ticks:slow:idle names kill
```

## Tried again

`fae5b6ce0` beside `55dbc7e9d`, the same plugin (built against the older one), results in `results/again/`:

- `drive.py <root>/<old|new>.<round> ticks:…` for many rounds, then `drive.py <root> compare`: the longest piece on the
  server's thread. `pooled.py` puts the conditions together, `beside.py` compares all ticks with those at rest.
- `torn.py`: killed while a world is written, with items on their way.
- `dirty.py`: an unload with many changed chunks in the main world.
