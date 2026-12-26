# Building and changing SoulWorlds

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.12 or newer.

## Build

```sh
scripts/package.sh            # dist/soulworlds.soul for this system
scripts/release.sh            # dist/release/: for all systems, licences, checksums, notes (Linux)
scripts/server.py run         # a test server with the plugin
```

`PROFILE=trial` in front of the first and the last one builds much faster, for trying out.

## Check

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with the package
scripts/server.py test        # on a real server
```

There is no WASM package, because plugins in the sandbox can neither delete nor copy worlds. Both checks still compile the code for WASM, so that nothing gets in its way.

## The crates

| Crate | Holds |
|---|---|
| `soulworlds-core` | worlds, rules, settings, files; knows no server |
| `soulworlds-commands` | the commands; knows no server |
| `soulworlds-api` | for other plugins: the functions and events of SoulWorlds |
| `soulworlds` | the plugin |

What all our plugins share comes from [SoulKit](https://github.com/hthoene/SoulKit) as a library.

## Add something

| New | Place |
|---|---|
| Command | one file in `crates/soulworlds-commands/src/<area>/`, its name in the list of that folder, its texts in `lang/<area>/en_us.json` |
| Property of worlds | one entry in `crates/soulworlds-core/src/world/property/` |
| Setting | one entry in `crates/soulworlds-core/src/settings.rs` |
| Handler of events | one file in `crates/soulworlds/src/handler/`, one line in the list there |

[Everything else](architecture.md#158-growing-how-something-new-is-added). `UPDATE_REFERENCE=1 cargo test --package=soulworlds-commands reference` writes [reference.md](reference.md) again; the check fails while it is out of date.

## Read on

- [For developers](for-developers.md) of other plugins: what they can hear, refuse and claim
- [Conventions](CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](architecture.md): how it is built, and in which order
- [Specification](specification.md): what every command, property and setting is meant to do
