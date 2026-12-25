# Trial of package SW2

A throwaway plugin and what drives it, for the open assumptions of `docs/architecture.md`, section 16.
It stays on this branch and never lands.

- `src/lib.rs`: the plugin. `/trial …` does one thing each, and every tick is recorded with what the
  server's thread used: time, processor, waiting for a processor, syncs and files.
- `disk.c`: loaded with `LD_PRELOAD`. Counts file calls per thread and sets how long a sync takes.
