# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## Unreleased

- The plugin loads and answers `/worlds version`.
- Worlds with their properties are kept in `worlds.toml`, settings in `config.toml`, each with its last
  five versions. A damaged `worlds.toml` is named with its line and never written over.
- `/worlds reload` reads settings, worlds and texts again and names what is different.
  `/worlds config` shows and sets a setting.
- The engine that creates, imports, loads, unloads and removes worlds: each operation writes what it is
  about to do before it touches a world, so that one cut off by a crash is finished at the next start.
- Built with the SDK of a commit after Soulshale 0.1.0-beta.39, which needs a server of the same state.
- Worlds are loaded at the start, also those of the server's own settings and of other plugins, and
  work on worlds an earlier run has left unfinished goes on.
